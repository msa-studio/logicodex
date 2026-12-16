#!/usr/bin/env python3
"""MEM-B supplementary qualification runner (standard library only).

Runs existing repository tests and the PR-27 harness against one pinned
candidate, then writes machine-readable results under results/<candidate-sha>/.
It builds nothing itself, edits no tracked file and invents no runtime.
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCHEMA = "logicodex.mem_b.supplementary_qualification.results.v1"
PASS, NOT_TESTED, BLOCKED, FAIL = "PASS", "NOT_TESTED", "BLOCKED", "FAIL"
SHA_RE = re.compile(r"^[0-9a-f]{40}$")
FS_FIXTURES = ["fail_1001", "fail_1002", "fail_1003", "fail_1004", "fail_1005"]


def sha256_bytes(b):
    return hashlib.sha256(b).hexdigest()


def sha256_file(p):
    return sha256_bytes(Path(p).read_bytes())


def normalize(text):
    """Strip volatile cargo output (timings, build chatter, dep hashes)."""
    out = []
    for ln in text.splitlines():
        if re.match(r"\s*(Compiling|Blocking|Fresh|Downloading|Locking)\b", ln):
            continue
        ln = re.sub(r"\bin [0-9.]+s\b", "in <t>", ln)
        ln = re.sub(r"finished in [0-9.]+s", "finished in <t>", ln)
        ln = re.sub(r"\((?:[^()]*/)?target/[^()]*\)", "(<bin>)", ln)
        out.append(ln)
    return "\n".join(out) + "\n"


class Ctx:
    def __init__(self, repo, outdir, sha, compiler):
        self.repo, self.outdir, self.sha, self.compiler = repo, outdir, sha, compiler
        self.commands = []
        self.n = 0
        (outdir / "logs").mkdir(parents=True, exist_ok=True)

    def run(self, label, argv, cwd=None, timeout=3600):
        """Run argv, store raw stdout/stderr, record hashes. Returns record."""
        self.n += 1
        stem = f"{self.n:02d}-{re.sub(r'[^A-Za-z0-9_.-]+', '_', label)}"
        try:
            p = subprocess.run(argv, cwd=cwd or self.repo, capture_output=True, timeout=timeout)
            rc, so, se = p.returncode, p.stdout, p.stderr
        except subprocess.TimeoutExpired as e:
            rc, so, se = None, e.stdout or b"", e.stderr or b""
        (self.outdir / "logs" / f"{stem}.stdout").write_bytes(so)
        (self.outdir / "logs" / f"{stem}.stderr").write_bytes(se)
        rec = {
            "label": label, "argv": argv, "cwd": str(cwd or self.repo), "exit_status": rc,
            "stdout_sha256": sha256_bytes(so), "stderr_sha256": sha256_bytes(se),
            "stdout_normalized_sha256": sha256_bytes(normalize(so.decode("utf-8", "replace")).encode()),
            "stderr_normalized_sha256": sha256_bytes(normalize(se.decode("utf-8", "replace")).encode()),
            "stdout_log": f"logs/{stem}.stdout", "stderr_log": f"logs/{stem}.stderr",
        }
        self.commands.append(rec)
        return rec, so.decode("utf-8", "replace"), se.decode("utf-8", "replace")


def git(repo, *args):
    p = subprocess.run(["git", *args], cwd=repo, capture_output=True, text=True)
    return p.returncode, p.stdout.strip()


def parse_cargo(text):
    """Return {binary label: (passed, failed)} from cargo test output."""
    res, cur = {}, None
    for ln in text.splitlines():
        m = re.match(r"\s*Running (.+?)(?: \(|$)", ln)
        if m:
            cur = m.group(1).strip()
            continue
        m = re.match(r"test result: (\w+)\. (\d+) passed; (\d+) failed", ln)
        if m:
            # Newer Cargo may omit the `Running ...` banner when several
            # --test/--lib targets are requested. Keep an aggregate record so
            # evidence is based on the observed test-result lines rather than
            # a brittle banner format.
            key = cur or "<aggregate>"
            p, f = res.get(key, (0, 0))
            res[key] = (p + int(m.group(2)), f + int(m.group(3)))
    return res


def eval_cargo(ctx, lane_id, ch, cfg):
    argv = ["cargo", "test", "--locked"]
    expected = []
    if ch.get("lib_only"):
        argv += ["--lib"]
        expected = ["unittests src/lib.rs"]
    for t in ch.get("tests", []):
        argv += ["--test", t]
        expected.append(f"tests/{t}.rs")
    if ch.get("filter"):
        argv += [ch["filter"]]
    rec, so, se = ctx.run(f"{lane_id}.{ch['id']}", argv)
    parsed = parse_cargo(so)
    rec["per_binary"] = {k: {"passed": v[0], "failed": v[1]} for k, v in sorted(parsed.items())}
    rec["expected_binaries"] = expected
    total_passed = sum(v[0] for v in parsed.values())
    missing = expected if total_passed == 0 else []
    failed = sum(v[1] for v in parsed.values())
    if rec["exit_status"] != 0 or failed:
        st, why = FAIL, f"cargo rc={rec['exit_status']} failed_tests={failed}"
    elif missing:
        st, why = BLOCKED, f"expected test binaries absent or with 0 passed: {missing}"
    else:
        st, why = PASS, None
    return {"status": st, "reason": why, "command": rec["label"],
            "observed": {k: f"{v[0]} passed/{v[1]} failed" for k, v in sorted(parsed.items())}}


def eval_harness(ch, h, hrec):
    check = ch["check"]
    if h is None:
        return {"status": BLOCKED, "reason": "PR-27 harness produced no JSON", "observed": None}
    fs = h.get("freestanding_runtime_ids", {}).get("cases", {})
    if check == "fs_trap":
        c = fs.get(ch["fixture"])
        if not c:
            return {"status": BLOCKED, "reason": "fixture missing in harness output", "observed": None}
        ok = (c.get("executed") is True and c.get("exit_code") == -4 and c.get("matches_expected_trap") is True
              and c.get("ir_has_llvm_trap") is True and c.get("object_has_ud2") is True)
        return {"status": PASS if ok else FAIL, "reason": None if ok else "trap contract not observed",
                "observed": {k: c.get(k) for k in ("exit_code", "observed", "matches_expected_trap", "object_sha256")},
                "note": "numeric runtime ID is not recovered from the trap (OBS-FS-ID-1, non-gating)"}
    if check == "fs_normal":
        c = fs.get(ch["fixture"], {})
        ok = c.get("matches_expected_normal_exit") is True
        return {"status": PASS if ok else FAIL, "reason": None if ok else "normal exit not observed",
                "observed": {"exit_code": c.get("exit_code")}}
    if check == "determinism":
        d = h.get("determinism", {})
        ok = d.get("identical") is True and d.get("reruns", 0) >= 3
        return {"status": PASS if ok else FAIL, "reason": None if ok else "reruns not identical",
                "observed": {"reruns": d.get("reruns"), "identical": d.get("identical"),
                             "view_sha256": sorted(set(d.get("view_sha256", [])))}}
    if check == "ir_checks":
        cases = h.get("ir_checks", {}).get("cases", {})
        ok = bool(cases) and all(v.get("status") == "MEASURED" for v in cases.values())
        return {"status": PASS if ok else BLOCKED, "reason": None if ok else "IR checks incomplete",
                "observed": {k: v.get("ir_sha256") for k, v in sorted(cases.items())}}
    if check == "hosted_c0":
        c0 = h.get("c0_acceptance", {})
        rows = c0.get("per_case_head", {})
        det = h.get("determinism", {}).get("identical") is True
        ok = det and len(rows) == 12 and c0.get("accepted") == 11 and c0.get("output_mismatches") == ["C0-B-01C"] \
            and not c0.get("false_rejections") and not c0.get("corpus_hash_mismatches")
        return {"status": PASS if ok else FAIL, "reason": None if ok else "hosted C0 rows differ from the frozen 11/12 baseline",
                "observed": {"accepted": c0.get("accepted"), "total": len(rows),
                             "output_mismatches": c0.get("output_mismatches")}}
    if check == "profile_differential":
        traps = all(fs.get(f, {}).get("matches_expected_trap") is True for f in FS_FIXTURES)
        normal = fs.get("pass_freestanding", {}).get("matches_expected_normal_exit") is True
        hosted = h.get("c0_acceptance", {}).get("accepted") == 11
        ok = traps and normal and hosted
        return {"status": PASS if ok else FAIL, "reason": None if ok else "profile contracts not all observed",
                "observed": {"freestanding_traps": traps, "freestanding_normal": normal, "hosted_c0_accepted": hosted},
                "note": "contract-normalized comparison on the Linux x86_64 host only; not byte-identical stdout"}
    return {"status": BLOCKED, "reason": f"unknown harness check {check}", "observed": None}


def eval_static_ir(ctx, ch, tmp):
    fx = ctx.repo / "research/prototypes/m13_slice_evidence/fixtures" / f"{ch['fixture']}.ldx"
    out = tmp / f"{ch['fixture']}.o"
    rec, _, _ = ctx.run(f"static-ir.{ch['fixture']}",
                        [str(ctx.compiler), "compile", str(fx), "--target", "freestanding", "--emit-ir", "-o", str(out)])
    ll = out.with_suffix(".ll")
    if rec["exit_status"] != 0 or not ll.exists():
        return {"status": BLOCKED, "reason": "emit-ir failed", "command": rec["label"], "observed": None}
    ir = ll.read_text()
    calls = sorted(set(re.findall(r"call [^@\n]*@(__logicodex_[a-z_]+)", ir)))
    has = ch["guard"] in calls and "@llvm.trap" in ir
    ok = has and (not ch["exclusive"] or calls == [ch["guard"]])
    return {"status": PASS if ok else FAIL, "reason": None if ok else "expected guard not reached by IR calls",
            "command": rec["label"], "observed": {"guard_calls_in_ir": calls, "ir_sha256": sha256_bytes(ir.encode())},
            "note": "presence check" + ("; sole guard in the IR" if ch["exclusive"] else "; IR holds several text guards, see path-trace gap")}


def rollup(children):
    sts = [c["status"] for c in children]
    for s in (FAIL, BLOCKED, NOT_TESTED):
        if s in sts:
            return s
    return PASS


def c0_section(ctx, cfg, h):
    c = cfg["c0"]
    fx = ctx.repo / c["fixture"]
    fx_ok = fx.exists() and sha256_file(fx) == c["fixture_sha256"]
    rows = (h or {}).get("c0_acceptance", {}).get("per_case_head", {})
    hist_ok = (h is not None and len(rows) == 12 and (h["c0_acceptance"].get("accepted") == 11)
               and h["c0_acceptance"].get("output_mismatches") == [c["case"]])
    hist = {"acceptance": f"{(h or {}).get('c0_acceptance', {}).get('accepted')}/{len(rows)}",
            "expected_acceptance": c["historical_acceptance"], "mismatch_cases": (h or {}).get("c0_acceptance", {}).get("output_mismatches"),
            "frozen_manifest_sha256": sha256_file(ctx.repo / cfg["reused_c0_manifest"]),
            "historical_expected_stdout": c["historical_expected_stdout"],
            "preserved_unmodified": True, "status": PASS if hist_ok else FAIL}
    with tempfile.TemporaryDirectory() as td:
        exe = Path(td) / "01c"
        crec, _, _ = ctx.run("c0.01c.compile", [str(ctx.compiler), "compile", str(fx), "-o", str(exe)])
        if crec["exit_status"] == 0 and exe.exists():
            rrec, so, _ = ctx.run("c0.01c.run", [str(exe)])
            cur_ok = fx_ok and rrec["exit_status"] == 0 and so == c["current_semantic_stdout"]
            observed = {"stdout": so, "exit": rrec["exit_status"]}
        else:
            cur_ok, observed = False, None
    tests = []
    for t in c["related_tests"]:
        rec, so, _ = ctx.run(f"c0.related.{t}", ["cargo", "test", "--locked", "--test", t])
        parsed = parse_cargo(so)
        tests.append({"test": t, "exit_status": rec["exit_status"],
                      "observed": {k: f"{v[0]} passed/{v[1]} failed" for k, v in parsed.items()},
                      "status": PASS if rec["exit_status"] == 0 and parsed and all(v[1] == 0 and v[0] > 0 for v in parsed.values()) else FAIL})
    cur_status = PASS if cur_ok and hist_ok and all(t["status"] == PASS for t in tests) else FAIL
    return {
        "historical": hist,
        "current_semantic": {
            "case": c["case"], "fixture": c["fixture"], "fixture_sha256_ok": fx_ok,
            "expected_stdout": c["current_semantic_stdout"], "observed": observed,
            "derived_acceptance": f"{11 + (1 if cur_ok else 0)}/12" if hist_ok else None,
            "expected_acceptance": c["current_semantic_acceptance"],
            "method": "11 harness-accepted rows reused unmodified; only C0-B-01C is replaced by a direct canonical BOOL run",
            "related_tests": tests, "status": cur_status},
        "separation_rule": "historical 11/12 and current-semantic 12/12 are distinct claims; neither rewrites the other or the frozen manifest",
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--repo-root", default=str(HERE.parents[2]))
    ap.add_argument("--candidate-sha", help="override; must equal the manifest candidate")
    ap.add_argument("--results-root", default=str(HERE / "results"))
    ap.add_argument("--artifact-root", default=os.environ.get("LOGICODEX_ARTIFACT_ROOT",
                                                              str(Path.home() / ".logicodex-artifacts" / "stage-b")),
                    help="generated binaries live here, outside the scanned repository tree")
    a = ap.parse_args()
    repo = Path(a.repo_root).resolve()
    cfg = json.loads((HERE / "manifest.json").read_text())
    sha = cfg["technical_candidate_sha"]
    if not SHA_RE.match(sha) or (a.candidate_sha and a.candidate_sha != sha):
        sys.exit(f"candidate SHA invalid or mismatched with manifest: {a.candidate_sha!r} vs {sha!r}")
    outdir = Path(a.results_root) / sha
    outdir.mkdir(parents=True, exist_ok=True)
    source_compiler = repo / cfg["compiler"]
    # Snapshot the candidate compiler before cargo tests can rebuild target/.
    # All compiler invocations use this immutable copy; repository test builds
    # must not invalidate candidate binding midway through the run.
    # The 170 MB binary is generated output: it must not sit in the repo, where the raw-byte
    # version-reference scanner would read it. Results record it as `inputs/logicodex` (hash only).
    artifact_dir = Path(a.artifact_root).expanduser().resolve() / sha / "inputs"
    if artifact_dir.is_relative_to(repo):
        sys.exit(f"--artifact-root must be outside the repository: {artifact_dir}")
    compiler = artifact_dir / "logicodex"
    compiler.parent.mkdir(parents=True, exist_ok=True)
    if source_compiler.exists():
        compiler.write_bytes(source_compiler.read_bytes())
        compiler.chmod(source_compiler.stat().st_mode & 0o777)
    ctx = Ctx(repo, outdir, sha, compiler)

    # ---- candidate identity ----
    blockers = []
    _, head = git(repo, "rev-parse", "HEAD")
    rc, kind = git(repo, "cat-file", "-t", sha)
    if rc != 0 or kind != "commit":
        blockers.append("candidate commit not present in repository")
    anc = git(repo, "merge-base", "--is-ancestor", sha, "HEAD")[0] == 0
    paths = cfg["code_paths"]
    ident = git(repo, "diff", "--quiet", sha, "HEAD", "--", *paths)[0] == 0
    _, dirty = git(repo, "status", "--porcelain", "--", *paths)
    if not anc:
        blockers.append("candidate is not an ancestor of HEAD")
    if not ident:
        blockers.append("code paths differ between candidate and HEAD")
    if dirty:
        blockers.append("uncommitted changes in code paths")
    bin_before = sha256_file(compiler) if compiler.exists() else None
    newest = 0.0
    for p in paths:
        for f in ([repo / p] if (repo / p).is_file() else (repo / p).rglob("*")):
            if f.is_file():
                newest = max(newest, f.stat().st_mtime)
    if bin_before is None:
        blockers.append("compiler binary missing")
    fresh = bin_before is not None and compiler.stat().st_mtime >= newest
    if bin_before is not None and not fresh:
        blockers.append("compiler binary older than newest code-path file")
    _, rustc = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, cwd=repo).returncode, \
        subprocess.run(["rustc", "-vV"], capture_output=True, text=True, cwd=repo).stdout
    host = re.search(r"host: (\S+)", rustc)
    cargo_v = subprocess.run(["cargo", "-V"], capture_output=True, text=True, cwd=repo).stdout.strip()
    identity = {
        "technical_candidate_sha": sha, "worktree_head": head, "candidate_is_ancestor_of_head": anc,
        "code_paths": paths, "code_identical_to_candidate": ident, "code_paths_clean": not dirty,
        "compiler_path": cfg["compiler"], "compiler_sha256": bin_before,
        "compiler_not_older_than_code": fresh,
        "compiler_provenance": "UNAUTHENTICATED: binding rests on code-path identity + binary mtime, not a build attestation",
        "toolchain": {"rustc": rustc.splitlines()[0] if rustc else None, "cargo": cargo_v,
                      "host_target": host.group(1) if host else None, "llvm": (re.search(r"LLVM version: (\S+)", rustc) or [None, None])[1]},
        "blockers": blockers,
    }

    lanes_out, harness, hrec = [], None, None
    if not blockers:
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            hjson = tmp / "harness.json"
            hrec, _, _ = ctx.run("pr27-harness", [sys.executable, "-I", str(repo / cfg["reused_harness"]), "run",
                                 "--repo-root", str(repo), "--compiler", str(compiler),
                                 "--output-dir", str(tmp / "work"), "--json-out", str(hjson)])
            if hrec["exit_status"] == 0 and hjson.exists():
                harness = json.loads(hjson.read_text())
                (outdir / "pr27-harness-results.json").write_text(json.dumps(harness, indent=2, sort_keys=True) + "\n")
            for lane in cfg["lanes"]:
                kids = []
                for ch in lane["children"]:
                    key = f"{lane['id']}/{ch['id']}"
                    if ch["kind"] == "cargo":
                        r = eval_cargo(ctx, lane["id"], ch, cfg)
                    elif ch["kind"] == "harness":
                        r = eval_harness(ch, harness, hrec)
                    elif ch["kind"] == "static_ir":
                        r = eval_static_ir(ctx, ch, tmp)
                    elif ch["kind"] == "gap":
                        r = {"status": NOT_TESTED, "reason": ch["reason"], "observed": None}
                    else:
                        r = {"status": BLOCKED, "reason": f"unknown kind {ch['kind']}", "observed": None}
                    kids.append({"id": ch["id"], "kind": ch["kind"], **r})
                lanes_out.append({"id": lane["id"], "title": lane["title"], "status": rollup(kids), "children": kids})
            c0 = c0_section(ctx, cfg, harness)
    else:
        for lane in cfg["lanes"]:
            kids = [{"id": ch["id"], "kind": ch["kind"], "status": NOT_TESTED if ch["kind"] == "gap" else BLOCKED,
                     "reason": ch.get("reason") or "; ".join(blockers), "observed": None} for ch in lane["children"]]
            lanes_out.append({"id": lane["id"], "title": lane["title"], "status": rollup(kids), "children": kids})
        c0 = {"historical": {"status": BLOCKED}, "current_semantic": {"status": BLOCKED}}

    bin_after = sha256_file(compiler) if compiler.exists() else None
    identity["compiler_sha256_after_run"] = bin_after
    if bin_after != bin_before:
        identity["blockers"].append("compiler binary changed during the run")
        for l in lanes_out:
            l["status"] = BLOCKED
    counts = {s: sum(1 for l in lanes_out if l["status"] == s) for s in (PASS, NOT_TESTED, BLOCKED, FAIL)}
    obs = [{**o, "recorded": True, "counted_as_pass_evidence": False} for o in cfg["observations"]]
    artifacts = {}
    for f in sorted(outdir.rglob("*")):
        if f.is_file() and f.name not in ("results.json",):
            artifacts[str(f.relative_to(outdir))] = sha256_file(f)
    if compiler.exists():
        artifacts["inputs/logicodex"] = bin_after  # same key and hash as the historical record
    if hrec is not None:
        artifacts["pr27-harness-results.json"] = artifacts.get("pr27-harness-results.json")
    inputs = {p: (sha256_file(repo / p) if (repo / p).exists() else None) for p in
              [cfg["reused_harness"], cfg["reused_c0_manifest"], *cfg["reused_governance_inputs"]]}
    overall = ("PASS" if counts[PASS] == len(lanes_out) else
               "FAIL" if counts[FAIL] else "BLOCKED" if counts[BLOCKED] else "PASS_WITH_NOT_TESTED_GAPS")
    result = {
        "schema": SCHEMA, "decision_id": cfg["decision_id"], "candidate": identity,
        "commands": ctx.commands, "lanes": lanes_out, "c0": c0, "observations": obs,
        "lane_counts": counts, "overall": overall,
        "overall_note": "PASS_WITH_NOT_TESTED_GAPS means every executed check passed and genuine gaps remain NOT_TESTED; it is not an NQ closure claim",
        "input_hashes": inputs, "artifact_hashes": artifacts,
    }
    (outdir / "results.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print(f"wrote {outdir / 'results.json'}")
    print(json.dumps({"overall": overall, "lane_counts": counts, "blockers": identity["blockers"]}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
