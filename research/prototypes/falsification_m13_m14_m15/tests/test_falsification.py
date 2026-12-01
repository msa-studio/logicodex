import ast
import io
import json
import os
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout

import f1_mvs_copy as f1
import f2_affine as f2
import f3_refs as f3
import f5_generations as f5
import f6_refcount as f6
import f8_boundaries as f8
import falsify_runner as runner
from scenario import Scenario

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def read(name):
    with open(os.path.join(HERE, name)) as fh:
        return fh.read()


def run_main(scenarios=None):
    out, err = io.StringIO(), io.StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        rc = runner.main([], scenarios=scenarios)
    return rc, out.getvalue(), err.getvalue()


class F1Tests(unittest.TestCase):
    def test_naive_cost_scales_with_size_and_transfers(self):
        for n in f1.SIZES:
            c = f1.simulate("naive_deep_copy", n, 4)["counters"]
            self.assertEqual((c["element_copies"], c["bytes_copied"]), (4 * n, 4 * n * 8))

    def test_move_and_destination_copy_nothing(self):
        for s in ("move_transfer", "destination_style"):
            c = f1.simulate(s, 4096, 4)["counters"]
            self.assertEqual((c["element_copies"], c["bytes_copied"]), (0, 0))
        self.assertEqual(f1.simulate("move_transfer", 8, 4)["counters"]["moves"], 4)

    def test_elision_counters_partition_requests(self):
        c = f1.simulate("copy_elision", 256, 4, (True, False, True, False))["counters"]
        self.assertEqual((c["copies_requested"], c["copies_elided"], c["copies_performed"]), (4, 2, 2))
        self.assertEqual(c["element_copies"], 512)

    def test_move_inapplicable_when_source_live(self):
        r = f1.simulate("move_transfer", 8, 4, (False, True, False, False))
        self.assertEqual((r["outcome"], r["boundary"]), ("MOVE_INAPPLICABLE_SOURCE_LIVE", 1))

    def test_elision_gives_no_saving_when_all_sources_live(self):
        live = f1.simulate("copy_elision", 16, 4, (True,) * 4)["counters"]
        naive = f1.simulate("naive_deep_copy", 16, 4)["counters"]
        self.assertEqual(live["bytes_copied"], naive["bytes_copied"])

    def test_no_wall_clock_in_output(self):
        self.assertNotIn("time", json.dumps(f1.simulate("naive_deep_copy", 4, 2)).lower())


class F2Tests(unittest.TestCase):
    def test_label_is_host_model(self):
        self.assertEqual(f2.analyze(f2.CASES["straight_use_then_move"])["label"],
                         "HOST_MODEL_NOT_COMPILER_PROOF")

    def test_use_after_move_rejected(self):
        self.assertEqual(f2.analyze(f2.CASES["straight_move_then_use"])["errors"],
                         ["USE_AFTER_MOVE:a"])

    def test_branch_join_is_maybe_moved(self):
        r = f2.analyze(f2.CASES["branch_one_move_then_use"])
        self.assertEqual(r["errors"], ["MAYBE_MOVED:a"])
        self.assertEqual(r["final"]["a"], ["M", "O"])

    def test_three_states_needed_for_drop_obligation(self):
        full = f2.analyze(f2.CASES["branch_one_move_no_use"])
        self.assertEqual(full["drop_plan"], {"a": "DROP_FLAG_REQUIRED"})
        for mode in ("collapse_to_moved", "collapse_to_owned"):
            self.assertNotEqual(f2.analyze(f2.CASES["branch_one_move_no_use"], mode)["drop_plan"],
                                full["drop_plan"])

    def test_collapse_to_owned_accepts_maybe_moved_use(self):
        r = f2.analyze(f2.CASES["branch_one_move_then_use"], "collapse_to_owned")
        self.assertEqual(r["errors"], [])

    def test_loop_move_reaches_fixpoint_with_maybe_moved(self):
        r = f2.analyze(f2.CASES["loop_move_in_body"])
        self.assertEqual((r["errors"], r["loop_iterations"]), (["MAYBE_MOVED:a"], 2))

    def test_loop_redefine_after_move_is_accepted(self):
        self.assertEqual(f2.analyze(f2.CASES["loop_move_then_redefine"])["errors"], [])

    def test_variable_defined_in_one_branch_is_out_of_scope(self):
        self.assertEqual(f2.analyze(f2.CASES["branch_def_one_side"])["errors"], ["UNBOUND:b"])

    def test_full_domain_observes_all_three_values_only_with_branch(self):
        with_branch = f2.analyze(f2.CASES["branch_one_move_no_use"])["states_observed"]
        straight = f2.analyze(f2.CASES["straight_move_then_use"])["states_observed"]
        self.assertIn(("M", "O"), with_branch)
        self.assertNotIn(("M", "O"), straight)


class F3Tests(unittest.TestCase):
    def test_no_accept_unsafe_anywhere(self):
        for s in f3.scenarios():
            self.assertNotEqual(s.fn()["outcome"], "ACCEPT_UNSAFE", s.id)

    def test_sequential_accepted_overlap_rejected(self):
        self.assertEqual(f3.check(f3.CASES["sequential_mutable"][0])[0], "ACCEPTED")
        self.assertEqual(f3.check(f3.CASES["overlapping_mutable"][0]),
                         ("REJECTED", "ALIASING_MUTABLE_OVERLAP"))

    def test_disjoint_depends_on_field_sensitivity(self):
        prog = f3.CASES["disjoint_fields_sensitive"][0]
        self.assertEqual(f3.check(prog, True)[0], "ACCEPTED")
        self.assertEqual(f3.check(prog, False)[0], "REJECTED")

    def test_stored_and_returned_references_rejected_even_when_safe(self):
        for sid in ("stored_view_outlives_nothing", "return_param_projection"):
            sc = next(s for s in f3.scenarios() if s.id == "F3." + sid)
            self.assertEqual(sc.fn()["outcome"], "REJECT_SAFE_FALSE_POSITIVE")

    def test_shared_shared_overlap_accepted(self):
        self.assertEqual(f3.check(f3.CASES["overlapping_shared_shared"][0])[0], "ACCEPTED")


class F5Tests(unittest.TestCase):
    def test_wrap_admits_stale_handle(self):
        n, v = f5.explore(1, 1, "wrap", 6)
        self.assertIsNotNone(v)
        self.assertEqual(v["stale_handle"], [0, 0])

    def test_retire_never_admits_stale_within_bounds(self):
        for slots, width, depth in ((1, 1, 7), (1, 2, 8), (2, 1, 6)):
            self.assertIsNone(f5.explore(slots, width, "retire", depth)[1])

    def test_exhaustion_is_deterministic_and_exact(self):
        for w in (1, 2, 3):
            r = f5.sequential_exhaustion(w, "retire")
            self.assertEqual((r["allocations_before_exhaustion"], r["final"]), (1 << w, "EXHAUSTED"))
            self.assertEqual(r, f5.sequential_exhaustion(w, "retire"))

    def test_stale_free_does_not_advance_generation(self):
        self.assertEqual(f5._stale_free()["generation_after"], 1)

    def test_retirement_loses_capacity(self):
        self.assertEqual(f5._capacity_cost()["alloc_after_retirement"], "EXHAUSTED")


class F6Tests(unittest.TestCase):
    def test_balanced_counts_scale_with_n(self):
        for n in (0, 1, 8):
            ops = f6.balanced(n)["ops"]
            self.assertEqual((ops["retains"], ops["releases"], ops["frees"]), (n, n + 1, 1))

    def test_reject_policies_are_safe(self):
        for r in (f6.overflow("reject"), f6.underflow("reject")):
            self.assertEqual(r["use_after_free"], [])
            self.assertEqual(r["ops"]["rejected"], 1)

    def test_wrapping_overflow_is_a_safety_violation(self):
        self.assertEqual(f6.overflow("wrap")["use_after_free"], ["a"])

    def test_cycle_leaks_without_safety_violation(self):
        for kind in ("two_cell", "self"):
            r = f6.cycle(kind)
            self.assertEqual(r["use_after_free"], [])
            self.assertTrue(r["leaked"])
            self.assertEqual(r["freed"], [])

    def test_missing_retain_is_unsafe_and_undetected(self):
        r = f6.missing_retain()
        self.assertEqual(r["use_after_free"], ["a"])
        self.assertEqual(r["ops"]["rejected"], 0)


class F8Tests(unittest.TestCase):
    def test_copy_versus_move_by_type(self):
        self.assertEqual(f8.stack_to_region("copy", 64)["transfer"], "COPY")
        self.assertEqual(f8.stack_to_region("affine", 64)["transfer"], "MOVE")
        self.assertEqual(f8.stack_to_region("affine", 64)["bytes_copied"], 0)

    def test_profile_changes_outcome(self):
        self.assertEqual(f8.promote_shared(False, f8.HOSTED)["failure"], None)
        self.assertEqual(f8.promote_shared(False, f8.FREESTANDING)["failure"], "PROFILE_NO_ALLOCATOR")

    def test_every_record_has_required_fields(self):
        for s in f8.scenarios():
            r = s.fn()
            if "transition" in r:
                for k in ("ownership", "transfer", "failure", "profile_dependency", "bytes_copied"):
                    self.assertIn(k, r, s.id)

    def test_region_escape_and_reset_fail(self):
        self.assertEqual(f8.region_to_value("region_ref", False)["failure"], "REGION_ESCAPE")
        self.assertEqual(f8.region_to_value("copy", True)["failure"], "REGION_RESET_STALE")

    def test_round_trip_blocked_by_second_holder(self):
        self.assertEqual(f8.affine_round_trip_with_alias()["failure"], "NOT_UNIQUE")


class RunnerTests(unittest.TestCase):
    def test_exit_zero_and_matches(self):
        rc, out, _ = run_main()
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(out)["summary"]["mismatched"], [])

    def test_output_is_sorted_and_repeatable(self):
        a, b = runner.dumps(runner.run_all()), runner.dumps(runner.run_all())
        self.assertEqual(a, b)
        data = json.loads(a)
        ids = [r["scenario"] for r in data["results"]]
        self.assertEqual(ids, sorted(ids))
        self.assertEqual(a, json.dumps(data, indent=2, sort_keys=True) + "\n")

    def test_required_report_fields(self):
        d = json.loads(runner.dumps(runner.run_all()))
        self.assertEqual(d["evidence_classes"],
                         ["HOST_REFERENCE_EXPERIMENT", "NOT_NATIVE_LOGICODEX_EXECUTION"])
        for k in ("not_claimed", "not_tested", "scenario_counts", "outcome_classifications",
                  "falsification_status"):
            self.assertIn(k, d)
        self.assertEqual(set(d["scenario_counts"]["by_experiment"]), set(runner.EXPERIMENTS))
        self.assertTrue(all(v > 0 for v in d["scenario_counts"]["by_experiment"].values()))
        self.assertEqual(d["scenario_counts"]["total"], len(d["results"]))

    def test_not_claimed_names_forbidden_claims(self):
        text = " ".join(runner.NOT_CLAIMED)
        for word in ("benchmark", "native Logicodex", "LLVM", "selection", "compiler integration"):
            self.assertIn(word, text)

    def test_unexpected_result_exits_nonzero(self):
        bad = Scenario("X.bad", "F1", (), lambda: {"outcome": "A"}, {"outcome": "B"})
        rc, _, err = run_main(runner.all_scenarios() + [bad])
        self.assertEqual(rc, 1)
        self.assertIn("UNEXPECTED", err)

    def test_nondeterminism_exits_nonzero(self):
        calls = [0]

        def flaky():
            calls[0] += 1
            return {"outcome": "X%d" % calls[0]}
        sc = Scenario("X.flaky", "F1", (), flaky, {"outcome": "X1"})
        rc, _, err = run_main(runner.all_scenarios() + [sc])
        self.assertEqual(rc, 1)
        self.assertIn("NONDETERMINISM", err)

    def test_duplicate_ids_exit_nonzero(self):
        s = runner.all_scenarios()
        rc, _, err = run_main(s + [s[0]])
        self.assertEqual(rc, 1)
        self.assertIn("DUPLICATE", err)

    def test_scenario_ids_unique_and_at_least_one_per_experiment(self):
        ids = [s.id for s in runner.all_scenarios()]
        self.assertEqual(len(ids), len(set(ids)))
        self.assertGreaterEqual(len(ids), 100)


class ScopeGuardTests(unittest.TestCase):
    def _modules(self):
        return [f for f in sorted(os.listdir(HERE)) if f.endswith(".py")]

    def test_imports_are_stdlib_or_local(self):
        local = {f[:-3] for f in self._modules()}
        for f in self._modules():
            tree = ast.parse(read(f))
            for node in ast.walk(tree):
                names = []
                if isinstance(node, ast.Import):
                    names = [a.name.split(".")[0] for a in node.names]
                elif isinstance(node, ast.ImportFrom):
                    names = [node.module.split(".")[0]]
                for n in names:
                    self.assertTrue(n in local or n in sys.stdlib_module_names, (f, n))

    def test_no_production_path_or_clock_references(self):
        for f in self._modules():
            src = read(f)
            for bad in ("memory_models", "common_controls", "import time", "perf_counter"):
                self.assertNotIn(bad, src, f)


if __name__ == "__main__":
    unittest.main()
