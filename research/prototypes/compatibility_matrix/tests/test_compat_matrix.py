import copy
import io
import json
import os
import unittest
from contextlib import redirect_stderr, redirect_stdout

import matrix
import runner
import semantics

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def report():
    return json.loads(runner.dumps(runner.build_report()))


def row(rep, rid):
    return next(r for r in rep["rows"] if r["id"] == rid)


class SemanticsTests(unittest.TestCase):
    def test_eight_dimensions(self):
        self.assertEqual(sorted(semantics.DIMENSIONS), sorted([
            "value_independence", "affine_ownership", "scoped_mutable_access", "region_lifetime",
            "shared_immutable_ownership", "generational_handles", "failure_identity",
            "profile_runtime_dependency"]))

    def test_seven_mechanisms(self):
        self.assertEqual(len(semantics.MECHANISMS), 7)

    def test_mechanism_serves_known_dimensions(self):
        for m, v in semantics.MECHANISMS.items():
            for d in v["serves"]:
                self.assertIn(d, semantics.DIMENSIONS, m)

    def test_dimension_and_mechanism_names_disjoint(self):
        self.assertFalse(set(semantics.DIMENSIONS) & set(semantics.MECHANISMS))


class MatrixTests(unittest.TestCase):
    def test_required_rows_present(self):
        ids = [r["id"] for r in report()["rows"]]
        for rid in runner.REQUIRED_ROW_IDS:
            self.assertIn(rid, ids)

    def test_row_ids_unique(self):
        ids = [r["id"] for r in matrix.ROWS]
        self.assertEqual(len(ids), len(set(ids)))

    def test_required_fields_on_every_row(self):
        for r in report()["rows"]:
            for f in runner.REQUIRED_FIELDS:
                self.assertIn(f, r)

    def test_native_status_everywhere(self):
        for r in report()["rows"]:
            self.assertEqual(r["native_status"], "NOT_NATIVE_LOGICODEX_EXECUTION")

    def test_whole_models_not_tested(self):
        rep = report()
        for rid in ("CM.M13", "CM.M14", "CM.M15", "CM.M14_RA", "CM.M15_RA"):
            self.assertEqual(row(rep, rid)["observed_host_status"], "HYPOTHESIS_NOT_TESTED")
            self.assertEqual(row(rep, rid)["observed_scenarios"], [])

    def test_boundary_rows_mixed(self):
        rep = report()
        for rid in ("CM.STACK_REGION", "CM.REGION_VALUE", "CM.OWNED_SHARED", "CM.HANDLE_BORROW",
                    "CM.M13_GR", "CM.M13_OPTIONAL_RC"):
            self.assertEqual(row(rep, rid)["observed_host_status"], "HOST_OBSERVED_MIXED")

    def test_exact_scenario_ids(self):
        r = row(report(), "CM.HANDLE_BORROW")
        self.assertEqual([o["scenario"] for o in r["observed_scenarios"]],
                         ["F8.handle_resolve.live", "F8.handle_resolve.stale",
                          "F8.handle_resolve.alias_conflict"])

    def test_every_f8_scenario_cited_somewhere(self):
        cited = {o["scenario"] for r in report()["rows"] for o in r["observed_scenarios"]}
        self.assertEqual(cited, set(runner.live_f8_outcomes()))

    def test_derive_status_all_cases(self):
        self.assertEqual(matrix.derive_status([]), "HYPOTHESIS_NOT_TESTED")
        self.assertEqual(matrix.derive_status(["F8.handle_resolve.live"]), "HOST_OBSERVED_COMPATIBLE")
        self.assertEqual(matrix.derive_status(["F8.handle_resolve.stale"]), "HOST_OBSERVED_BLOCKED")
        self.assertEqual(matrix.derive_status(
            ["F8.handle_resolve.live", "F8.handle_resolve.stale"]), "HOST_OBSERVED_MIXED")

    def test_no_forbidden_status_vocabulary(self):
        text = runner.dumps(runner.build_report()).lower()
        for w in ("production-compatible", "selected", "winner", "recommended"):
            self.assertNotIn(w, text)

    def test_no_numeric_scores(self):
        for r in report()["rows"]:
            self.assertFalse({"score", "rank", "rating"} & set(r))


class RunnerTests(unittest.TestCase):
    def test_validate_clean(self):
        self.assertEqual(runner.validate(report()), [])

    def test_rerun_equal(self):
        self.assertEqual(runner.dumps(runner.build_report()), runner.dumps(runner.build_report()))

    def test_json_sorted(self):
        text = runner.dumps(runner.build_report())
        self.assertEqual(json.dumps(json.loads(text), indent=2, sort_keys=True) + "\n", text)

    def test_detects_duplicate_id(self):
        rep = report()
        rep["rows"].append(copy.deepcopy(rep["rows"][0]))
        self.assertTrue(any("duplicate row id" in e for e in runner.validate(rep)))

    def test_detects_missing_field(self):
        rep = report()
        del rep["rows"][0]["boundary"]
        self.assertTrue(any("missing field boundary" in e for e in runner.validate(rep)))

    def test_detects_bad_status(self):
        rep = report()
        row(rep, "CM.M13")["observed_host_status"] = "PRODUCTION_COMPATIBLE"
        self.assertTrue(any("bad status" in e for e in runner.validate(rep)))

    def test_detects_unsupported_observation_claim(self):
        rep = report()
        row(rep, "CM.M13")["observed_host_status"] = "HOST_OBSERVED_COMPATIBLE"
        self.assertTrue(any("inconsistent" in e for e in runner.validate(rep)))

    def test_detects_mixed_row_stored_as_non_derived_status(self):
        for bad in ("HOST_OBSERVED_COMPATIBLE", "HOST_OBSERVED_BLOCKED"):
            rep = report()
            row(rep, "CM.HANDLE_BORROW")["observed_host_status"] = bad
            errs = runner.validate(rep)
            self.assertTrue(any("!= derived" in e and "CM.HANDLE_BORROW" in e for e in errs), bad)

    def test_detects_invalid_observation_kind(self):
        rep = report()
        row(rep, "CM.HANDLE_BORROW")["observed_scenarios"][0]["kind"] = "MAYBE"
        self.assertTrue(any("invalid observation kind" in e for e in runner.validate(rep)))

    def test_detects_stale_snapshot(self):
        rep = report()
        row(rep, "CM.HANDLE_BORROW")["observed_scenarios"][0]["outcome"] = "SOMETHING_ELSE"
        self.assertTrue(any("!= live" in e for e in runner.validate(rep)))

    def test_detects_unknown_scenario(self):
        rep = report()
        row(rep, "CM.HANDLE_BORROW")["observed_scenarios"][0]["scenario"] = "F8.nope"
        self.assertTrue(any("not in live F8 corpus" in e for e in runner.validate(rep)))

    def test_detects_wrong_native_status(self):
        rep = report()
        row(rep, "CM.M13")["native_status"] = "NATIVE"
        self.assertTrue(any("native_status" in e for e in runner.validate(rep)))

    def test_main_exit_zero_and_out_file(self):
        out = os.path.join(os.environ.get("TMPDIR", "/tmp"), "cm_test_out.json")
        with redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
            self.assertEqual(runner.main(["--out", out]), 0)
        with open(out) as fh:
            self.assertEqual(fh.read(), runner.dumps(runner.build_report()))
        os.remove(out)


class ReadmeTests(unittest.TestCase):
    def setUp(self):
        with open(os.path.join(HERE, "README.md")) as fh:
            self.text = fh.read()

    def test_readme_boundaries(self):
        for w in ("D9", "semantic_gate", "HIR", "LayoutEngine", "LLVM", "NOT_TESTED",
                  "host-simulation", "NOT_NATIVE_LOGICODEX_EXECUTION"):
            self.assertIn(w, self.text)


if __name__ == "__main__":
    unittest.main()
