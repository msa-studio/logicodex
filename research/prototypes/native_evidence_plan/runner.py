#!/usr/bin/env python3
"""Build and validate the R7 native-evidence qualification plan.

Usage: python3 runner.py [--out FILE]
Exit 0: lane ids exact, statuses in vocabulary, no PASS claims, gate mappings
exact, source paths exist, output is key-sorted JSON, rerun is byte-identical.
Exit 1 otherwise. Planning artifact only: executes no native code.
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import plan  # noqa: E402


def main(argv=None):
    ap = argparse.ArgumentParser(description="Build and validate the R7 native-evidence plan.")
    ap.add_argument("--out", help="also write JSON to this file")
    args = ap.parse_args(argv)
    first = plan.build()
    text = plan.dumps(first)
    problems = plan.validate(first)
    if json.loads(text) != first or plan.dumps(json.loads(text)) != text:
        problems.append("output is not deterministic key-sorted JSON")
    if plan.dumps(plan.build()) != text:
        problems.append("rerun differs")
    if args.out:
        os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
        with open(args.out, "w", encoding="utf-8") as fh:
            fh.write(text)
    else:
        sys.stdout.write(text)
    for pr in problems:
        sys.stderr.write("FAIL: %s\n" % pr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
