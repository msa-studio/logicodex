#!/usr/bin/env python3
"""Run the M13/M14/M15 host reference comparison.

Usage: python3 run_comparison.py [--out FILE]
Exit 0: every result matches corpus expectations and a repeat run is identical.
Exit 1: unexpected result difference or nondeterminism.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from mmproto.runner import dumps, run_all  # noqa: E402


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", help="also write JSON to this file")
    args = ap.parse_args(argv)
    report = run_all()
    first = dumps(report)
    second = dumps(run_all())
    sys.stdout.write(first)
    if args.out:
        with open(args.out, "w") as fh:
            fh.write(first)
    if first != second:
        print("NONDETERMINISM: repeat run differs", file=sys.stderr)
        return 1
    if report["summary"]["unexpected_count"]:
        print(f"UNEXPECTED: {report['summary']['unexpected_count']} result(s) differ from expectations",
              file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
