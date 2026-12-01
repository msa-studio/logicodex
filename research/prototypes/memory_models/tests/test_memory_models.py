import json
import os
import subprocess
import sys
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)

from mmproto.contract import Category as K, MemoryFailure, Phase  # noqa: E402
from mmproto.corpus import CORPUS, Scenario  # noqa: E402
from mmproto.policies import make_policy  # noqa: E402
from mmproto.runner import dumps, run_all, run_scenario  # noqa: E402


def fails(test, category, fn, *a):
    with test.assertRaises(MemoryFailure) as cm:
        fn(*a)
    test.assertEqual(cm.exception.category, category)
    return cm.exception


class Mechanics(unittest.TestCase):
    def test_copy_independence(self):
        for m in ("M13", "M14", "M15"):
            p = make_policy(m)
            p.alloc("a", [1, 2]); p.copy("a", "b"); p.poke("b", 0, 9)
            self.assertEqual(p.read("a"), [1, 2])

    def test_use_after_move(self):
        p = make_policy("M13")
        p.alloc("a", 1); p.move("a", "b")
        fails(self, K.USE_AFTER_MOVE, p.read, "a")
        self.assertEqual(p.read("b"), 1)

    def test_access_escape_static_vs_dynamic(self):
        p = make_policy("M13")
        p.alloc("a", 1); p.access_begin("t", "a")
        self.assertEqual(fails(self, K.ACCESS_ESCAPE, p.access_escape, "t", "d").phase, Phase.STATIC_ANALOG)
        q = make_policy("M14")
        q.alloc("a", 1); q.access_begin("t", "a"); q.access_escape("t", "d"); q.access_end("t")
        self.assertEqual(fails(self, K.ACCESS_EXPIRED, q.access_write, "d", 2).phase, Phase.DYNAMIC_CHECK)

    def test_region_escape_rejected(self):
        p = make_policy("M13")
        p.region_open("r"); p.region_alloc("r", "x", 1)
        fails(self, K.REGION_ESCAPE, p.region_escape, "x", "d")

    def test_stale_handle_after_slot_reuse(self):
        p = make_policy("M14")
        p.handle_new("h1", 1); p.handle_free("h1"); p.handle_new("h2", 2)
        self.assertEqual(p.handles["h2"][0], p.handles["h1"][0])  # same slot reused
        self.assertNotEqual(p.handles["h2"][1], p.handles["h1"][1])  # new generation
        fails(self, K.STALE_HANDLE, p.handle_get, "h1")
        self.assertEqual(p.handle_get("h2"), 2)

    def test_shared_immutable_and_balance(self):
        p = make_policy("M15")
        p.shared_new("s", [1]); p.shared_retain("s", "t")
        fails(self, K.SHARED_MUTATION, p.shared_write, "t", 2)
        fails(self, K.RC_IMBALANCE, p.assert_balanced)
        p.shared_release("s"); p.shared_release("t"); p.assert_balanced()
        fails(self, K.RC_IMBALANCE, p.shared_release, "t")

    def test_rc_overflow_guard_leaves_count_unchanged(self):
        p = make_policy("M15")
        p.shared_new("s", 1)
        for i in range(3):
            p.shared_retain("s", f"a{i}")
        fails(self, K.RC_OVERFLOW, p.shared_retain, "s", "x")
        self.assertEqual(p.rc["s"][0].count, 4)

    def test_unsupported_mechanisms(self):
        fails(self, K.UNSUPPORTED_MECHANISM, make_policy("M13").handle_new, "h", 1)
        fails(self, K.UNSUPPORTED_MECHANISM, make_policy("M13").shared_new, "s", 1)
        fails(self, K.UNSUPPORTED_MECHANISM, make_policy("M14").shared_new, "s", 1)
        fails(self, K.UNSUPPORTED_MECHANISM, make_policy("M15").handle_new, "h", 1)


class Runner(unittest.TestCase):
    def test_corpus_matches_expectations(self):
        self.assertEqual(run_all()["unexpected"], [])

    def test_ids_unique_and_expectations_cover_models(self):
        ids = [s.id for s in CORPUS]
        self.assertEqual(len(ids), len(set(ids)))
        for s in CORPUS:
            self.assertEqual(set(s.expect), {"M13", "M14", "M15"})

    def test_deterministic(self):
        self.assertEqual(dumps(run_all()), dumps(run_all()))

    def test_labels_and_no_selection_claims(self):
        r = run_all()
        self.assertEqual(r["evidence_classes"],
                         ["HOST_REFERENCE_EXPERIMENT", "NOT_NATIVE_LOGICODEX_EXECUTION"])
        self.assertTrue(any("no model is selected" in c for c in r["non_claims"]))
        keys = set()
        def walk(o):
            if isinstance(o, dict):
                keys.update(o)
                for v in o.values():
                    walk(v)
            elif isinstance(o, list):
                for v in o:
                    walk(v)
        walk(r)
        self.assertFalse(keys & {"score", "rank", "winner", "selected_model", "passes"})

    def test_expected_differences_exist(self):
        d = set(run_all()["summary"]["differing_scenarios"])
        self.assertTrue({"access_escape", "stale_handle_after_reuse", "rc_overflow"} <= d)

    def test_wrong_expectation_is_flagged(self):
        bad = Scenario("bad", "t", (), (("alloc", "a", 1), ("read", "a")),
                       {m: (1, K.USE_AFTER_MOVE) for m in ("M13", "M14", "M15")})
        self.assertEqual(run_all((bad,))["summary"]["unexpected_count"], 3)

    def test_failed_assertion_is_unexpected(self):
        sc = Scenario("a", "t", (), (("alloc", "a", 1), ("expect", "read", "a", 2)),
                      {m: None for m in ("M13", "M14", "M15")})
        self.assertEqual(run_scenario("M13", sc)["status"], "ASSERTION_FAILED")
        self.assertEqual(run_all((sc,))["summary"]["unexpected_count"], 3)

    def test_script_exit_codes(self):
        script = os.path.join(ROOT, "run_comparison.py")
        env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
        ok = subprocess.run([sys.executable, script], capture_output=True, text=True, env=env)
        self.assertEqual(ok.returncode, 0, ok.stderr)
        self.assertEqual(json.loads(ok.stdout)["summary"]["unexpected_count"], 0)

    def test_script_exits_nonzero_on_difference(self):
        code = (
            "import sys; sys.path.insert(0, %r); import run_comparison as rc, mmproto.runner as r;"
            "from mmproto.corpus import Scenario; from mmproto.contract import Category as K;"
            "bad=Scenario('b','t',(),(('read','z'),),{m:None for m in ('M13','M14','M15')});"
            "orig=r.run_all; rc.run_all=lambda: orig((bad,)); sys.exit(rc.main([]))" % ROOT)
        env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
        p = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, env=env)
        self.assertEqual(p.returncode, 1, p.stderr)


if __name__ == "__main__":
    unittest.main()
