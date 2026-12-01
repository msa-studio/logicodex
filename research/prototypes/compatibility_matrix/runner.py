#!/usr/bin/env python3
"""Build and validate the R4 compatibility matrix.

Usage: python3 runner.py [--out FILE]
Exit 0: schema valid, ids unique, required fields present, derived statuses
match stored statuses, every cited F8 scenario exists in the live R3 corpus
with the snapshotted outcome, output is key-sorted JSON, and a rerun is
byte-identical. Exit 1 otherwise.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import matrix  # noqa: E402
import semantics  # noqa: E402

R3_DIR = os.path.join(os.path.dirname(HERE), "falsification_m13_m14_m15")

REQUIRED_FIELDS = (
    "semantic_contract", "mechanisms", "boundary", "observed_host_status", "evidence_source",
    "safety_condition", "failure_condition", "profile_restriction", "hidden_authority_risk",
    "native_status", "disposition",
)
ALLOWED_STATUS = ("HOST_OBSERVED_COMPATIBLE", "HOST_OBSERVED_BLOCKED", "HOST_OBSERVED_MIXED",
                  "HYPOTHESIS_NOT_TESTED")
REQUIRED_ROW_IDS = ("CM.M13", "CM.M14", "CM.M15", "CM.M13_GR", "CM.M13_OPTIONAL_RC", "CM.M14_RA",
                    "CM.M15_RA", "CM.STACK_REGION", "CM.REGION_VALUE", "CM.OWNED_SHARED",
                    "CM.HANDLE_BORROW")
FORBIDDEN_WORDS = ("production-compatible", "selected", "recommended", "winner", "score", "rank")

NOT_CLAIMED = [
    "aggregate scoring or ranking of mechanisms or models",
    "benchmark or wall-clock performance",
    "compiler integration (HIR, semantic_gate, LayoutEngine)",
    "LLVM behavior or proof",
    "memory-model selection, ranking, or elimination",
    "native Logicodex execution",
    "production compatibility or qualification",
    "Stage B closure",
]


def live_f8_outcomes():
    """Outcome of every scenario in the live merged R3 F8 corpus (read-only)."""
    sys.path.insert(0, R3_DIR)
    try:
        import f8_boundaries
        return {s.id: s.fn()["outcome"] for s in f8_boundaries.scenarios()}
    finally:
        sys.path.remove(R3_DIR)
        for name in ("f8_boundaries", "scenario"):
            sys.modules.pop(name, None)


def build_report():
    rows = []
    for r in matrix.ROWS:
        row = {k: v for k, v in r.items() if k != "observed_scenarios"}
        row["observed_scenarios"] = [
            {"scenario": s, "outcome": matrix.OBSERVATIONS[s][0], "kind": matrix.OBSERVATIONS[s][1]}
            for s in r["observed_scenarios"]]
        row["observed_host_status"] = matrix.derive_status(r["observed_scenarios"])
        rows.append(row)
    rows.sort(key=lambda x: x["id"])
    return {
        "artifact": "R4_COMPATIBILITY_MATRIX",
        "evidence_class": "D9_RESEARCH_EVIDENCE",
        "execution": "NOT_NATIVE_LOGICODEX_EXECUTION",
        "baseline": "e6976ec7ecd2169d059771a8390a96ee27c69c39",
        "dimensions": semantics.DIMENSIONS,
        "mechanisms": semantics.MECHANISMS,
        "not_claimed": sorted(NOT_CLAIMED),
        "rows": rows,
        "status_counts": _counts(rows),
    }


def _counts(rows):
    out = {}
    for r in rows:
        out[r["observed_host_status"]] = out.get(r["observed_host_status"], 0) + 1
    return dict(sorted(out.items()))


def validate(report, live=None):
    """Return a sorted list of problem strings (empty means valid)."""
    errs = []
    live = live_f8_outcomes() if live is None else live
    ids = [r.get("id") for r in report["rows"]]
    for i in sorted({x for x in ids if ids.count(x) > 1}):
        errs.append("duplicate row id: %s" % i)
    for i in REQUIRED_ROW_IDS:
        if i not in ids:
            errs.append("missing required row: %s" % i)
    for r in report["rows"]:
        rid = r.get("id")
        for f in REQUIRED_FIELDS:
            if f not in r or r[f] in (None, ""):
                if not (f == "evidence_source" and f in r):  # empty list allowed when untested
                    errs.append("%s: missing field %s" % (rid, f))
        if r.get("observed_host_status") not in ALLOWED_STATUS:
            errs.append("%s: bad status %r" % (rid, r.get("observed_host_status")))
        for m in r.get("mechanisms", []):
            if m not in report["mechanisms"]:
                errs.append("%s: unknown mechanism %s" % (rid, m))
        for d in r.get("semantic_contract", []):
            if d not in report["dimensions"]:
                errs.append("%s: unknown dimension %s" % (rid, d))
        obs = r.get("observed_scenarios", [])
        if (r.get("observed_host_status") == "HYPOTHESIS_NOT_TESTED") != (not obs):
            errs.append("%s: status inconsistent with observed scenarios" % rid)
        if r.get("native_status") != "NOT_NATIVE_LOGICODEX_EXECUTION":
            errs.append("%s: native_status must be NOT_NATIVE_LOGICODEX_EXECUTION" % rid)
        cited = [o.get("scenario") for o in obs]
        if all(s in matrix.OBSERVATIONS for s in cited):
            derived = matrix.derive_status(cited)
            if r.get("observed_host_status") != derived:
                errs.append("%s: observed_host_status %r != derived %r"
                            % (rid, r.get("observed_host_status"), derived))
        for o in obs:
            sid = o["scenario"]
            if o.get("kind") not in (matrix.ALLOWED, matrix.REJECTED):
                errs.append("%s: %s invalid observation kind %r" % (rid, sid, o.get("kind")))
            if sid not in live:
                errs.append("%s: scenario %s not in live F8 corpus" % (rid, sid))
            elif live[sid] != o["outcome"]:
                errs.append("%s: %s outcome %r != live %r" % (rid, sid, o["outcome"], live[sid]))
            rejected = o["outcome"].startswith("FAILED:") or "BLOCKED" in o["outcome"]
            if (o["kind"] == matrix.REJECTED) != rejected:
                errs.append("%s: %s kind disagrees with outcome" % (rid, sid))
        if obs and not r.get("evidence_source"):
            errs.append("%s: observed row lacks evidence_source" % rid)
        blob = json.dumps(r).lower()
        for w in FORBIDDEN_WORDS:
            if w in blob:
                errs.append("%s: forbidden word %r" % (rid, w))
        for rel in r.get("related_rows", []):
            if rel not in ids:
                errs.append("%s: unknown related row %s" % (rid, rel))
    return sorted(errs)


def dumps(report):
    return json.dumps(report, indent=2, sort_keys=True) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", help="also write JSON to this file")
    args = ap.parse_args(argv)
    first = dumps(build_report())
    errs = validate(json.loads(first))
    if first != dumps(build_report()):
        errs.append("rerun output differs")
    if json.dumps(json.loads(first), indent=2, sort_keys=True) + "\n" != first:
        errs.append("output is not key-sorted")
    sys.stdout.write(first)
    if args.out:
        with open(args.out, "w") as fh:
            fh.write(first)
    for e in errs:
        sys.stderr.write("ERROR: %s\n" % e)
    return 1 if errs else 0


if __name__ == "__main__":
    sys.exit(main())
