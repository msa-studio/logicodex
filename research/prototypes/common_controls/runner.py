#!/usr/bin/env python3
"""Run the R2 common control corpus.

Usage: python3 runner.py [--out FILE]
Exit 0: every actual result equals its expectation and a repeat run is
byte-identical. Exit 1: unexpected result or nondeterminism.
HOST_REFERENCE_EXPERIMENT / TARGET_LAYOUT_TEST / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
import argparse
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import common_corpus  # noqa: E402
import failure  # noqa: E402

NOT_CLAIMED = [
    "actual 32-bit execution",
    "LLVM DataLayout agreement",
    "LayoutEngine behavior",
    "native Logicodex execution",
    "production qualification",
    "semantic_gate behavior",
]


def run_all(scenarios=None):
    scenarios = common_corpus.SCENARIOS if scenarios is None else scenarios
    results = []
    for sc in scenarios:
        for t in common_corpus.targets_for(sc):
            name = t.name if t else "TARGET_INDEPENDENT"
            actual = sc.fn(t)
            expected = sc.expected_for(name)
            results.append({
                "scenario": sc.id,
                "domain": sc.domain,
                "target": name,
                "evidence_class": sc.evidence_class(),
                "criteria": sorted(sc.criteria),
                "actual": actual,
                "expected": expected,
                "match": actual == expected,
            })
    results.sort(key=lambda r: (r["scenario"], r["target"]))
    mismatches = [r["scenario"] + "@" + r["target"] for r in results if not r["match"]]
    return {
        "harness": "R2_COMMON_CONTROLS",
        "execution": "NOT_NATIVE_LOGICODEX_EXECUTION",
        "evidence_classes": ["HOST_REFERENCE_EXPERIMENT", "TARGET_LAYOUT_TEST"],
        "layout_note": "TARGET_LAYOUT_TEST: synthetic descriptors, not target qualification",
        "failure_model": failure.STATUS,
        "open_decisions": {"OD-RFP-1": "UNRESOLVED"},
        "not_claimed": NOT_CLAIMED,
        "summary": {"total": len(results), "matched": len(results) - len(mismatches),
                    "mismatched": sorted(mismatches)},
        "results": results,
    }


def dumps(report):
    return json.dumps(report, indent=2, sort_keys=True) + "\n"


def main(argv=None, scenarios=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", help="also write JSON to this file")
    args = ap.parse_args(argv)
    ids = [s.id for s in (common_corpus.SCENARIOS if scenarios is None else scenarios)]
    if len(ids) != len(set(ids)):
        print("DUPLICATE SCENARIO IDS", file=sys.stderr)
        return 1
    first = dumps(run_all(scenarios))
    second = dumps(run_all(scenarios))
    sys.stdout.write(first)
    if args.out:
        with open(args.out, "w") as fh:
            fh.write(first)
    rc = 0
    if first != second:
        print("NONDETERMINISM: repeat run differs", file=sys.stderr)
        rc = 1
    if json.loads(first)["summary"]["mismatched"]:
        print("UNEXPECTED RESULTS: see summary.mismatched", file=sys.stderr)
        rc = 1
    return rc


if __name__ == "__main__":
    sys.exit(main())
