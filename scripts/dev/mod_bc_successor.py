#!/usr/bin/env python3
"""MOD-01 successor baselines (OD-MOD-BC-LEX-ALIGN-01 B3): compare | write | check. Stdlib only.

Exit: 0 ok, 1 refused/failed, 2 unsupported layout or usage.
"""
import argparse, hashlib, json, os, re, shutil, signal, subprocess, sys, tempfile
from pathlib import Path

SCHEMA = "mod-bc-successor-v1"
MEMBERS = ["corpus.json", "env.json", "records.jsonl", "perf.json", "digest.json"]
KEY = ["lane", "path", "command_variant", "language", "target", "grants", "stdin_sha256"]
FAULT = lambda stage: None  # noqa: E731  (test hook, called between write steps)


class Refused(Exception):
    pass


def sha(b):
    return hashlib.sha256(b).hexdigest()


def digest(d):
    """Same bytes as digest_json() in mod_bc_baseline.sh."""
    agg, rows = hashlib.sha256(), []
    for m in MEMBERS[:4]:
        b = (Path(d) / m).read_bytes()
        if b"\r" in b:
            raise Refused(f"CRLF in {m}")
        agg.update(m.encode() + b"\0" + b)
        rows.append({"file": m, "bytes": len(b), "sha256": sha(b)})
    return json.dumps({"schema": "mod-bc-digest-v1", "newline": "LF", "members": rows,
                       "baseline_record_sha256": agg.hexdigest()}, indent=2) + "\n"


def capture(root, out):
    """Same capture test and environment as mod_bc_baseline.sh (mode verify, pinned LLVM)."""
    sh = (root / "scripts/dev/mod_bc_baseline.sh").read_text()
    src = re.search(r'^SOURCE_REVISION="([0-9a-f]{40})"', sh, re.M).group(1)
    env = dict(os.environ, LC_ALL="C", LANG="C", TZ="UTC", NO_COLOR="1", MOD_BC_MODE="verify",
               MOD_BC_OUTPUT=str(out / "records.jsonl"), MOD_BC_SOURCE_REV=src,
               MOD_BC_HARNESS_REV=json.loads((root / "research/mod_bc/baseline/env.json").read_text())["harness_revision"])
    prefix = os.environ.get("LOGICODEX_LLVM_PREFIX", str(Path.home() / ".cache/logicodex-llvm-23.1.7"))
    boot = ('eval "$(bash scripts/dev/install_llvm_pinned.sh --prefix "$1" 2>/dev/null | grep ^export)" || exit 3; '
            'want=$(python3 -c \'import json;print(json.load(open("toolchain/llvm.lock.json"))["llvm_version"])\'); '
            '[ "$("$LLVM_CONFIG_PATH" --version)" = "$want" ] || exit 3; shift; exec "$@"')
    with open(out / "capture.log", "w") as log:
        r = subprocess.run(["timeout", "--kill-after=10s", "1500s", "bash", "-c", boot, "_", prefix, "cargo", "test",
                            "--test", "mod_bc_equivalence", "--", "--ignored", "mod_bc_capture"],
                           cwd=root, env=env, stdout=log, stderr=subprocess.STDOUT)
    if r.returncode:
        tail = "\n".join((out / "capture.log").read_text(errors="replace").splitlines()[-40:])
        raise Refused(f"capture failed rc={r.returncode}\n{tail}")


def load(d):
    recs = {}
    for line in (Path(d) / "records.jsonl").read_bytes().split(b"\n"):
        if line:
            r = json.loads(line)
            k = tuple(json.dumps(r[f], sort_keys=True) for f in KEY)
            if k in recs:
                raise Refused(f"duplicate record identity in {d}: {r['lane']} {r['path']}")
            recs[k] = (sha(line + b"\n"), r)
    return recs


def entry(r, **kw):
    return {**{f: r[f] for f in KEY}, **kw}


def diff(old, new):
    o, n = load(old), load(new)
    ch = [entry(n[k][1], old_record_sha256=o[k][0], new_record_sha256=n[k][0],
                changed=sorted(f for f in set(o[k][1]) | set(n[k][1]) if o[k][1].get(f) != n[k][1].get(f)))
          for k in o if k in n and o[k][0] != n[k][0]]
    if [k for k in o if k in n] != [k for k in n if k in o]:
        raise Refused("the order of the records changed")
    return (ch, [entry(n[k][1], new_record_sha256=n[k][0]) for k in n if k not in o],
            [entry(o[k][1], old_record_sha256=o[k][0]) for k in o if k not in n])


def show(ch, add, rem):
    for name, rows in (("changed", ch), ("added", add), ("removed", rem)):
        print(f"{name}: {len(rows)}")
        for e in rows:
            print(f"  {name} lane={e['lane']} path={e['path']} variant={e['command_variant']}"
                  + (f" fields={','.join(e['changed'])}" if name == "changed" else ""))


def two_captures(root, tmp):
    outs = []
    for i in (1, 2):
        o = Path(tmp) / f"run{i}"; o.mkdir()
        capture(root, o); outs.append(o)
    for m in ("records.jsonl", "corpus.json", "env.json"):
        if (outs[0] / m).read_bytes() != (outs[1] / m).read_bytes():
            raise Refused(f"the two captures differ in {m}")
    return outs[0]


def history(root, ident):
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9-]*", ident):
        raise Refused(f"not a valid ID: {ident!r}")
    return root / "research/mod_bc/baseline-history" / ident


def git_dirty(root):
    out = subprocess.run(["git", "status", "--porcelain", "--untracked-files=all"], cwd=root,
                         capture_output=True, text=True, check=True).stdout
    return [l for l in out.splitlines() if " .hermes/" not in l]


def cover(rows, reasons):
    """Each changed/added/removed record needs exactly one reason; each reason must match a record."""
    hits = [0] * len(reasons)
    for lst in rows:
        for e in lst:
            m = [i for i, r in enumerate(reasons) if r.get("reason") and r["lane"] == e["lane"]
                 and r.get("path", e["path"]) == e["path"] and r.get("variant", e["command_variant"]) == e["command_variant"]]
            if len(m) != 1:
                raise Refused(f"{len(m)} reasons match {e['lane']} {e['path']} ({e['command_variant']})")
            e["reason"] = reasons[m[0]]["reason"]; hits[m[0]] += 1
    if 0 in hits:
        raise Refused(f"reason matches no record: {reasons[hits.index(0)]}")


def write(root, a):
    base, hist = root / "research/mod_bc/baseline", history(root, a.id)
    if hist.exists():
        raise Refused(f"history folder exists: {a.id}")
    if git_dirty(root):
        raise Refused("clean tree required: " + "; ".join(git_dirty(root)))
    reasons = json.loads(Path(a.reasons).read_text())
    if (a.allow_corpus_drift or a.allow_env_drift) and not a.drift_reason:
        raise Refused("declared drift needs --drift-reason")
    undo, stage = [], hist.parent / f".stage-{a.id}"
    old = {m: (base / m).read_bytes() for m in MEMBERS}
    with tempfile.TemporaryDirectory() as tmp:
        new = two_captures(root, tmp)
        drift = {k: a.drift_reason for k, flag in (("corpus", a.allow_corpus_drift), ("env", a.allow_env_drift)) if flag}
        for k in ("corpus", "env"):
            if (new / f"{k}.json").read_bytes() != old[f"{k}.json"] and k not in drift:
                raise Refused(f"{k}.json drift is not declared")
        ch, add, rem = diff(base, new)
        show(ch, add, rem)
        cover([ch, add, rem], reasons)
        drift = {k: v for k, v in drift.items() if (new / f"{k}.json").read_bytes() != old[f"{k}.json"]}
        if not (ch or add or rem or drift):
            raise Refused("nothing changed; a successor is not needed")
        env = json.loads((new / "env.json").read_text())
        lanes = {}
        for e in ch + add + rem:
            lanes[e["lane"]] = lanes.get(e["lane"], 0) + 1
        n_old, n_new = len(load(base)), len(load(new))
        succ = {"schema": SCHEMA, "decision": a.decision, "defect": a.id, "baseline": "research/mod_bc/baseline",
                "source_revision": env.get("source_revision"), "harness_revision": env.get("harness_revision"),
                "summary": {"old_records": n_old, "new_records": n_new, "changed_records": len(ch),
                            "added_records": len(add), "removed_records": len(rem), "lanes": lanes},
                "changed_records": ch, "added_records": add, "removed_records": rem,
                "validation": {"captures_identical": True}}
        if drift:
            succ["drift"] = drift
        try:
            undo.append(lambda: [shutil.rmtree(d, True) for d in (stage, hist)])
            stage.mkdir()
            for m in MEMBERS:
                (stage / m).write_bytes(old[m])
            (stage / "successor.json").write_text(json.dumps(succ, indent=2) + "\n")
            files = MEMBERS + ["successor.json"]
            (stage / "SHA256SUMS").write_text("".join(f"{sha((stage / f).read_bytes())}  {f}\n" for f in files))
            FAULT("staged")
            os.rename(stage, hist)
            FAULT("history")
            stage_new = Path(tmp) / "members"; stage_new.mkdir()
            for m in ("corpus.json", "env.json", "records.jsonl", "perf.json"):
                shutil.copy(new / m if m != "perf.json" else base / m, stage_new / m)
            (stage_new / "digest.json").write_text(digest(stage_new))
            n = 0
            for m in MEMBERS:
                if (stage_new / m).read_bytes() != old[m]:
                    undo.append(lambda m=m: (base / m).write_bytes(old[m]))
                    tmpf = base / (m + ".tmp"); shutil.copy(stage_new / m, tmpf); os.replace(tmpf, base / m)
                    n += 1; FAULT(f"baseline-{n}")
        except BaseException:
            for u in reversed(undo):
                u()
            for m in MEMBERS:
                (base / (m + ".tmp")).unlink(missing_ok=True)
            raise
    print(f"wrote {hist.relative_to(root)}; run: scripts/dev/mod_bc_baseline.sh verify")


def check(root, a):
    hist = history(root, a.id)
    succ = Path(a.successor) if a.successor else root / "research/mod_bc/baseline"
    try:
        decl = json.loads((hist / "successor.json").read_text())
        ok_layout = decl["schema"] == SCHEMA and all((hist / f).is_file() for f in MEMBERS + ["SHA256SUMS"])
    except (OSError, ValueError, KeyError):
        ok_layout = False
    if not ok_layout:
        print(f"check: {a.id} uses a layout that is not supported (needs {SCHEMA}, 5 members, SHA256SUMS)")
        return 2
    errs = []
    sums = dict(reversed(l.split("  ", 1)) for l in (hist / "SHA256SUMS").read_text().splitlines())
    have = {p.name for p in hist.iterdir()} - {"SHA256SUMS"}
    if set(sums) != have:
        errs.append(f"SHA256SUMS names {sorted(sums)} but folder has {sorted(have)}")
    errs += [f"SHA256SUMS mismatch: {f}" for f in sorted(have & set(sums)) if sha((hist / f).read_bytes()) != sums[f]]
    for d in (hist, succ):
        if digest(d) != (d / "digest.json").read_text():
            errs.append(f"digest.json does not match members in {d}")
    for k in ("corpus", "env", "perf"):
        if (hist / f"{k}.json").read_bytes() != (succ / f"{k}.json").read_bytes() and k not in decl.get("drift", {}):
            errs.append(f"{k}.json differs and successor.json does not declare it")
    ch, add, rem = diff(hist, succ)
    sig = lambda rows, *x: sorted(json.dumps([e[f] for f in KEY] + [e.get(f) for f in x]) for e in rows)  # noqa: E731
    for name, got, more in (("changed", ch, ("old_record_sha256", "new_record_sha256")), ("added", add, ("new_record_sha256",)), ("removed", rem, ("old_record_sha256",))):
        d = decl[f"{name}_records"]
        if sig(got, *more) != sig(d, *more):
            errs.append(f"{name} records differ from what successor.json declares ({len(got)} actual, {len(d)} declared)")
        errs += [f"{name} record without reason: {e['path']}" for e in d if not e.get("reason")]
    print("\n".join(errs) or f"check {a.id}: OK ({len(ch)} changed, {len(add)} added, {len(rem)} removed declared exactly)")
    return 1 if errs else 0


def main(argv):
    p = argparse.ArgumentParser(prog="mod_bc_successor")
    p.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    s = p.add_subparsers(dest="cmd", required=True)
    s.add_parser("compare")
    w = s.add_parser("write"); w.add_argument("id")
    w.add_argument("--decision", required=True); w.add_argument("--reasons", required=True)
    w.add_argument("--allow-corpus-drift", action="store_true"); w.add_argument("--allow-env-drift", action="store_true")
    w.add_argument("--drift-reason")
    c = s.add_parser("check"); c.add_argument("id"); c.add_argument("--successor")
    try:
        a = p.parse_args(argv)
    except SystemExit as e:
        return 2 if e.code else 0
    root = a.root.resolve()
    signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(KeyboardInterrupt()))
    try:
        if a.cmd == "check":
            return check(root, a)
        if a.cmd == "write":
            write(root, a)
        else:
            with tempfile.TemporaryDirectory() as tmp:
                base, new = root / "research/mod_bc/baseline", two_captures(root, tmp)
                for m in ("corpus.json", "env.json"):
                    print(f"{m}: {'same' if (base / m).read_bytes() == (new / m).read_bytes() else 'differs'}")
                show(*diff(base, new))
        return 0
    except Refused as e:
        print(f"refused: {e}", file=sys.stderr)
    except KeyboardInterrupt:
        print("interrupted; repository restored", file=sys.stderr)
        return 130
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
