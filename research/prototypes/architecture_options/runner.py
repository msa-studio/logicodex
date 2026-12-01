#!/usr/bin/env python3
"""Build and validate the R6 architecture options and owner decision package.

Usage: python3 runner.py [--out FILE]
Exit 0: schema valid, option ids exactly A-F, required decision ids present, no
forbidden ranking/recommendation/selection keys, evidence paths exist, output is
key-sorted JSON, and a rerun is byte-identical. Exit 1 otherwise.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import package  # noqa: E402


def main(argv=None):
    ap = argparse.ArgumentParser(description="Build and validate the R6 architecture options package.")
    ap.add_argument("--out", help="also write JSON to this file")
    args = ap.parse_args(argv)
    first = package.build()
    text = package.dumps(first)
    problems = package.validate(first)
    if json.loads(text) != first or package.dumps(json.loads(text)) != text:
        problems.append("output is not deterministic key-sorted JSON")
    if package.dumps(package.build()) != text:
        problems.append("rerun differs")
    if args.out:
        with open(args.out, "w", encoding="utf-8") as fh:
            fh.write(text)
    sys.stdout.write(text)
    for pr in problems:
        sys.stderr.write("FAIL: %s\n" % pr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
