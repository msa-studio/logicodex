"""unittest coverage for the R8 static native-readiness audit."""
import copy
import json
import os
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
PKG = os.path.dirname(HERE)
sys.path.insert(0, PKG)

import audit  # noqa: E402
import audit_data as D  # noqa: E402

RUNNER = os.path.join(PKG, "runner.py")


class AuditTests(unittest.TestCase):
    def setUp(self):
        self.doc = audit.build()

    def lane(self, lid):
        return next(l for l in self.doc["lanes"] if l["id"] == lid)

    def errs(self, doc):
        return audit.validate(doc)

    def test_baseline_validates_clean(self):
        self.assertEqual(self.errs(self.doc), [])

    def test_lane_ids_exact(self):
        self.assertEqual([l["id"] for l in self.doc["lanes"]], ["NQ-%02d" % i for i in range(1, 11)])

    def test_lane_id_removed_detected(self):
        d = copy.deepcopy(self.doc)
        d["lanes"].pop()
        self.assertTrue(any("lane ids" in e for e in self.errs(d)))

    def test_status_vocabulary(self):
        for l in self.doc["lanes"]:
            self.assertIn(l["status"], D.STATUSES)

    def test_status_matches_derivation(self):
        for l in self.doc["lanes"]:
            src = next(x for x in D.LANES if x["id"] == l["id"])
            self.assertEqual(l["status"], audit.derive_status(src))

    def test_expected_status_counts(self):
        c = self.doc["summary"]["counts_by_status"]
        self.assertEqual(c["BLOCKED_OWNER_DECISION"], 1)
        self.assertEqual(c["COMMAND_CONTRACT_UNVERIFIED"], 7)
        self.assertEqual(c["PARTIAL_HOST_EVIDENCE"], 2)
        self.assertEqual(sum(c.values()), 10)

    def test_forbidden_status_tokens_absent(self):
        for l in self.doc["lanes"]:
            for k in ("status", "command_contract_status", "source_evidence_class"):
                for tok in D.FORBIDDEN_STATUS_TOKENS:
                    self.assertNotIn(tok, l[k].split("_") if tok != "VERIFIED_PASS" else [])

    def test_forbidden_status_token_detected(self):
        d = copy.deepcopy(self.doc)
        d["lanes"][0]["status"] = "PASS"
        self.assertTrue(self.errs(d))

    def test_no_forbidden_keys_anywhere(self):
        for _, key in audit._walk(self.doc):
            for part in D.FORBIDDEN_KEY_PARTS:
                self.assertNotIn(part, str(key).lower())

    def test_forbidden_key_injection_detected(self):
        d = copy.deepcopy(self.doc)
        d["summary"]["winner"] = "M13"
        self.assertTrue(any("forbidden key" in e for e in self.errs(d)))

    def test_no_lane_executable(self):
        for l in self.doc["lanes"]:
            self.assertIs(l["executable"], False)
            self.assertIs(l["proposed_probe_command"]["executable"], False)
            self.assertIs(l["proposed_probe_command"]["candidate_placeholder"], True)

    def test_executable_flag_detected(self):
        d = copy.deepcopy(self.doc)
        d["lanes"][2]["executable"] = True
        self.assertTrue(any("executable" in e for e in self.errs(d)))

    def test_no_native_execution_claimed(self):
        self.assertIs(self.doc["disposition"]["native_execution_performed"], False)
        self.assertIs(self.doc["summary"]["native_execution_performed"], False)
        self.assertIs(self.doc["static_audit_only"], True)

    def test_native_execution_true_detected(self):
        d = copy.deepcopy(self.doc)
        d["disposition"]["native_execution_performed"] = True
        self.assertTrue(self.errs(d))

    def test_disposition_non_claims(self):
        disp = self.doc["disposition"]
        self.assertIs(disp["production_implementation_authorized"], False)
        self.assertIs(disp["stage_b_closed"], False)
        self.assertIs(disp["memory_model_decided"], False)
        self.assertEqual(disp["open_decisions"], {"OD-MEM-4": "UNRESOLVED", "OD-RFP-1": "UNRESOLVED"})

    def test_open_decision_resolution_detected(self):
        d = copy.deepcopy(self.doc)
        d["disposition"]["open_decisions"]["OD-RFP-1"] = "RESOLVED"
        self.assertTrue(any("UNRESOLVED" in e for e in self.errs(d)))

    def test_all_anchors_resolve(self):
        anchors = []
        for l in self.doc["lanes"]:
            anchors += l["observed_source_anchors"] + l["existing_test_anchors"]
            for c in l["flag_claims"]:
                anchors += c["anchors"]
        self.assertGreater(len(anchors), 30)
        for a in anchors:
            errs = []
            audit.check_anchor(a, audit.ROOT, "t", errs)
            self.assertEqual(errs, [], a)

    def test_bad_anchor_symbol_detected(self):
        errs = []
        audit.check_anchor({"path": "src/layout.rs", "line": 85, "symbol": "no_such_symbol_xyz"}, audit.ROOT, "t", errs)
        self.assertTrue(errs)

    def test_missing_anchor_path_and_line_range_detected(self):
        e1, e2, e3 = [], [], []
        audit.check_anchor({"path": "src/nope.rs", "line": 1, "symbol": "x"}, audit.ROOT, "t", e1)
        audit.check_anchor({"path": "src/layout.rs", "line": 10 ** 7, "symbol": "x"}, audit.ROOT, "t", e2)
        audit.check_anchor({"path": "src/layout.rs", "line": True, "symbol": "x"}, audit.ROOT, "t", e3)
        self.assertTrue(e1 and e2 and e3)

    def test_unsupported_flag_claim_detected(self):
        d = copy.deepcopy(self.doc)
        c = self.lane("NQ-01")["flag_claims"][0]
        dc = next(x for x in d["lanes"] if x["id"] == "NQ-01")["flag_claims"][0]
        self.assertEqual(c["flag"], "--emit-diagnostics")
        dc["verified_in_source"] = True
        dc["anchors"] = [D.A("src/main.rs", 175, "Check {")]
        self.assertTrue(any("unsupported flag claim" in e for e in self.errs(d)))

    def test_external_tool_flag_cannot_be_verified(self):
        d = copy.deepcopy(self.doc)
        c = next(x for x in d["lanes"] if x["id"] == "NQ-03")["flag_claims"][0]
        c["verified_in_source"] = True
        self.assertTrue(any("external-tool" in e for e in self.errs(d)))

    def test_cli_flags_derived_from_source(self):
        flags = audit.cli_flags()
        for f in ("--emit-ir", "--object-only", "--target", "--dict"):
            self.assertIn(f, flags)
        for f in ("--emit-llvm-ir", "--dump-hir", "--freestanding", "--emit-diagnostics"):
            self.assertNotIn(f, flags)

    def test_only_target_flag_verified(self):
        verified = [c["flag"] for l in self.doc["lanes"] for c in l["flag_claims"] if c["verified_in_source"]]
        self.assertEqual(verified, ["--target"])

    def test_observed_surface_not_adopted(self):
        n = 0
        for l in self.doc["lanes"]:
            s = l["observed_cli_surface"]
            if s:
                n += 1
                self.assertIs(s["adopted"], False)
        self.assertEqual(n, 4)

    def test_adopted_surface_detected(self):
        d = copy.deepcopy(self.doc)
        next(x for x in d["lanes"] if x["id"] == "NQ-05")["observed_cli_surface"]["adopted"] = True
        self.assertTrue(any("adopted" in e for e in self.errs(d)))

    def test_findings_observed_not_fixed(self):
        ids = {f["id"]: f for f in self.doc["foundation_findings"]}
        self.assertIn("F-LO-001", ids)
        self.assertIn("F-LO-002", ids)
        for f in ids.values():
            self.assertEqual(f["status"], "OBSERVED_NOT_FIXED")

    def test_gate_and_candidate_maps(self):
        self.assertEqual(set(self.doc["gate_map"]), set(D.GATES))
        self.assertEqual(set(self.doc["candidate_map"]), {"M00", "M13", "M14", "M15"})
        for lanes in self.doc["candidate_map"].values():
            self.assertEqual(lanes, sorted(D.LANE_IDS))

    def test_matches_r7_plan(self):
        r7 = audit._load_r7(audit.ROOT)
        r7_lanes = {l["id"]: l for l in r7.LANES}
        for l in self.doc["lanes"]:
            self.assertEqual(r7_lanes[l["id"]]["command_contract"]["argv_template"],
                             l["proposed_probe_command"]["argv_template"])

    def test_non_claims_present(self):
        text = " ".join(self.doc["non_claims"])
        self.assertIn("no native Logicodex execution", text)
        self.assertIn("no Stage B closure", text)

    def test_deterministic_build(self):
        self.assertEqual(audit.dumps(audit.build()), audit.dumps(audit.build()))
        text = audit.dumps(self.doc)
        self.assertEqual(audit.dumps(json.loads(text)), text)

    def test_no_timestamps_or_absolute_paths_in_output(self):
        text = audit.dumps(self.doc)
        self.assertNotIn("/home/", text)
        self.assertNotRegex(text, r"\d{4}-\d{2}-\d{2}T")


class RunnerTests(unittest.TestCase):
    def run_runner(self, out):
        return subprocess.run([sys.executable, "-B", RUNNER, "--out", out], capture_output=True, text=True)

    def test_runner_writes_identical_deterministic_json(self):
        with tempfile.TemporaryDirectory() as td:
            a, b = os.path.join(td, "a.json"), os.path.join(td, "sub", "b.json")
            ra, rb = self.run_runner(a), self.run_runner(b)
            self.assertEqual((ra.returncode, rb.returncode), (0, 0), ra.stderr + rb.stderr)
            with open(a, "rb") as fa, open(b, "rb") as fb:
                self.assertEqual(fa.read(), fb.read())
            with open(a, encoding="utf-8") as fh:
                self.assertEqual(json.load(fh)["schema"], D.SCHEMA)

    def test_runner_stdout_mode(self):
        r = subprocess.run([sys.executable, "-B", RUNNER], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(json.loads(r.stdout)["summary"]["lane_count"], 10)


if __name__ == "__main__":
    unittest.main()
