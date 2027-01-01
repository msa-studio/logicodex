#!/usr/bin/env python3
"""Self-test for mod_bc_successor.py: invented records, temporary git repo, no compiler."""
import contextlib, hashlib, io, json, os, shutil, subprocess, sys, tempfile, unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import mod_bc_successor as ms  # noqa: E402

REAL = HERE.parents[1]
STDIN = hashlib.sha256(b"").hexdigest()


def rec(lane, path, out="a", variant="default"):
    return json.dumps({"schema": "mod-bc-record-v1", "lane": lane, "path": path, "command_variant": variant,
                       "language": "-", "target": "-", "grants": [], "stdin_sha256": STDIN,
                       "stdout": {"sha256": hashlib.sha256(out.encode()).hexdigest()}}, sort_keys=True)


BASE = [rec("hir", "x.ldx"), rec("hir", "y.ldx"), rec("run", "z.ldx")]
REASONS = [{"lane": "hir", "path": "x.ldx", "reason": "r1"}, {"lane": "run", "reason": "r2"}]
NEXT = [rec("hir", "x.ldx", "b"), rec("hir", "y.ldx"), rec("run", "z.ldx", "b")]


class Fake(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.root = self.tmp / "repo"
        b = self.root / "research/mod_bc/baseline"
        (self.root / "research/mod_bc/baseline-history").mkdir(parents=True)
        (self.root / "research/mod_bc/baseline-history/.keep").write_text("")
        (self.root / "scripts/dev").mkdir(parents=True)
        (self.root / "scripts/dev/mod_bc_baseline.sh").write_text('SOURCE_REVISION="' + "a" * 40 + '"\n')
        b.mkdir(parents=True)
        for n, t in {"corpus.json": "{}\n", "env.json": '{"harness_revision": "%s"}\n' % ("b" * 40),
                     "records.jsonl": "\n".join(BASE) + "\n", "perf.json": '{"p": 1}\n', "README.md": "r\n"}.items():
            (b / n).write_text(t)
        (b / "digest.json").write_text(ms.digest(b))
        self.git("init", "-q"); self.git("add", "-A")
        self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base")
        self.records, self.env, self.calls = NEXT, None, 0
        self.patch(ms, "capture", self.fake_capture)
        self.reasons = self.tmp / "reasons.json"
        self.reasons.write_text(json.dumps(REASONS))

    def patch(self, obj, name, val):
        old = getattr(obj, name); setattr(obj, name, val); self.addCleanup(setattr, obj, name, old)

    def fake_capture(self, root, out):
        self.calls += 1
        recs = self.records[self.calls % 2] if isinstance(self.records, tuple) else self.records
        (out / "records.jsonl").write_text("\n".join(recs) + "\n")
        for n in ("corpus.json", "env.json"):
            shutil.copy(root / "research/mod_bc/baseline" / n, out / n)
        if self.env:
            (out / "env.json").write_text(self.env)

    def git(self, *a):
        return subprocess.run(["git", *a], cwd=self.root, check=True, capture_output=True, text=True).stdout

    def run_cli(self, *a):
        buf, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(err):
            rc = ms.main(["--root", str(self.root), *a])
        return rc, buf.getvalue() + err.getvalue()

    def write(self, *extra, id="T-1"):
        return self.run_cli("write", id, "--decision", "OD-T", "--reasons", str(self.reasons), *extra)

    def clean(self):
        return self.git("status", "--porcelain", "--untracked-files=all") == ""

    def test_compare_lists_changes_and_writes_nothing(self):
        self.records = NEXT[:1] + [rec("hir", "n.ldx")]
        rc, out = self.run_cli("compare")
        self.assertEqual(rc, 0)
        for s in ("changed", "hir", "x.ldx", "default", "stdout", "added", "n.ldx", "removed", "z.ldx"):
            self.assertIn(s, out)
        self.assertTrue(self.clean())

    def test_differing_captures_refused(self):
        self.records = (NEXT, BASE)
        self.assertEqual(self.run_cli("compare")[0], 1)
        self.assertEqual(self.write()[0], 1)
        self.assertTrue(self.clean())

    def test_write_then_check(self):
        rc, out = self.write()
        self.assertEqual(rc, 0, out)
        h = self.root / "research/mod_bc/baseline-history/T-1"
        self.assertEqual(sorted(p.name for p in h.iterdir()), sorted(
            ["corpus.json", "env.json", "records.jsonl", "perf.json", "digest.json", "successor.json", "SHA256SUMS"]))
        self.assertEqual((h / "records.jsonl").read_text(), "\n".join(BASE) + "\n")
        b = self.root / "research/mod_bc/baseline"
        self.assertEqual((b / "records.jsonl").read_text(), "\n".join(NEXT) + "\n")
        self.assertEqual((b / "perf.json").read_text(), '{"p": 1}\n')
        self.assertEqual(ms.digest(b), (b / "digest.json").read_text())
        self.assertEqual(json.loads((h / "successor.json").read_text())["schema"], "mod-bc-successor-v1")
        self.git("add", "-A")
        before = self.git("status", "--porcelain")
        self.assertEqual(self.run_cli("check", "T-1")[0], 0)
        self.assertEqual(self.git("status", "--porcelain"), before)

    def test_write_refusals_leave_repo_unchanged(self):
        bad = {"uncovered": REASONS[:1], "unmatched": REASONS + [{"lane": "nope", "reason": "q"}],
               "duplicate": REASONS + [{"lane": "run", "path": "z.ldx", "reason": "dup"}]}
        for name, rs in bad.items():
            self.reasons.write_text(json.dumps(rs))
            rc, out = self.write()
            self.assertEqual(rc, 1, name); self.assertTrue(self.clean(), name)
        self.reasons.write_text(json.dumps(REASONS))
        self.env = '{"harness_revision": "%s", "x": 1}\n' % ("b" * 40)
        self.assertEqual(self.write()[0], 1)  # undeclared env drift
        self.assertEqual(self.write("--allow-env-drift")[0], 1)  # declared without reason
        self.assertTrue(self.clean())
        (self.root / "dirty").write_text("x")
        self.assertEqual(self.write()[0], 1)  # dirty tree
        (self.root / "dirty").unlink()
        self.env = None
        self.assertEqual(self.write()[0], 0)
        self.git("add", "-A"); self.git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "w")
        self.assertEqual(self.write()[0], 1)  # existing ID
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_write_refuses_bad_id_and_empty_change(self):
        for bad in ("../T-1", "a/b", ".", "..", "T 1"):
            self.assertEqual(self.write(id=bad)[0], 1, bad); self.assertTrue(self.clean(), bad)
            self.assertEqual(self.run_cli("check", bad)[0], 1, bad)
        self.reasons.write_text("[]")
        self.records = BASE
        rc, out = self.write()
        self.assertEqual(rc, 1); self.assertIn("nothing changed", out)
        self.records = [BASE[1], BASE[0], BASE[2]]  # same records, other order
        for args in (["compare"], ["write", "T-1", "--decision", "OD-T", "--reasons", str(self.reasons)]):
            rc, out = self.run_cli(*args)
            self.assertEqual(rc, 1); self.assertIn("order", out)
        self.assertTrue(self.clean())

    def test_compare_reports_member_drift(self):
        self.env = '{"harness_revision": "%s", "x": 1}\n' % ("b" * 40)
        self.assertIn("env.json: differs", self.run_cli("compare")[1])

    def test_check_detects_undeclared_member_change(self):
        self.assertEqual(self.write()[0], 0)
        b = self.root / "research/mod_bc/baseline"
        for name in ("env.json", "corpus.json", "perf.json"):
            old = (b / name).read_text()
            (b / name).write_text('{"other": 1}\n'); (b / "digest.json").write_text(ms.digest(b))
            rc, out = self.run_cli("check", "T-1")
            self.assertEqual(rc, 1, name); self.assertIn(name, out)
            (b / name).write_text(old); (b / "digest.json").write_text(ms.digest(b))
        self.assertEqual(self.run_cli("check", "T-1")[0], 0)

    def test_check_detects_changed_content_of_added_record(self):
        self.records = BASE + [rec("hir", "n.ldx")]
        self.reasons.write_text(json.dumps([{"lane": "hir", "path": "n.ldx", "reason": "new"}]))
        self.assertEqual(self.write()[0], 0)
        self.assertEqual(self.run_cli("check", "T-1")[0], 0)
        b = self.root / "research/mod_bc/baseline"
        (b / "records.jsonl").write_text("\n".join(BASE + [rec("hir", "n.ldx", "other")]) + "\n")
        (b / "digest.json").write_text(ms.digest(b))
        rc, out = self.run_cli("check", "T-1")
        self.assertEqual(rc, 1); self.assertIn("added", out)

    def test_declared_drift_recorded(self):
        self.env = '{"harness_revision": "%s", "x": 1}\n' % ("b" * 40)
        rc, out = self.write("--allow-env-drift", "--drift-reason", "llvm move")
        self.assertEqual(rc, 0, out)
        s = json.loads((self.root / "research/mod_bc/baseline-history/T-1/successor.json").read_text())
        self.assertEqual(s["drift"], {"env": "llvm move"})
        self.assertEqual(self.run_cli("check", "T-1")[0], 0)

    def test_interrupted_write_rolls_back(self):
        for stage in ("staged", "history", "baseline-1", "baseline-2"):
            def boom(s, stage=stage):
                if s == stage:
                    raise KeyboardInterrupt
            self.patch(ms, "FAULT", boom)
            rc, _ = self.write()
            self.assertNotEqual(rc, 0, stage)
            self.assertTrue(self.clean(), stage)
            self.assertEqual([p.name for p in (self.root / "research/mod_bc/baseline-history").iterdir()], [".keep"])

    def test_check_detects_tamper_and_undeclared_diff(self):
        self.assertEqual(self.write()[0], 0)
        h = self.root / "research/mod_bc/baseline-history/T-1"
        b = self.root / "research/mod_bc/baseline"
        (b / "records.jsonl").write_text("\n".join(NEXT[:2]) + "\n")  # successor differs from declaration
        rc, out = self.run_cli("check", "T-1")
        self.assertEqual(rc, 1); self.assertIn("declar", out)
        self.assertEqual(self.run_cli("check", "T-1", "--successor", str(b))[0], 1)
        (b / "records.jsonl").write_text("\n".join(NEXT) + "\n")
        self.assertEqual(self.run_cli("check", "T-1")[0], 0)
        (h / "perf.json").write_text("tampered\n")
        rc, out = self.run_cli("check", "T-1")
        self.assertEqual(rc, 1); self.assertIn("SHA256SUMS", out)

    def test_old_layout_unsupported(self):
        old = self.root / "research/mod_bc/baseline-history/OLD"
        old.mkdir(); (old / "perf.json").write_text("{}\n")
        rc, out = self.run_cli("check", "OLD")
        self.assertEqual(rc, 2); self.assertIn("not supported", out)

    def test_real_digest_reproduction(self):
        b = REAL / "research/mod_bc/baseline"
        self.assertEqual(ms.digest(b), (b / "digest.json").read_text())
        h = REAL / "research/mod_bc/baseline-history/AUD-ACTOR-1"
        self.assertEqual(ms.digest(h), (h / "digest.json").read_text())


if __name__ == "__main__":
    unittest.main()
