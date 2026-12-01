#!/usr/bin/env python3
"""Build and validate the R8 native-evidence readiness audit.

Usage: python3 -B runner.py [--out FILE]
Static source audit only: reads source text, executes nothing native.
Exit 0: lanes/statuses exact, anchors resolve, no executable unverified flags, no
forbidden keys, output is key-sorted JSON and rerun-identical. Exit 1 otherwise.
"""
import argparse
import json
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import audit  # noqa: E402


def main(argv=None):
    ap = argparse.ArgumentParser(description="Build and validate the R8 readiness audit.")
    ap.add_argument("--out", help="also write JSON to this file")
    args = ap.parse_args(argv)
    first = audit.build()
    text = audit.dumps(first)
    problems = audit.validate(first)
    if json.loads(text) != first or audit.dumps(json.loads(text)) != text:
        problems.append("output is not deterministic key-sorted JSON")
    if audit.dumps(audit.build()) != text:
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
