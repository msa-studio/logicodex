import copy
import json
import os
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PKG = os.path.dirname(HERE)
sys.path.insert(0, PKG)

import evidence  # noqa: E402
import ledger  # noqa: E402

_CACHE = {}


def built():
    if "l" not in _CACHE:
        _CACHE["l"] = ledger.build()
    return _CACHE["l"]


def row(cid):
    return next(r for r in built()["rows"] if r["id"] == cid)


class SchemaTests(unittest.TestCase):
    def test_validates_clean(self):
        self.assertEqual(ledger.validate(built()), [])

    def test_candidate_ids_in_order(self):
        self.assertEqual([r["id"] for r in built()["rows"]], ["M00", "M13", "M14", "M15"])

    def test_dimension_set_exact(self):
        for r in built()["rows"]:
            self.assertEqual(sorted(r["dimensions"]), sorted(ledger.DIMENSIONS))
        self.assertEqual(len(ledger.DIMENSIONS), 11)

    def test_cell_shape_and_status_vocabulary(self):
        for r in built()["rows"]:
            for c in r["dimensions"].values():
                self.assertEqual(sorted(c), sorted(ledger.CELL_KEYS))
                self.assertIn(c["status"], ledger.STATUSES)
                self.assertTrue(c["finding"].strip() and c["limitation"].strip())

    def test_all_five_statuses_are_declared(self):
        self.assertEqual(set(built()["status_vocabulary"]), set(ledger.STATUSES))
        self.assertEqual(len(ledger.STATUSES), 5)

    def test_m00_has_no_invented_evidence(self):
        for name, c in row("M00")["dimensions"].items():
            self.assertIn(c["status"], ("NOT_TESTED", "BLOCKED_OWNER_DECISION"), name)
        for c in row("M00")["hard_gates"].values():
            self.assertEqual(c["status"], "NOT_TESTED")

    def test_failure_policy_blocked_for_all(self):
        for r in built()["rows"]:
            self.assertEqual(r["dimensions"]["failure_policy"]["status"], "BLOCKED_OWNER_DECISION")

    def test_hir_cost_and_layout_not_tested(self):
        for r in built()["rows"]:
            self.assertEqual(r["dimensions"]["HIR_cost"]["status"], "NOT_TESTED")
            self.assertEqual(r["dimensions"]["target_layout"]["status"], "NOT_TESTED")

    def test_od_rfp_1_unresolved(self):
        self.assertEqual(built()["open_decisions"]["OD-RFP-1"], "UNRESOLVED")
        bad = copy.deepcopy(built())
        bad["open_decisions"]["OD-RFP-1"] = "RESOLVED"
        self.assertTrue(ledger.validate(bad))


class NoScoringTests(unittest.TestCase):
    def test_no_forbidden_keys(self):
        keys = [k for _, k in ledger._walk_keys(built())]
        for k in keys:
            for part in ledger.FORBIDDEN_KEY_PARTS:
                self.assertNotIn(part, k.lower())

    def test_injected_score_rejected(self):
        bad = copy.deepcopy(built())
        bad["rows"][1]["score"] = 3
        self.assertTrue(any("forbidden" in e for e in ledger.validate(bad)))

    def test_injected_rank_nested_rejected(self):
        bad = copy.deepcopy(built())
        bad["rows"][2]["dimensions"]["safety"]["ranking"] = 1
        self.assertTrue(any("forbidden" in e for e in ledger.validate(bad)))

    def test_no_numeric_cell_values(self):
        for r in built()["rows"]:
            for c in r["dimensions"].values():
                for k in ("status", "finding", "limitation"):
                    self.assertIsInstance(c[k], str)


class GateTests(unittest.TestCase):
    def test_all_gates_present(self):
        self.assertEqual(len(ledger.GATES), 14)
        for r in built()["rows"]:
            self.assertEqual(sorted(r["hard_gates"]), sorted(ledger.GATES))

    def test_gates_never_pass_or_fail(self):
        for r in built()["rows"]:
            for c in r["hard_gates"].values():
                self.assertIn(c["status"], ledger.GATE_STATUSES)

    def test_injected_pass_rejected(self):
        bad = copy.deepcopy(built())
        bad["rows"][1]["hard_gates"]["HG-3"]["status"] = "PASS"
        self.assertTrue(ledger.validate(bad))

    def test_unexercised_gates_not_tested(self):
        for cid in ("M13", "M14", "M15"):
            for g in ("DS-5", "DS-7", "HG-1", "HG-5", "HG-7"):
                self.assertEqual(row(cid)["hard_gates"][g]["status"], "NOT_TESTED", (cid, g))

    def test_gate_6_blocked_by_od_rfp_1(self):
        for cid in ("M13", "M14", "M15"):
            for g in ("DS-6", "HG-6"):
                self.assertEqual(row(cid)["hard_gates"][g]["status"], "BLOCKED_OWNER_DECISION")

    def test_partial_gate_requires_refs(self):
        bad = copy.deepcopy(built())
        bad["rows"][2]["hard_gates"]["DS-3"]["evidence_refs"] = []
        self.assertTrue(any("requires evidence_refs" in e for e in ledger.validate(bad)))


class EvidenceRefTests(unittest.TestCase):
    def test_all_ref_paths_exist(self):
        for r in built()["rows"]:
            for c in list(r["dimensions"].values()) + list(r["hard_gates"].values()):
                for ref in c["evidence_refs"]:
                    self.assertTrue(os.path.exists(os.path.join(evidence.ROOT, ref["path"])), ref["path"])

    def test_missing_path_rejected(self):
        bad = copy.deepcopy(built())
        bad["rows"][1]["dimensions"]["safety"]["evidence_refs"].append(
            {"path": "research/prototypes/nope/missing.py", "scenario_ids": []})
        self.assertTrue(any("missing path" in e for e in ledger.validate(bad)))

    def test_unknown_scenario_id_rejected(self):
        bad = copy.deepcopy(built())
        ref = bad["rows"][1]["dimensions"]["safety"]["evidence_refs"][0]
        ref["scenario_ids"] = sorted(ref["scenario_ids"] + ["F3.invented"])
        self.assertTrue(any("not indexed" in e for e in ledger.validate(bad)))

    def test_ref_without_evidence_for_observed_rejected(self):
        bad = copy.deepcopy(built())
        bad["rows"][1]["dimensions"]["expressiveness"]["evidence_refs"] = []
        self.assertTrue(ledger.validate(bad))

    def test_refs_live_in_merged_prototypes_or_governance(self):
        for r in built()["rows"]:
            for c in r["dimensions"].values():
                for ref in c["evidence_refs"]:
                    self.assertTrue(ref["path"].startswith(("research/prototypes/", "docs/governance/")))


class RawIndexTests(unittest.TestCase):
    def setUp(self):
        self.idx = built()["raw_evidence_index"]

    def test_four_sources(self):
        self.assertEqual(sorted(self.idx), ["R2_common_controls", "R3_falsification",
                                            "R4_compatibility_matrix", "memory_models_prototype"])

    def test_scenario_counts_match_lists(self):
        self.assertEqual(self.idx["R2_common_controls"]["scenario_count"], len(self.idx["R2_common_controls"]["scenarios"]))
        self.assertEqual(self.idx["R3_falsification"]["scenario_count"], len(self.idx["R3_falsification"]["scenarios"]))
        self.assertEqual(self.idx["memory_models_prototype"]["scenario_count"], len(self.idx["memory_models_prototype"]["scenarios"]))
        self.assertEqual(sum(self.idx["R3_falsification"]["scenario_count_by_experiment"].values()),
                         self.idx["R3_falsification"]["scenario_count"])

    def test_f_statuses_present(self):
        self.assertEqual(sorted(self.idx["R3_falsification"]["falsification_status"]),
                         ["F1", "F2", "F3", "F5", "F6", "F8"])

    def test_r4_status_counts_match_rows(self):
        rows = self.idx["R4_compatibility_matrix"]["rows"]
        counts = {}
        for r in rows:
            counts[r["observed_host_status"]] = counts.get(r["observed_host_status"], 0) + 1
        self.assertEqual(counts, self.idx["R4_compatibility_matrix"]["status_counts"])

    def test_test_counts_match_ast(self):
        for name, sec in self.idx.items():
            self.assertEqual(sec["test_count"], evidence.count_tests(sec["test_file"]))
            self.assertGreater(sec["test_count"], 0)

    def test_source_paths_exist_and_ids_unique_per_target(self):
        seen = set()
        for sec in self.idx.values():
            for e in sec.get("scenarios", []) + sec.get("rows", []):
                self.assertTrue(os.path.exists(os.path.join(evidence.ROOT, e["source_path"])))
                key = (e["id"], e.get("target"))
                self.assertNotIn(key, seen)
                seen.add(key)

    def test_snapshots_have_no_mismatch(self):
        for sec in self.idx.values():
            self.assertEqual(sec.get("mismatched_count", 0), 0)
            self.assertEqual(sec.get("unexpected_count", 0), 0)

    def test_common_control_evidence_is_separate(self):
        self.assertIn("scenario_ids_by_gate_tag", built()["common_control_gate_evidence"])


class DeterminismTests(unittest.TestCase):
    def test_rerun_equal(self):
        self.assertEqual(ledger.dumps(ledger.build()), ledger.dumps(built()))

    def test_dumps_sorted_roundtrip(self):
        text = ledger.dumps(built())
        self.assertEqual(ledger.dumps(json.loads(text)), text)

    def test_runner_cli_exit_zero_and_writes_out(self):
        out = os.path.join(os.environ.get("TMPDIR", "/tmp"), "r5_ledger_test_out.json")
        proc = subprocess.run([sys.executable, "-B", os.path.join(PKG, "runner.py"), "--out", out],
                              capture_output=True, text=True)
        try:
            self.assertEqual(proc.returncode, 0, proc.stderr)
            with open(out, encoding="utf-8") as fh:
                self.assertEqual(fh.read(), ledger.dumps(built()))
        finally:
            if os.path.exists(out):
                os.remove(out)

    def test_no_timestamps_in_output(self):
        text = ledger.dumps(built())
        self.assertNotRegex(text, r"\d{4}-\d{2}-\d{2}T")


if __name__ == "__main__":
    unittest.main()
