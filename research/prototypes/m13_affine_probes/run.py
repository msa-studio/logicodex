#!/usr/bin/env python3
"""M13 affine Stage 1 probe harness (standard library only, research-only).

Runs `logicodex check` on the three probes Stage 1 can express (C0-D-01..03)
and writes evidence.json. Partial C2 semantic evidence: no native performance
claim; C0-D-04..08 stay deferred with no result.
"""
import argparse, hashlib, importlib.util, json, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
TIMEOUT = 120


def load_validator():
    spec = importlib.util.spec_from_file_location("m13_probe_validator", HERE / "validate_manifest.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def sha(b):
    return hashlib.sha256(b).hexdigest()


def check_once(compiler, root, source, tmp, tag):
    path = Path(tmp) / f"{tag}.ldx"
    path.write_text(source)
    r = subprocess.run([str(compiler), "check", str(path)], cwd=root,
                       capture_output=True, timeout=TIMEOUT)
    return r.returncode, r.stdout, r.stderr


def evaluate(compiler, root, rec, reps, tmp, tag, errs):
    """Return observed/determinism fields for one source+expected pair."""
    exp = rec["expected"]
    runs = []
    for i in range(reps):
        rc, so, se = check_once(compiler, root, rec["source"], tmp, f"{tag}_{i}")
        text = (so + se).decode(errors="replace")
        runs.append({"exit_code": rc, "stdout_sha256": sha(so), "stderr_sha256": sha(se),
                     "code": exp["code"], "code_count": text.count(f"code: {exp['code']}")})
        if rc == 0:
            errs.append(f"{tag}: rep {i} expected check failure, got exit 0")
        if runs[-1]["code_count"] != exp["count"]:
            errs.append(f"{tag}: rep {i} expected {exp['count']}x 'code: {exp['code']}', "
                        f"got {runs[-1]['code_count']}")
        if "LLVM module verification failed" in text:
            errs.append(f"{tag}: rep {i} leaked past semantic gate")
    deterministic = all(r == runs[0] for r in runs)
    if not deterministic:
        errs.append(f"{tag}: nondeterministic across {reps} repetitions")
    out = dict(rec)
    out.update(observed=runs[0], repetitions=reps, deterministic=deterministic,
               rerun_status="DETERMINISTIC" if deterministic else "NONDETERMINISTIC")
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--repo-root", required=True)
    ap.add_argument("--compiler", help="default: <repo-root>/target/debug/logicodex")
    ap.add_argument("--output-dir", default=str(HERE))
    ap.add_argument("--repetitions", type=int, default=3)
    a = ap.parse_args()
    if a.repetitions < 1:
        sys.exit("FAIL: --repetitions must be >= 1")
    root = Path(a.repo_root).resolve()
    compiler = Path(a.compiler) if a.compiler else root / "target/debug/logicodex"
    compiler = compiler if compiler.is_absolute() else Path.cwd() / compiler
    if not compiler.is_file():
        sys.exit(f"FAIL: compiler not found: {compiler} (build explicitly; harness never runs cargo)")

    val = load_validator()
    manifest_path = HERE / "manifest.json"
    errs = val.validate_file(manifest_path)
    if errs:
        sys.exit("FAIL: manifest invalid:\n" + "\n".join(errs))
    manifest = json.loads(manifest_path.read_text())

    head = subprocess.run(["git", "-C", str(root), "rev-parse", "HEAD"], capture_output=True, text=True)
    probes = []
    with tempfile.TemporaryDirectory(prefix="m13_probes_") as tmp:
        for p in manifest["probes"]:
            if p["status"] != "EVALUATED":
                probes.append(dict(p))
                continue
            rec = evaluate(compiler, root, p, a.repetitions, tmp, p["id"], errs)
            rec.pop("variants", None)
            if p.get("variants"):
                rec["variants"] = [evaluate(compiler, root, v, a.repetitions, tmp,
                                            f"{p['id']}_{v['name']}", errs)
                                   for v in p["variants"]]
            probes.append(rec)

    evidence = {k: manifest[k] for k in ("schema", "baseline_sha", "candidate_name", "stage", "claim")}
    evidence.update(
        candidate_head=head.stdout.strip() if head.returncode == 0 else None,
        compiler=str(compiler), repetitions=a.repetitions,
        summary={"evaluated": sum(p["status"] == "EVALUATED" for p in probes),
                 "deferred": sum(p["status"] == "DEFERRED_PENDING_STAGE" for p in probes),
                 "total": len(probes)},
        probes=probes)
    if errs:
        print("\n".join("FAIL: " + e for e in errs))
        sys.exit(1)
    out = Path(a.output_dir)
    out.mkdir(parents=True, exist_ok=True)
    (out / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
    verrs = val.validate_file(out / "evidence.json", evidence=True)
    if verrs:
        print("\n".join("FAIL: " + e for e in verrs))
        sys.exit(1)
    print(f"PASS: wrote {out / 'evidence.json'} evaluated=3/8 deferred=5/8")


if __name__ == "__main__":
    main()
