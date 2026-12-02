#!/usr/bin/env python3
"""Validate the frozen C0 baseline-subset manifest (standard library only)."""
import argparse, hashlib, json, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
EXPECTED_CASES = {
    "C0-B-00": "examples/00_sanity.ldx",
    "C0-B-01A": "examples/01a_variables.ldx",
    "C0-B-01B": "examples/01b_arithmetic.ldx",
    "C0-B-01C": "examples/01c_boolean.ldx",
    "C0-B-02A": "examples/02a_if_then_else.ldx",
    "C0-B-02B": "examples/02b_while_loop.ldx",
    "C0-B-02C": "examples/02c_loop_break_continue.ldx",
    "C0-B-03A": "examples/03a_functions.ldx",
    "C0-B-03B": "examples/03b_recursion.ldx",
    "C0-B-04A": "examples/04a_struct.ldx",
    "C0-B-04B": "examples/04b_bitwise.ldx",
    "C0-B-05": "examples/05_comprehensive.ldx",
}
EXPECTED_PROBES = [
    "move", "use-after-move", "maybe-moved-branch-loop", "nested-region",
    "temporary-region-escape", "scoped-reference-storage-return",
    "string-ownership-allocation", "array-capacity-overflow",
]
DEFERRED_STATUS = "DEFERRED_PENDING_M13_SYNTAX_OR_POLICY"
SECRET_RE = re.compile(
    r"AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----|gh[pousr]_[A-Za-z0-9]{20,}"
    r"|sk-[A-Za-z0-9]{20,}|(?i:(password|secret|api[_-]?key|token)\s*[:=]\s*\S+)")


def validate(manifest_path, root):
    errs = []
    raw = Path(manifest_path).read_text()
    try:
        m = json.loads(raw)
    except ValueError as e:
        return [f"manifest not valid JSON: {e}"]
    if raw != json.dumps(m, indent=2, sort_keys=True) + "\n":
        errs.append("manifest is not canonical sorted serialization")
    if SECRET_RE.search(raw):
        errs.append("possible secret in manifest")
    cases = m.get("cases", [])
    ids = [c.get("id") for c in cases]
    if ids != sorted(ids):
        errs.append("cases not sorted by id")
    if sorted(ids) != sorted(EXPECTED_CASES):
        errs.append(f"case ids mismatch: {ids}")
    for c in cases:
        cid = c.get("id")
        if EXPECTED_CASES.get(cid) != c.get("path"):
            errs.append(f"{cid}: unexpected path {c.get('path')}")
            continue
        f = Path(root) / c["path"]
        if not f.is_file():
            errs.append(f"{cid}: missing file {c['path']}")
            continue
        data = f.read_bytes()
        if hashlib.sha256(data).hexdigest() != c.get("sha256"):
            errs.append(f"{cid}: sha256 mismatch for {c['path']}")
        if SECRET_RE.search(data.decode("utf-8", "replace")):
            errs.append(f"{cid}: possible secret in source")
        for k in ("source_category", "baseline_command", "memory_intent_tags", "expected"):
            if not c.get(k):
                errs.append(f"{cid}: missing {k}")
        if c.get("memory_intent_tags") != sorted(c.get("memory_intent_tags") or []):
            errs.append(f"{cid}: tags not sorted")
    d = m.get("deferred_cases", [])
    if len(d) != 8:
        errs.append(f"deferred_cases count {len(d)} != 8")
    if [x.get("probe") for x in d] != EXPECTED_PROBES:
        errs.append("deferred probes mismatch")
    for x in d:
        if x.get("status") != DEFERRED_STATUS:
            errs.append(f"{x.get('id')}: bad status {x.get('status')}")
    if m.get("hg7_status") != "NOT_YET_EVALUATED":
        errs.append("hg7_status must be NOT_YET_EVALUATED")
    return errs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--manifest", default=str(HERE / "manifest.json"))
    ap.add_argument("--root", default=str(ROOT))
    a = ap.parse_args()
    errs = validate(a.manifest, a.root)
    for e in errs:
        print("FAIL:", e)
    if errs:
        return 1
    print("PASS: 12 cases, 8 deferred, hashes/serialization/secrets OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
