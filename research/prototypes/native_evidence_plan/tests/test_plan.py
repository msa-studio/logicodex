import copy
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PKG = os.path.dirname(HERE)
sys.path.insert(0, PKG)

import plan  # noqa: E402


def fresh():
    return json.loads(plan.dumps(plan.build()))


class PlanTests(unittest.TestCase):
    def setUp(self):
        self.doc = fresh()

    def problems(self, doc=None):
        return plan.validate(doc if doc is not None else self.doc)

    def lane(self, lid):
        return next(l for l in self.doc["lanes"] if l["id"] == lid)

    def test_baseline_valid(self):
        self.assertEqual(self.problems(), [])

    def test_exact_lane_ids(self):
        self.assertEqual([l["id"] for l in self.doc["lanes"]], list(plan.LANE_IDS))
        self.assertGreaterEqual(len(self.doc["lanes"]), 10)

    def test_extra_lane_rejected(self):
        self.doc["lanes"].append(copy.deepcopy(self.doc["lanes"][0]))
        self.assertTrue(self.problems())

    def test_missing_lane_rejected(self):
        self.doc["lanes"].pop()
        self.assertTrue(self.problems())

    def test_status_vocabulary(self):
        for l in self.doc["lanes"]:
            self.assertIn(l["status"], plan.STATUSES)
        self.lane("NQ-01")["status"] = "OBSERVED"
        self.assertTrue(any("bad status" in p for p in self.problems()))

    def test_pass_claim_rejected(self):
        self.lane("NQ-01")["status"] = "PASS"
        self.assertTrue(self.problems())
        d = fresh()
        d["blockers"][0]["status"] = "PASS"
        self.assertTrue(any("forbidden status token" in p for p in plan.validate(d)))

    def test_no_pass_string_values_in_output(self):
        for kind, _, val in plan._walk(self.doc):
            if kind == "str":
                self.assertNotIn(val, plan.FORBIDDEN_STATUS_TOKENS)

    def test_all_lanes_not_executed(self):
        for l in self.doc["lanes"]:
            self.assertEqual(l["execution_state"], "NOT_EXECUTED")
        self.lane("NQ-03")["execution_state"] = "EXECUTED"
        self.assertTrue(self.problems())

    def test_lane_required_fields(self):
        for l in self.doc["lanes"]:
            self.assertEqual(tuple(sorted(l)), plan.LANE_KEYS)
            for k in ("evidence_class", "acceptance_predicate", "expected_observable_evidence", "rollback_disposal"):
                self.assertTrue(l[k], (l["id"], k))
            self.assertTrue(l["failure_classification"])

    def test_lane_key_removed_rejected(self):
        del self.lane("NQ-02")["rollback_disposal"]
        self.assertTrue(self.problems())

    def test_exact_gate_mappings(self):
        self.assertEqual(self.doc["gate_to_lanes"], plan.GATE_MAP)
        self.assertEqual(sorted(plan.GATE_MAP), sorted(plan.GATES))

    def test_gate_mapping_tamper_rejected(self):
        self.lane("NQ-01")["gates"] = ["DS-1"]
        d = json.loads(json.dumps(self.doc))
        d["gate_to_lanes"]["HG-1"] = ["NQ-01"]
        self.assertTrue(any("HG-1" in p for p in plan.validate(d)))

    def test_every_gate_has_a_lane(self):
        for g, ls in self.doc["gate_to_lanes"].items():
            self.assertTrue(ls, g)

    def test_candidate_mapping(self):
        self.assertEqual(sorted(self.doc["candidate_lanes"]), ["M00", "M13", "M14", "M15"])
        for c, ls in self.doc["candidate_lanes"].items():
            self.assertEqual(ls, list(plan.LANE_IDS), c)

    def test_source_paths_exist(self):
        for l in self.doc["lanes"]:
            for s in l["prerequisite_sources"]:
                self.assertTrue(os.path.isfile(os.path.join(plan.ROOT, s)), s)

    def test_missing_source_rejected(self):
        self.lane("NQ-01")["prerequisite_sources"].append("src/does_not_exist.rs")
        self.assertTrue(any("source path missing" in p for p in self.problems()))

    def test_probe_locations_research_only_and_absent(self):
        for l in self.doc["lanes"]:
            self.assertTrue(l["proposed_probe_location"].startswith(plan.PLAN_DIR + "/"))
            self.assertFalse(os.path.exists(os.path.join(plan.ROOT, l["proposed_probe_location"])))
            self.assertTrue(l["command_contract"]["not_executed_by_this_package"])
            self.assertTrue(l["command_contract"]["writes_only_under"].startswith(plan.PLAN_DIR + "/"))

    def test_probe_location_outside_rejected(self):
        self.lane("NQ-01")["proposed_probe_location"] = "tests/probe"
        self.assertTrue(self.problems())

    def test_blockers_present(self):
        ids = {b["id"] for b in self.doc["blockers"]}
        self.assertEqual(ids, {"BLK-OD-RFP-1", "BLK-PRODUCTION-AUTH", "BLK-NATIVE-ARTIFACT", "BLK-OD-FIRST-SLICE", "BLK-F-LO-001"})
        by = {b["id"]: b for b in self.doc["blockers"]}
        self.assertEqual(by["BLK-OD-RFP-1"]["status"], "UNRESOLVED_OWNER_CONTROLLED")
        self.assertIn("OD-MEM-4", by["BLK-OD-RFP-1"]["title"])
        self.assertEqual(by["BLK-F-LO-001"]["status"], "OPEN_UNFIXED")

    def test_blocker_mapping_to_lanes(self):
        self.assertIn("BLK-F-LO-001", self.lane("NQ-03")["blocked_by"])
        self.assertIn("BLK-F-LO-001", self.lane("NQ-06")["blocked_by"])
        self.assertIn("BLK-OD-RFP-1", self.lane("NQ-08")["blocked_by"])
        self.assertEqual(self.lane("NQ-08")["status"], "BLOCKED_OWNER_DECISION")
        for l in self.doc["lanes"]:
            self.assertIn("BLK-PRODUCTION-AUTH", l["blocked_by"])

    def test_production_authorization_matches_mandate(self):
        with open(os.path.join(plan.ROOT, plan.GOV_MANDATE), encoding="utf-8") as fh:
            self.assertFalse(json.load(fh)["production_implementation_authorized"])

    def test_gate_order_required_edges(self):
        edges = [tuple(e) for e in self.doc["gate_order_graph"]["edges"]]
        for e in plan.REQUIRED_EDGES:
            self.assertIn(e, edges)

    def test_foundation_before_candidate(self):
        edges = [tuple(e) for e in self.doc["gate_order_graph"]["edges"]]
        for l in self.doc["lanes"]:
            if l["tier"] == plan.FOUNDATION:
                self.assertIn((l["id"], "CANDIDATE_NATIVE_QUALIFICATION_START"), edges)
            else:
                self.assertIn(("CANDIDATE_NATIVE_QUALIFICATION_START", l["id"]), edges)

    def test_graph_acyclic_and_cycle_detected(self):
        g = self.doc["gate_order_graph"]
        self.assertTrue(plan._acyclic(g["nodes"], [tuple(e) for e in g["edges"]]))
        self.assertFalse(plan._acyclic(["a", "b"], [("a", "b"), ("b", "a")]))

    def test_missing_edge_rejected(self):
        self.doc["gate_order_graph"]["edges"] = [e for e in self.doc["gate_order_graph"]["edges"] if e != ["NQ-02", "NQ-05"]]
        self.assertTrue(any("missing gate-order edge" in p for p in self.problems()))

    def test_forbidden_keys_rejected(self):
        for key in ("score", "ranking", "recommendation", "selected_model", "winner"):
            d = fresh()
            d["lanes"][0][key] = 1
            self.assertTrue(any("forbidden key" in p for p in plan.validate(d)), key)

    def test_no_forbidden_keys_present(self):
        for kind, path, val in plan._walk(self.doc):
            if kind == "key":
                self.assertFalse(any(x in val.lower() for x in plan.FORBIDDEN_KEY_PARTS), path)

    def test_disposition_non_claims(self):
        d = self.doc["disposition"]
        for k in ("candidate_choice_made", "candidate_order_imposed", "stage_b_closed", "production_implementation_authorized",
                  "native_execution_performed", "any_gate_passed"):
            self.assertIs(d[k], False, k)
        self.assertEqual(d["od_rfp_1"], "UNRESOLVED_OWNER_CONTROLLED")
        d["stage_b_closed"] = True
        self.assertTrue(any("disposition" in p for p in self.problems()))

    def test_evidence_class_is_plan_only(self):
        self.assertEqual(self.doc["evidence_class"], plan.PLAN_EVIDENCE_CLASS)
        self.assertNotIn("HOST_REFERENCE_EXPERIMENT", self.doc["evidence_class"])

    def test_deterministic_rerun(self):
        self.assertEqual(plan.dumps(plan.build()), plan.dumps(plan.build()))
        text = plan.dumps(plan.build())
        self.assertEqual(text, json.dumps(json.loads(text), indent=2, sort_keys=True) + "\n")

    def test_runner_writes_json_and_exits_zero(self):
        with tempfile.TemporaryDirectory() as td:
            out = os.path.join(td, "out.json")
            r = subprocess.run([sys.executable, os.path.join(PKG, "runner.py"), "--out", out],
                               capture_output=True, text=True, cwd=td)
            self.assertEqual(r.returncode, 0, r.stderr)
            with open(out, encoding="utf-8") as fh:
                self.assertEqual(fh.read(), plan.dumps(plan.build()))

    def test_every_lane_dimension_covered(self):
        dims = " ".join(l["dimension"] for l in self.doc["lanes"]).lower()
        for needle in ("semantic_gate", "hir", "target propagation", "checked arithmetic", "llvm", "abi",
                       "freestanding", "checked failure", "ownership", "parity"):
            self.assertIn(needle, dims)


if __name__ == "__main__":
    unittest.main()
