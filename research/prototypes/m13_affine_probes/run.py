#!/usr/bin/env python3
"""M13 affine probe harness (standard library only, research-only).

C0-D-01..03 run `logicodex check` (legacy records with a top-level `expected`).
C0-D-06..08 (A8-1 section 5) are variant records whose `expected.kind` is
`check_rejected`, `check_accepted`, `run` or `freestanding_object`. Writes
evidence.json. No native performance claim; C0-D-04/05 stay deferred.
"""
import argparse, hashlib, importlib.util, json, shutil, subprocess, sys, tempfile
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


def run_proc(cmd, root, **kw):
    return subprocess.run(cmd, cwd=root, capture_output=True, timeout=TIMEOUT, **kw)


def carry_forward(probe, prior_by_id, errs):
    """Historical Stage 1 record (governance_status set): D5 made its programs
    Copy-accepted, so it is not re-run; the recorded observation is kept as is."""
    prior = prior_by_id.get(probe["id"])
    if prior is None:
        errs.append(f"{probe['id']}: historical record has no prior evidence to carry forward")
        return dict(probe)
    keys = ["source_sha256"] if "source_sha256" in probe else []
    if any(prior.get(k) != probe.get(k) for k in keys) or prior.get("expected") != probe.get("expected"):
        errs.append(f"{probe['id']}: prior evidence does not match the manifest record")
    for pv, mv in zip(prior.get("variants", []), probe.get("variants", [])):
        if pv.get("source_sha256") != mv.get("source_sha256"):
            errs.append(f"{probe['id']}/{mv.get('name')}: prior evidence does not match the manifest")
    return dict(prior, governance_status=probe["governance_status"],
                governance_note=probe.get("governance_note"),
                evidence_origin="CARRIED_FORWARD_NOT_RERUN")


def normalise(data, work):
    return data.replace(str(work).encode(), b"<work>")


def observe_variant(compiler, root, v, tmp, tag):
    """One observation of a typed A8-1 variant; returns (observed, problems)."""
    exp = v["expected"]
    kind = exp["kind"]
    work = Path(tmp) / tag
    work.mkdir(parents=True, exist_ok=True)
    src = work / "main.ldx"
    src.write_text(v["source"])
    problems = []
    if kind in ("check_rejected", "check_accepted"):
        r = run_proc([str(compiler), "check", str(src)], root)
        text = (r.stdout + r.stderr).decode(errors="replace")
        obs = {"exit_code": r.returncode, "stdout_sha256": sha(normalise(r.stdout, work)),
               "stderr_sha256": sha(normalise(r.stderr, work))}
        if kind == "check_accepted":
            if r.returncode != 0:
                problems.append("expected check success")
        else:
            if r.returncode == 0:
                problems.append("expected check failure, got exit 0")
            if "LLVM module verification failed" in text:
                problems.append("leaked past semantic gate")
            if exp.get("code") is not None:
                obs["code"] = exp["code"]
                obs["code_count"] = text.count(f"code: {exp['code']}")
                if obs["code_count"] != exp["count"]:
                    problems.append(f"expected {exp['count']}x 'code: {exp['code']}', got {obs['code_count']}")
        return obs, problems
    if kind == "run":
        c = run_proc([str(compiler), "compile", str(src), "-o", str(work / "prog")], root)
        if c.returncode != 0:
            return ({"compile_exit_code": c.returncode,
                     "stdout_sha256": sha(normalise(c.stdout, work)),
                     "stderr_sha256": sha(normalise(c.stderr, work))}, ["compile failed"])
        r = run_proc([str(work / "prog")], root)
        obs = {"compile_exit_code": 0, "exit_code": r.returncode,
               "stdout_sha256": sha(r.stdout), "stderr_sha256": sha(r.stderr),
               "stderr": r.stderr.decode(errors="replace")}
        if obs["exit_code"] != exp["exit_code"] or obs["stderr"] != exp["stderr"]:
            problems.append(f"expected exit {exp['exit_code']} stderr {exp['stderr']!r}, "
                            f"got exit {obs['exit_code']} stderr {obs['stderr']!r}")
        return obs, problems
    # freestanding_object: compile, inspect IR and `nm -u`.
    obj = work / "main.o"
    c = run_proc([str(compiler), "compile", "--emit-ir", "--target", "freestanding",
                  str(src), "-o", str(obj)], root)
    obs = {"compile_exit_code": c.returncode, "stdout_sha256": sha(normalise(c.stdout, work)),
           "stderr_sha256": sha(normalise(c.stderr, work))}
    if c.returncode != 0:
        return obs, ["freestanding compile failed"]
    ir = (work / "main.ll").read_text()
    obs["ir_contains_all"] = all(t in ir for t in exp["ir_contains"])
    obs["ir_absent_all"] = not any(t in ir for t in exp["ir_absent"])
    if not shutil.which("nm"):
        return obs, ["nm not available"]
    nm = run_proc(["nm", "-u", str(obj)], root)
    obs["undefined_symbols"] = [l for l in nm.stdout.decode().splitlines() if l.strip()]
    if not obs["ir_contains_all"]:
        problems.append(f"IR missing one of {exp['ir_contains']}")
    if not obs["ir_absent_all"]:
        problems.append(f"IR contains one of {exp['ir_absent']}")
    if obs["undefined_symbols"] != exp["undefined_symbols"]:
        problems.append(f"undefined symbols {obs['undefined_symbols']}")
    return obs, problems


def evaluate_variant(compiler, root, rec, reps, tmp, tag, errs):
    runs = []
    for i in range(reps):
        obs, problems = observe_variant(compiler, root, rec, tmp, f"{tag}_{i}")
        runs.append(obs)
        errs.extend(f"{tag}: rep {i} {p}" for p in problems)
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
    prior_path = Path(a.output_dir) / "evidence.json"
    prior_by_id = {}
    if prior_path.is_file():
        prior_by_id = {r["id"]: r for r in json.loads(prior_path.read_text()).get("probes", [])}
    probes = []
    with tempfile.TemporaryDirectory(prefix="m13_probes_") as tmp:
        for p in manifest["probes"]:
            if p["status"] != "EVALUATED":
                probes.append(dict(p))
                continue
            if "governance_status" in p:
                probes.append(carry_forward(p, prior_by_id, errs))
                continue
            if "expected" not in p:
                # A8-1 typed variant record (C0-D-06..08): no top-level expectation.
                rec = dict(p)
                rec["variants"] = [evaluate_variant(compiler, root, v, a.repetitions, tmp,
                                                    f"{p['id']}_{v['name']}", errs)
                                   for v in p["variants"]]
                probes.append(rec)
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
    print(f"PASS: wrote {out / 'evidence.json'} evaluated={evidence['summary']['evaluated']}/8 "
          f"deferred={evidence['summary']['deferred']}/8")


if __name__ == "__main__":
    main()
