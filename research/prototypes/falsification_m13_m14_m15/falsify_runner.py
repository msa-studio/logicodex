#!/usr/bin/env python3
"""Run the R3 falsification experiments (F1, F2, F3, F5, F6, F8).

Usage: python3 falsify_runner.py [--out FILE]
Exit 0: every actual result equals its literal expectation, scenario ids are
unique, every experiment has scenarios, and a repeat run is byte-identical.
Exit 1: unexpected result, duplicate id, empty experiment, or nondeterminism.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
import argparse
import collections
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import f1_mvs_copy  # noqa: E402
import f2_affine  # noqa: E402
import f3_refs  # noqa: E402
import f5_generations  # noqa: E402
import f6_refcount  # noqa: E402
import f8_boundaries  # noqa: E402
from scenario import EVIDENCE_CLASSES  # noqa: E402

MODULES = (f1_mvs_copy, f2_affine, f3_refs, f5_generations, f6_refcount, f8_boundaries)
EXPERIMENTS = ("F1", "F2", "F3", "F5", "F6", "F8")

NOT_CLAIMED = [
    "benchmark or wall-clock performance",
    "compiler integration (HIR, semantic_gate, LayoutEngine)",
    "LLVM behavior or proof",
    "memory-model selection, ranking, or elimination",
    "native Logicodex execution",
    "production qualification",
    "Stage B closure",
]

# Host-simulation findings only. Vocabulary: FALSIFIED_FOR_PATTERN,
# LIMITATION_DEMONSTRATED, NOT_FALSIFIED_WITHIN_BOUNDS, BOUNDARY_COSTS_RECORDED.
FALSIFICATION_STATUS = {
    "F1": {"status": "LIMITATION_DEMONSTRATED",
           "finding": "naive copy cost is n*k elements; move, destination-style and elision "
                      "remove copies only while the source is dead at each boundary"},
    "F2": {"status": "LIMITATION_DEMONSTRATED",
           "finding": "two-state collapse of {owned,moved} diverges from the three-state domain "
                      "on branch joins and loops (use acceptance or drop obligation)",
           "label": "HOST_MODEL_NOT_COMPILER_PROOF"},
    "F3": {"status": "FALSIFIED_FOR_PATTERN",
           "finding": "second-class rule has no accepted-unsafe case here but rejects safe "
                      "stored/returned references and, if whole-place, disjoint fields"},
    "F5": {"status": "FALSIFIED_FOR_PATTERN",
           "finding": "naive wraparound admits a stale handle; retirement admitted none within "
                      "the stated exhaustive bounds, at the cost of permanent slot loss"},
    "F6": {"status": "LIMITATION_DEMONSTRATED",
           "finding": "cycles leak without a safety violation; a missing counted retain frees "
                      "early undetected by the counter; wrapping counters are unsafe"},
    "F8": {"status": "BOUNDARY_COSTS_RECORDED",
           "finding": "each boundary has a distinct copy/move/failure outcome and several "
                      "depend on profile-provided storage"},
}

NOT_TESTED = [
    "concurrency, atomics, and thread-safety",
    "real counter, generation, and handle widths and layouts",
    "layout of handles, headers, or regions via LayoutEngine",
    "generics, strings, arrays, and bounds interaction",
    "real optimizer copy elision or LLVM memcpy behavior",
    "weak references or cycle collection",
    "interprocedural affine analysis and closures",
]


def all_scenarios():
    return [s for m in MODULES for s in m.scenarios()]


def run_all(scenarios=None):
    scenarios = all_scenarios() if scenarios is None else scenarios
    results = []
    for sc in scenarios:
        actual = sc.fn()
        results.append({
            "scenario": sc.id,
            "experiment": sc.experiment,
            "evidence_class": list(EVIDENCE_CLASSES),
            "criteria": sorted(sc.criteria),
            "outcome": actual["outcome"],
            "actual": actual,
            "expected": sc.expected,
            "match": actual == sc.expected,
        })
    results.sort(key=lambda r: r["scenario"])
    mismatches = [r["scenario"] for r in results if not r["match"]]
    per_exp = collections.Counter(r["experiment"] for r in results)
    outcomes = {e: dict(sorted(collections.Counter(
        r["outcome"] for r in results if r["experiment"] == e).items())) for e in EXPERIMENTS}
    return {
        "harness": "R3_FALSIFICATION_M13_M14_M15",
        "evidence_classes": list(EVIDENCE_CLASSES),
        "execution": "NOT_NATIVE_LOGICODEX_EXECUTION",
        "not_claimed": sorted(NOT_CLAIMED),
        "not_tested": sorted(NOT_TESTED),
        "falsification_status": FALSIFICATION_STATUS,
        "scenario_counts": {"total": len(results),
                            "by_experiment": {e: per_exp.get(e, 0) for e in EXPERIMENTS}},
        "outcome_classifications": outcomes,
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
    scs = all_scenarios() if scenarios is None else scenarios
    ids = [s.id for s in scs]
    if len(ids) != len(set(ids)):
        print("DUPLICATE SCENARIO IDS", file=sys.stderr)
        return 1
    first = dumps(run_all(scs))
    second = dumps(run_all(all_scenarios() if scenarios is None else scenarios))
    sys.stdout.write(first)
    if args.out:
        with open(args.out, "w") as fh:
            fh.write(first)
    rc = 0
    if first != second:
        print("NONDETERMINISM: repeat run differs", file=sys.stderr)
        rc = 1
    report = json.loads(first)
    if report["summary"]["mismatched"]:
        print("UNEXPECTED RESULTS: see summary.mismatched", file=sys.stderr)
        rc = 1
    empty = [e for e, n in report["scenario_counts"]["by_experiment"].items() if n == 0]
    if empty:
        print("EMPTY EXPERIMENTS: " + ",".join(empty), file=sys.stderr)
        rc = 1
    return rc


if __name__ == "__main__":
    sys.exit(main())
