import copy
import json
import os
import subprocess
import sys
import tempfile
import unittest

import options
import package

HERE = os.path.dirname(os.path.abspath(__file__))
RUNNER = os.path.join(HERE, "..", "runner.py")
DOC = package.build()


def fresh():
    return copy.deepcopy(DOC)


class TestOptions(unittest.TestCase):
    def test_validates_clean(self):
        self.assertEqual(package.validate(fresh()), [])

    def test_exact_option_ids(self):
        self.assertEqual([o["id"] for o in DOC["options"]], list("ABCDEF"))

    def test_option_names_match_brief(self):
        names = {o["id"]: o["name"] for o in DOC["options"]}
        self.assertEqual(names["A"], "Single restricted semantic model")
        self.assertIn("multiple storage policies", names["B"])
        self.assertIn("selective dynamic safety", names["C"])
        self.assertIn("selective shared ownership", names["D"])
        self.assertIn("Profile-aware", names["E"])
        self.assertIn("Novel", names["F"])

    def test_option_keys(self):
        for o in DOC["options"]:
            self.assertEqual(tuple(sorted(o)), package.OPTION_KEYS)

    def test_dispositions_allowed(self):
        for o in DOC["options"]:
            self.assertIn(o["disposition"], options.DISPOSITIONS)

    def test_f_is_not_tested(self):
        f = [o for o in DOC["options"] if o["id"] == "F"][0]
        self.assertEqual(f["disposition"], "NOT_TESTED")
        self.assertEqual(f["evidence_confidence"], "NONE")

    def test_every_option_has_blockers_and_risks(self):
        for o in DOC["options"]:
            self.assertTrue(o["strongest_blockers"] and o["known_risks"] and o["deferred_questions"])

    def test_option_refs_resolve(self):
        ids = {e["id"] for e in DOC["evidence_map"]}
        for o in DOC["options"]:
            self.assertTrue(set(o["supporting_evidence_refs"]) <= ids)


class TestDecisions(unittest.TestCase):
    def test_required_ids(self):
        have = {d["id"] for d in DOC["owner_decisions"]}
        for need in ("OD-UNIFIED-SEMANTICS", "OD-DEFAULT-OWNERSHIP", "OD-OPTIONAL-DYNAMIC-SHARED", "OD-TARGET-LAYOUT",
                     "OD-HIR", "OD-RFP-1", "OD-FIRST-SLICE", "OD-DEFERRED-MECHANISMS"):
            self.assertIn(need, have)

    def test_decision_keys(self):
        for d in DOC["owner_decisions"]:
            self.assertEqual(tuple(sorted(d)), package.DECISION_KEYS)

    def test_decision_content_nonempty(self):
        for d in DOC["owner_decisions"]:
            for k in ("options", "evidence_refs", "tradeoffs", "risks", "consequence_of_choice", "consequence_of_deferral"):
                self.assertTrue(d[k], (d["id"], k))

    def test_no_decision_is_resolved(self):
        for d in DOC["owner_decisions"]:
            self.assertIn(d["status"], options.DECISION_STATUSES)
            self.assertNotIn("RESOLVED", d["status"].replace("UNRESOLVED", ""))

    def test_od_rfp_1_unresolved(self):
        d = [x for x in DOC["owner_decisions"] if x["id"] == "OD-RFP-1"][0]
        self.assertEqual(d["status"], "UNRESOLVED_OWNER_CONTROLLED")
        self.assertEqual(DOC["od_rfp_1"]["status"], "UNRESOLVED_OWNER_CONTROLLED")

    def test_decision_refs_resolve(self):
        ids = {e["id"] for e in DOC["evidence_map"]}
        for d in DOC["owner_decisions"]:
            self.assertTrue(set(d["evidence_refs"]) <= ids)


class TestEvidenceAndGates(unittest.TestCase):
    def test_paths_exist(self):
        for e in DOC["evidence_map"]:
            self.assertTrue(os.path.isfile(os.path.join(package.ROOT, e["path"])), e["path"])

    def test_all_stages_mapped(self):
        self.assertEqual({e["stage"] for e in DOC["evidence_map"]}, {"R0", "R1", "R2", "R3", "R4", "R5"})

    def test_missing_native_evidence_recorded(self):
        for e in DOC["evidence_map"]:
            self.assertTrue(e["missing_native_evidence"])

    def test_gates_complete_and_never_pass(self):
        self.assertEqual(sorted(DOC["hard_gate_status"]), sorted(package.GATES))
        for v in DOC["hard_gate_status"].values():
            self.assertIn(v["status"], package.GATE_STATUSES)
            self.assertNotIn("PASS", v["per_r5_row"].values())

    def test_rfp_gates_blocked(self):
        self.assertEqual(DOC["hard_gate_status"]["DS-6"]["status"], "BLOCKED_OWNER_DECISION")
        self.assertEqual(DOC["hard_gate_status"]["HG-6"]["status"], "BLOCKED_OWNER_DECISION")


class TestValidatorRejects(unittest.TestCase):
    def test_missing_option(self):
        d = fresh()
        d["options"].pop()
        self.assertTrue(package.validate(d))

    def test_extra_option(self):
        d = fresh()
        d["options"].append(dict(d["options"][0], id="G"))
        self.assertTrue(package.validate(d))

    def test_forbidden_key(self):
        for key in ("score", "ranking", "recommendation", "selected_option", "winner"):
            d = fresh()
            d["options"][0][key] = 1
            self.assertTrue(any("forbidden key" in x for x in package.validate(d)), key)

    def test_forbidden_nested_key(self):
        d = fresh()
        d["owner_decisions"][0]["tradeoffs_overall"] = []
        self.assertTrue(package.validate(d))

    def test_gate_pass_rejected(self):
        d = fresh()
        d["hard_gate_status"]["HG-1"]["status"] = "PASS"
        self.assertTrue(package.validate(d))

    def test_bad_evidence_path(self):
        d = fresh()
        d["evidence_map"][0]["path"] = "research/does/not/exist.md"
        self.assertTrue(any("path missing" in x for x in package.validate(d)))

    def test_resolved_od_rfp_1_rejected(self):
        d = fresh()
        for x in d["owner_decisions"]:
            if x["id"] == "OD-RFP-1":
                x["status"] = "UNRESOLVED"
        self.assertTrue(package.validate(d))

    def test_missing_decision(self):
        d = fresh()
        d["owner_decisions"] = [x for x in d["owner_decisions"] if x["id"] != "OD-HIR"]
        self.assertTrue(package.validate(d))

    def test_unknown_ref(self):
        d = fresh()
        d["options"][0]["supporting_evidence_refs"].append("E-NOPE")
        self.assertTrue(package.validate(d))


class TestDeterminism(unittest.TestCase):
    def test_rerun_equal(self):
        self.assertEqual(package.dumps(package.build()), package.dumps(DOC))

    def test_dumps_sorted(self):
        text = package.dumps(DOC)
        self.assertEqual(package.dumps(json.loads(text)), text)

    def test_runner_cli(self):
        with tempfile.TemporaryDirectory() as td:
            out = os.path.join(td, "o.json")
            r = subprocess.run([sys.executable, RUNNER, "--out", out], capture_output=True, text=True)
            self.assertEqual(r.returncode, 0, r.stderr)
            with open(out, encoding="utf-8") as fh:
                self.assertEqual(fh.read(), r.stdout)


if __name__ == "__main__":
    unittest.main()
