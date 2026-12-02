#!/usr/bin/env python3
"""Metrics harness for the frozen C0 corpus (standard library only).

Research-only. `baseline` mode measures the unmodified baseline compiler;
`candidate-m13-affine-stage1` mode records C2 Stage 1 evidence for M13 over the
same 12 executable C0 cases. Neither mode makes a native performance claim.
"""
import argparse, hashlib, importlib.util, json, re, shutil, subprocess, sys
from pathlib import Path

SCHEMA = "native-metrics-harness/1"
EVIDENCE_CLASS = "BASELINE_ONLY_METRICS"
CANDIDATE_EVIDENCE_CLASS = "CANDIDATE_M13_AFFINE_STAGE1_METRICS"
BASELINE_MODE, CANDIDATE_MODE = "baseline", "candidate-m13-affine-stage1"
MODES = [BASELINE_MODE, CANDIDATE_MODE]
REPS = 3
CLAIMS = {
    "candidate_execution": False,
    "native_performance_claim": False,
    "m13_implemented": False,
    "m00_candidate_selected": False,
}
CANDIDATE_CLAIMS = dict(CLAIMS, candidate_execution=True, m13_implemented=True)
CANDIDATE_STAGE, CANDIDATE_NAME = "affine-stage1", "M13"
EVIDENCE_BY_MODE = {BASELINE_MODE: EVIDENCE_CLASS, CANDIDATE_MODE: CANDIDATE_EVIDENCE_CLASS}
SHA1_RE = re.compile(r"^[0-9a-f]{40}$")
IR_KEYS = ["alloca", "load", "store", "array_in_bounds", "array_bounds_fail", "llvm.trap"]
HASH_KEYS = ["executable_sha256", "object_sha256", "ir_sha256",
             "compile_stdout_sha256", "compile_stderr_sha256",
             "run_stdout_sha256", "run_stderr_sha256"]
TIMEOUT = 120
TMP_RE = re.compile(rb"[^\s:]*/cc[A-Za-z0-9]{6,}\.o")  # linker temp object, random per run
SHA_RE = re.compile(r"^[0-9a-f]{64}$")


def sha(b):
    return hashlib.sha256(b).hexdigest()


def load_validator(root):
    p = root / "research/prototypes/c0_corpus/validate_manifest.py"
    spec = importlib.util.spec_from_file_location("c0_validate_manifest", p)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def git_head(root):
    r = subprocess.run(["git", "-C", str(root), "rev-parse", "HEAD"], capture_output=True, text=True)
    head = r.stdout.strip()
    if r.returncode != 0 or not SHA1_RE.match(head):
        sys.exit(f"FAIL: cannot resolve git HEAD of {root}")
    return head


def candidate_fields(cases, m, execution_sha):
    ok = sum(1 for c in cases if c["expected_match"] is True)
    return {
        "stage": CANDIDATE_STAGE, "candidate_name": CANDIDATE_NAME,
        "execution_sha": execution_sha,
        "acceptance_count": ok, "total_count": len(cases),
        "acceptance_rate": ok / len(cases) if cases else 0.0,
        "deferred_count": len(m["deferred_cases"]),
    }


def sh(cmd, cwd):
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, timeout=TIMEOUT)
    return r.returncode, r.stdout, r.stderr


def text_size(object_path):
    if not shutil.which("llvm-size"):
        return None, "tool-unavailable: llvm-size not found on PATH"
    r = subprocess.run(["llvm-size", "-A", "-x", str(object_path)], capture_output=True, text=True)
    if r.returncode != 0:
        return None, f"tool-unavailable: llvm-size exited {r.returncode}"
    for line in r.stdout.splitlines():
        f = line.split()
        if len(f) >= 2 and f[0] == ".text":
            return int(f[1], 16), None
    return None, "tool-unavailable: no .text section in llvm-size output"


def undefined_symbols(object_path):
    if not shutil.which("nm"):
        return None, "tool-unavailable: nm not found on PATH"
    r = subprocess.run(["nm", "-u", str(object_path)], capture_output=True, text=True)
    if r.returncode != 0:
        return None, f"tool-unavailable: nm exited {r.returncode}"
    return len([l for l in r.stdout.splitlines() if l.strip()]), None


def ir_counts(ir_bytes):
    t = ir_bytes.decode("utf-8", "replace")
    return {k: t.count(k) for k in IR_KEYS}  # raw substring occurrences (grep -o style)


def one_rep(compiler, root, case, workdir, errs):
    cid = case["id"]
    exp = case["expected"]
    src = root / case["path"]
    workdir.mkdir(parents=True)
    exe, obj, irbase = workdir / "exe" / "prog", workdir / "obj" / "prog.o", workdir / "ir" / "prog"
    for d in (exe.parent, obj.parent, irbase.parent):
        d.mkdir()
    rec = {}
    # executable compile + run
    rc, so, se = sh([str(compiler), "compile", str(src), "-o", str(exe)], root)
    # compiler echoes per-rep output paths and random linker temp names; normalize
    wd = str(workdir).encode()
    norm = lambda b: TMP_RE.sub(b"<TMP>/cc<RAND>.o", b.replace(wd, b"<WORK>"))
    rec["compile_exit"] = rc
    rec["compile_stdout_sha256"], rec["compile_stderr_sha256"] = sha(norm(so)), sha(norm(se))
    if rc != exp["compile_exit"]:
        errs.append(f"{cid}: compile exit {rc} != {exp['compile_exit']}")
        return None
    rrc, rso, rse = sh([str(exe)], workdir)
    rec["run_exit"], rec["run_stdout_sha256"], rec["run_stderr_sha256"] = rrc, sha(rso), sha(rse)
    if rrc != exp["run_exit"]:
        errs.append(f"{cid}: run exit {rrc} != {exp['run_exit']}")
    if rso.decode("utf-8", "replace") != exp["stdout"]:
        errs.append(f"{cid}: stdout mismatch")
    if rse.decode("utf-8", "replace") != exp["stderr"]:
        errs.append(f"{cid}: stderr mismatch")
    rec["executable_sha256"] = sha(exe.read_bytes())
    # object only
    rc, _, _ = sh([str(compiler), "compile", str(src), "--object-only", "-o", str(obj)], root)
    if rc != 0 or not obj.is_file():
        errs.append(f"{cid}: --object-only failed (exit {rc})")
        return None
    rec["object_sha256"] = sha(obj.read_bytes())
    # IR: compiler writes <-o path with .ll extension>
    rc, _, _ = sh([str(compiler), "compile", str(src), "--emit-ir", "-o", str(irbase)], root)
    ir = irbase.with_suffix(".ll")
    if rc != 0 or not ir.is_file():
        errs.append(f"{cid}: --emit-ir failed (exit {rc})")
        return None
    irb = ir.read_bytes()
    rec["ir_sha256"] = sha(irb)
    rec["_obj"], rec["_ir"] = obj, irb
    return rec


def run_case(compiler, root, case, out, errs):
    data = (root / case["path"]).read_bytes()
    if sha(data) != case["sha256"]:
        errs.append(f"{case['id']}: source sha256 mismatch")
        return None
    reps = []
    for i in range(REPS):
        r = one_rep(compiler, root, case, out / "work" / case["id"] / f"rep{i}", errs)
        if r is None:
            return None
        reps.append(r)
    first = reps[0]
    for i, r in enumerate(reps[1:], 1):
        for k in HASH_KEYS + ["compile_exit", "run_exit"]:
            if r[k] != first[k]:
                errs.append(f"{case['id']}: nondeterministic {k} in rep{i}")
    obj, irb = first.pop("_obj"), first.pop("_ir")
    ts, ts_reason = text_size(obj)
    nu, nu_reason = undefined_symbols(obj)
    return {
        "id": case["id"], "path": case["path"], "source_sha256": case["sha256"],
        "repetitions": REPS, "deterministic": True,
        **{k: first[k] for k in ["compile_exit", "run_exit"] + HASH_KEYS},
        "text_size_bytes": ts, "text_size_unavailable_reason": ts_reason,
        "undefined_symbol_count": nu, "undefined_symbol_unavailable_reason": nu_reason,
        "ir_counts": ir_counts(irb),
        "expected_match": True,
    }


def totals(cases):
    ts = [c["text_size_bytes"] for c in cases]
    return {
        "case_count": len(cases),
        "executions": len(cases) * REPS,
        "text_size_bytes_sum": None if any(t is None for t in ts) else sum(ts),
        "undefined_symbol_count_sum": None if any(c["undefined_symbol_count"] is None for c in cases)
        else sum(c["undefined_symbol_count"] for c in cases),
        "ir_counts": {k: sum(c["ir_counts"][k] for c in cases) for k in IR_KEYS},
    }


def collect(args):
    root, out = Path(args.repo_root).resolve(), Path(args.output_dir).resolve()
    compiler = Path(args.compiler) if args.compiler else root / "target/debug/logicodex"
    compiler = compiler if compiler.is_absolute() else (Path.cwd() / compiler)
    if not compiler.is_file():
        sys.exit(f"FAIL: compiler not found: {compiler} (build it explicitly; harness never runs cargo)")
    if out == root or root in out.parents:
        sys.exit("FAIL: output directory must be outside the repository")
    if out.exists() and any(out.iterdir()):
        sys.exit(f"FAIL: output directory not empty: {out}")
    mode = args.mode or BASELINE_MODE
    execution_sha = git_head(root) if mode == CANDIDATE_MODE else None
    manifest = root / "research/prototypes/c0_corpus/manifest.json"
    errs = load_validator(root).validate(manifest, root)
    if errs:
        sys.exit("FAIL: manifest validation:\n" + "\n".join(errs))
    m = json.loads(manifest.read_text())
    out.mkdir(parents=True, exist_ok=True)
    errs, cases = [], []
    for c in m["cases"]:
        r = run_case(compiler, root, c, out, errs)
        if r is None or errs:
            break
        cases.append(r)
    if errs:
        sys.exit("FAIL:\n" + "\n".join(errs))
    mode = args.mode or BASELINE_MODE
    doc = {
        "schema_version": SCHEMA, "evidence_class": EVIDENCE_BY_MODE[mode],
        "baseline_sha": m["baseline_sha"], "compiler": str(compiler),
        "repetitions": REPS, "cases": cases, "totals": totals(cases),
        "claims": dict(CANDIDATE_CLAIMS if mode == CANDIDATE_MODE else CLAIMS),
    }
    if mode == CANDIDATE_MODE:
        doc.update(candidate_fields(cases, m, execution_sha))
    if args.json_out:
        Path(args.json_out).write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n")
    else:
        (out / "metrics.json").write_text(json.dumps(doc, indent=2, sort_keys=True) + "\n")
    shutil.rmtree(out / "work")
    print(f"PASS: {len(cases)} cases x {REPS} reps, deterministic, expected results matched")
    return doc


def validate(path, root, mode=None):
    root = Path(root).resolve()
    errs = []
    try:
        raw = Path(path).read_text()
        d = json.loads(raw)
    except OSError as e:
        return [f"cannot read {path}: {e}"]
    except ValueError as e:
        return [f"not valid JSON: {e}"]
    if raw != json.dumps(d, indent=2, sort_keys=True) + "\n":
        errs.append("not canonical sorted serialization")
    if d.get("schema_version") != SCHEMA:
        errs.append("bad schema_version")
    if mode is None:  # infer from the document; unknown classes fail strictly
        mode = next((k for k, v in EVIDENCE_BY_MODE.items() if v == d.get("evidence_class")), None)
        if mode is None:
            errs.append("bad evidence_class")
            return errs
    elif d.get("evidence_class") != EVIDENCE_BY_MODE[mode]:
        errs.append(f"bad evidence_class for mode {mode}")
    cand = mode == CANDIDATE_MODE
    if d.get("repetitions") != REPS:
        errs.append("bad repetitions")
    want_claims = CANDIDATE_CLAIMS if cand else CLAIMS
    if d.get("claims") != want_claims:
        errs.append(f"claims must equal {want_claims}")
    for k in ("baseline_sha", "compiler"):
        if not isinstance(d.get(k), str) or not d[k]:
            errs.append(f"missing {k}")
    mpath = root / "research/prototypes/c0_corpus/manifest.json"
    merrs = load_validator(root).validate(mpath, root)
    errs += [f"manifest: {e}" for e in merrs]
    if merrs:
        return errs
    m = json.loads(mpath.read_text())
    if d.get("baseline_sha") != m["baseline_sha"]:
        errs.append("baseline_sha differs from manifest")
    cases = d.get("cases", [])
    if [c.get("id") for c in cases] != [c["id"] for c in m["cases"]]:
        errs.append("case ids differ from the 12 manifest baseline cases")
        return errs
    for c, mc in zip(cases, m["cases"]):
        cid, e = c["id"], mc["expected"]
        if c.get("path") != mc["path"]:
            errs.append(f"{cid}: path mismatch")
        if c.get("source_sha256") != mc["sha256"] or sha((root / mc["path"]).read_bytes()) != c.get("source_sha256"):
            errs.append(f"{cid}: source hash mismatch")
        if c.get("repetitions") != REPS or c.get("deterministic") is not True:
            errs.append(f"{cid}: not 3x deterministic")
        if c.get("expected_match") is not True:
            errs.append(f"{cid}: expected_match not true")
        if c.get("compile_exit") != e["compile_exit"] or c.get("run_exit") != e["run_exit"]:
            errs.append(f"{cid}: exit code differs from expected")
        if c.get("run_stdout_sha256") != sha(e["stdout"].encode()):
            errs.append(f"{cid}: stdout hash differs from expected")
        if c.get("run_stderr_sha256") != sha(e["stderr"].encode()):
            errs.append(f"{cid}: stderr hash differs from expected")
        for k in HASH_KEYS:
            if not SHA_RE.match(str(c.get(k))):
                errs.append(f"{cid}: bad {k}")
        for k, rk in (("text_size_bytes", "text_size_unavailable_reason"),
                      ("undefined_symbol_count", "undefined_symbol_unavailable_reason")):
            v, why = c.get(k), c.get(rk)
            if v is None and not why:
                errs.append(f"{cid}: {k} null without reason")
            if v is not None and (not isinstance(v, int) or isinstance(v, bool) or v < 0 or why):
                errs.append(f"{cid}: bad {k}")
        ic = c.get("ir_counts")
        if not isinstance(ic, dict) or sorted(ic) != sorted(IR_KEYS) or \
                any(not isinstance(v, int) or isinstance(v, bool) or v < 0 for v in ic.values()):
            errs.append(f"{cid}: bad ir_counts")
    t = d.get("totals", {})
    if all(isinstance(c.get("ir_counts"), dict) and sorted(c["ir_counts"]) == sorted(IR_KEYS) for c in cases):
        try:
            if t != totals(cases):
                errs.append("totals do not match cases")
        except TypeError:
            errs.append("totals not computable from cases")
    if t.get("case_count") != 12 or t.get("executions") != 36:
        errs.append("totals count != 12 cases / 36 executions")
    cfields = ("stage", "candidate_name", "execution_sha", "acceptance_count",
               "total_count", "acceptance_rate", "deferred_count")
    if not cand:
        errs += [f"{k} not allowed in baseline mode" for k in cfields if k in d]
    else:
        if d.get("stage") != CANDIDATE_STAGE:
            errs.append(f"stage must be {CANDIDATE_STAGE}")
        if d.get("candidate_name") != CANDIDATE_NAME:
            errs.append(f"candidate_name must be {CANDIDATE_NAME}")
        if not SHA1_RE.match(str(d.get("execution_sha"))):
            errs.append("bad execution_sha")
        ok = sum(1 for c in cases if c.get("expected_match") is True)
        for k, v in (("acceptance_count", ok), ("total_count", len(m["cases"])),
                     ("deferred_count", len(m["deferred_cases"]))):
            if type(d.get(k)) is not int or d[k] != v:
                errs.append(f"{k} must be {v}")
        if d.get("deferred_count") != 8:
            errs.append("deferred_count must be 8")
        rate = d.get("acceptance_rate")
        if isinstance(rate, bool) or not isinstance(rate, (int, float)) or rate != ok / len(m["cases"]):
            errs.append(f"acceptance_rate must be {ok / len(m['cases'])}")
    return errs


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--repo-root", help="repository root (required to run)")
    ap.add_argument("--output-dir", help="empty scratch dir outside the repo (required to run)")
    ap.add_argument("--compiler", help="override compiler (default <repo-root>/target/debug/logicodex)")
    ap.add_argument("--json-out", help="metrics JSON path (default <output-dir>/metrics.json)")
    ap.add_argument("--mode", choices=MODES,
                    help=f"measurement mode (default {BASELINE_MODE} when running; when validating, "
                         "inferred from evidence_class and enforced if given)")
    ap.add_argument("--validate", metavar="JSON", help="validate a metrics JSON instead of running")
    a = ap.parse_args()
    if a.validate:
        if not a.repo_root:
            ap.error("--validate requires --repo-root")
        errs = validate(a.validate, a.repo_root, a.mode)
        for e in errs:
            print("FAIL:", e)
        if errs:
            return 1
        print("PASS: schema, counts, claims, source hashes, determinism, expected results OK")
        return 0
    if not a.repo_root or not a.output_dir:
        ap.error("--repo-root and --output-dir are required")
    collect(a)
    return 0


if __name__ == "__main__":
    sys.exit(main())
