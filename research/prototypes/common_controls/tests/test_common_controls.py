import inspect
import io
import json
import unittest
from contextlib import redirect_stderr, redirect_stdout

import bounds as bd
import common_corpus as cc
import failure as fl
import initialization as ini
import runner
import target_layout as tl

ILP32, LP64, WASM32 = tl.TARGETS


class TargetLayoutTests(unittest.TestCase):
    def test_pointer_size_follows_supplied_target(self):
        self.assertEqual([t.scalar("ptr").size for t in tl.TARGETS], [4, 8, 4])

    def test_i64_alignment_differs_between_32bit_descriptors(self):
        self.assertEqual(ILP32.scalar("i64").align, 4)
        self.assertEqual(WASM32.scalar("i64").align, 8)

    def test_struct_padding_and_tail(self):
        f = [("a", LP64.scalar("u8")), ("b", LP64.scalar("i64")), ("c", LP64.scalar("u8"))]
        lay, offs = tl.struct_layout(f, LP64)
        self.assertEqual((lay.size, lay.align, offs["b"], offs["c"]), (24, 8, 8, 16))

    def test_array_overflow_not_saturated(self):
        with self.assertRaises(tl.LayoutError) as c:
            tl.array_layout(ILP32.scalar("i32"), 1 << 32, ILP32)
        self.assertEqual(c.exception.category, tl.LAYOUT_USIZE_OVERFLOW)

    def test_object_too_large_distinct_from_usize_overflow(self):
        with self.assertRaises(tl.LayoutError) as c:
            tl.array_layout(ILP32.scalar("u8"), 1 << 31, ILP32)
        self.assertEqual(c.exception.category, tl.LAYOUT_OBJECT_TOO_LARGE)

    def test_align_to_checks_padding_overflow(self):
        with self.assertRaises(tl.LayoutError) as c:
            tl.align_to(LP64.usize_max, 8, LP64)
        self.assertEqual(c.exception.category, tl.LAYOUT_USIZE_OVERFLOW)

    def test_align_rejects_non_power_of_two_and_zero(self):
        for a in (0, 3, 6):
            with self.assertRaises(tl.LayoutError) as c:
                tl.align_to(1, a, LP64)
            self.assertEqual(c.exception.category, tl.LAYOUT_BAD_ALIGNMENT)

    def test_evidence_label(self):
        self.assertEqual(tl.EVIDENCE_CLASS, "TARGET_LAYOUT_TEST")
        self.assertIn("NOT actual compiler/target qualification", tl.__doc__)


class BoundsTests(unittest.TestCase):
    def cat(self, *a):
        return bd.check_index(*a)["category"]

    def test_zero_length(self):
        self.assertEqual(self.cat(0, 0, "u32", LP64), bd.BOUNDS_EMPTY_ARRAY)

    def test_first_and_last_valid(self):
        self.assertTrue(bd.check_index(4, 0, "u32", LP64)["ok"])
        self.assertTrue(bd.check_index(4, 3, "i32", LP64)["ok"])

    def test_first_invalid(self):
        self.assertEqual(self.cat(4, 4, "u32", LP64), bd.BOUNDS_INDEX_OUT_OF_RANGE)

    def test_negative_signed(self):
        self.assertEqual(self.cat(4, -1, "i32", LP64), bd.BOUNDS_INDEX_NEGATIVE)

    def test_u64_max_depends_on_usize(self):
        self.assertEqual(self.cat(4, (1 << 64) - 1, "u64", ILP32), bd.BOUNDS_INDEX_EXCEEDS_USIZE)
        self.assertEqual(self.cat(4, (1 << 64) - 1, "u64", LP64), bd.BOUNDS_INDEX_OUT_OF_RANGE)

    def test_unrepresentable_index_value(self):
        self.assertEqual(self.cat(4, 1 << 31, "i32", LP64), bd.BOUNDS_INDEX_NOT_REPRESENTABLE)

    def test_index_arithmetic_overflow_and_underflow(self):
        self.assertEqual(bd.checked_index_add((1 << 31) - 1, 1, "i32")["category"],
                         bd.BOUNDS_INDEX_ARITH_OVERFLOW)
        self.assertEqual(bd.checked_index_add(0, -1, "u32")["category"],
                         bd.BOUNDS_INDEX_ARITH_OVERFLOW)

    def test_byte_offset_overflow_uses_layout_category(self):
        r = bd.check_index(1 << 31, 1 << 30, "u32", ILP32, ILP32.scalar("u32"))
        self.assertEqual(r["category"], tl.LAYOUT_USIZE_OVERFLOW)

    def test_no_inbounds_or_assume_parameter(self):
        params = inspect.signature(bd.check_index).parameters
        self.assertFalse([p for p in params if "assume" in p or "inbounds" in p])


class InitializationTests(unittest.TestCase):
    D, A, R, M = map(staticmethod, (ini.decl, ini.assign, ini.read, ini.move))

    def test_uninitialized_read(self):
        self.assertEqual(ini.analyze([self.D("x"), self.R("x")]), ["1 INIT_USE_UNINITIALIZED x"])

    def test_branch_join_both_and_one(self):
        both = [self.D("x"), ini.if_([self.A("x")], [self.A("x")]), self.R("x")]
        one = [self.D("x"), ini.if_([self.A("x")]), self.R("x")]
        self.assertEqual(ini.analyze(both), [])
        self.assertEqual(ini.analyze(one), ["2 INIT_USE_MAYBE_UNINITIALIZED x"])

    def test_partial_aggregate(self):
        p = [self.D("p", "x", "y"), self.A("p", "x"), self.R("p")]
        self.assertEqual(ini.analyze(p), ["2 INIT_USE_PARTIAL_INITIALIZED p"])

    def test_move_invalidates(self):
        p = [self.D("x"), self.A("x"), self.M("x"), self.R("x")]
        self.assertEqual(ini.analyze(p), ["3 INIT_USE_AFTER_MOVE x"])

    def test_loop_join_zero_iterations(self):
        p = [self.D("x"), ini.loop([self.A("x")]), self.R("x")]
        self.assertEqual(ini.analyze(p), ["2 INIT_USE_MAYBE_UNINITIALIZED x"])

    def test_loop_carried_move(self):
        p = [self.D("x"), self.A("x"), ini.loop([self.R("x"), self.M("x")])]
        self.assertEqual(len(ini.analyze(p)), 2)
        self.assertTrue(all("INIT_USE_MAYBE_MOVED" in d for d in ini.analyze(p)))

    def test_analysis_is_pure_and_repeatable(self):
        p = [self.D("x"), ini.if_([self.A("x")]), ini.loop([self.R("x")])]
        self.assertEqual(ini.analyze(p), ini.analyze(p))


class FailureTests(unittest.TestCase):
    def test_identity_ignores_profile_and_reporter(self):
        det = fl.detect("BOUNDS_INDEX_NEGATIVE")
        ids = {fl.deliver(det, p, r)["identity"]
               for p in fl.PROFILES for r in (None, lambda i, c: "x")}
        self.assertEqual(len(ids), 1)

    def test_actions_differ_by_profile(self):
        det = fl.detect("BOUNDS_INDEX_NEGATIVE")
        self.assertEqual(len({fl.deliver(det, p)["action"] for p in fl.PROFILES}), 3)

    def test_reporter_failure_does_not_change_action(self):
        det = fl.detect("BOUNDS_INDEX_NEGATIVE")

        def boom(i, c):
            raise RuntimeError

        r = fl.deliver(det, fl.HOSTED, boom)
        self.assertEqual((r["action"], r["report_status"]), ("ABORT", "REPORTER_FAILED"))

    def test_freestanding_never_requires_reporter(self):
        det = fl.detect("BOUNDS_INDEX_NEGATIVE")
        r = fl.deliver(det, fl.FREESTANDING, lambda i, c: "x")
        self.assertFalse(r["reported"])

    def test_unregistered_fails_closed(self):
        with self.assertRaises(fl.UnregisteredCategory):
            fl.detect("NOPE")

    def test_registry_unique_and_complete(self):
        cats = set(tl.CATEGORIES) | set(bd.CATEGORIES) | set(ini.CATEGORIES)
        self.assertEqual(cats, set(fl.IDENTITIES))
        self.assertEqual(len(set(fl.IDENTITIES.values())), len(cats))

    def test_od_rfp_1_marked_unresolved(self):
        self.assertIn("UNRESOLVED", fl.STATUS)


class CorpusRunnerTests(unittest.TestCase):
    def test_all_scenarios_match(self):
        rep = runner.run_all()
        self.assertEqual(rep["summary"]["mismatched"], [])
        self.assertGreaterEqual(rep["summary"]["total"], 100)

    def test_every_layout_and_bounds_scenario_runs_on_all_targets(self):
        for sc in cc.LAYOUT + cc.BOUNDS:
            self.assertEqual(sorted(sc.expected), sorted(t.name for t in tl.TARGETS), sc.id)

    def test_output_deterministic_and_sorted(self):
        a, b = runner.dumps(runner.run_all()), runner.dumps(runner.run_all())
        self.assertEqual(a, b)
        keys = [(r["scenario"], r["target"]) for r in json.loads(a)["results"]]
        self.assertEqual(keys, sorted(keys))

    def test_report_labels(self):
        rep = runner.run_all()
        self.assertEqual(rep["execution"], "NOT_NATIVE_LOGICODEX_EXECUTION")
        self.assertEqual(rep["open_decisions"], {"OD-RFP-1": "UNRESOLVED"})
        self.assertIn("TARGET_LAYOUT_TEST", rep["evidence_classes"])

    def test_scenario_ids_unique(self):
        ids = [s.id for s in cc.SCENARIOS]
        self.assertEqual(len(ids), len(set(ids)))

    def test_runner_exits_nonzero_on_unexpected_result(self):
        bad = cc.Scenario("x.bad", "bounds", [], lambda t: {"v": 1}, {"v": 2})
        with redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
            self.assertEqual(runner.main([], scenarios=[bad]), 1)

    def test_runner_exits_nonzero_on_nondeterminism(self):
        calls = []

        def flaky(t):
            calls.append(1)
            return {"v": len(calls) % 2}

        sc = cc.Scenario("x.flaky", "bounds", [], flaky, {"v": 1})
        with redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()) as err:
            rc = runner.main([], scenarios=[sc])
        self.assertEqual(rc, 1)
        self.assertIn("NONDETERMINISM", err.getvalue())

    def test_runner_exits_zero_on_clean_corpus(self):
        with redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
            self.assertEqual(runner.main([]), 0)


if __name__ == "__main__":
    unittest.main()
