#!/usr/bin/env python3
"""Decide the Gatekeeper PR size result (A24-1 D24-8.3).

Inputs are plain data: the base ref, `git diff --numstat -z` output, the PR
label names (one per line) and the limit. Nothing here is interpolated into a
shell script, so label text cannot inject or break anything.

Exclusions are matched on the path column only:
  whole name  Cargo.lock, any file named *.lock
  suffix      .snap .bin .wasm .so .dylib .dll
  prefix      target/ vendor/ .git/ .github/workflows/

Results: PASS, LARGE_WITH_EXCEPTION, FAIL, SKIP.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

EXCLUDED_SUFFIXES = (".snap", ".bin", ".wasm", ".so", ".dylib", ".dll")
EXCLUDED_PREFIXES = ("target/", "vendor/", ".git/", ".github/workflows/")
SIZE_EXCEPTION_LABEL = "size-exception"
MAIN_BRANCHES = ("main", "master")


def is_excluded(path: str) -> bool:
    name = path.rsplit("/", 1)[-1]
    if name == "Cargo.lock" or name.endswith(".lock"):
        return True
    if path.endswith(EXCLUDED_SUFFIXES):
        return True
    return path.startswith(EXCLUDED_PREFIXES)


def parse_numstat(data: bytes) -> list[tuple[int, int, str]]:
    """Parse `git diff --numstat -z`; renames use the new path."""
    entries = []
    fields = data.decode("utf-8", errors="surrogateescape").split("\0")
    i = 0
    while i < len(fields):
        record = fields[i]
        i += 1
        if not record:
            continue
        added, deleted, path = record.split("\t", 2)
        if path == "":  # rename/copy: next two NUL fields are old and new path
            path = fields[i + 1]
            i += 2
        # Binary files report `-` for both counts.
        entries.append(
            (
                0 if added == "-" else int(added),
                0 if deleted == "-" else int(deleted),
                path,
            )
        )
    return entries


def counted_total(entries: list[tuple[int, int, str]]) -> int:
    return sum(a + d for a, d, path in entries if not is_excluded(path))


def evaluate(
    base_ref: str, numstat: bytes, labels: list[str], limit: int
) -> tuple[str, int]:
    if base_ref and base_ref not in MAIN_BRANCHES:
        return "SKIP", 0
    total = counted_total(parse_numstat(numstat))
    if total <= limit:
        return "PASS", total
    if SIZE_EXCEPTION_LABEL in labels:
        return "LARGE_WITH_EXCEPTION", total
    return "FAIL", total


def self_test() -> None:
    def ns(*rows: tuple[str, str, str]) -> bytes:
        return "".join(f"{a}\t{d}\t{p}\0" for a, d, p in rows).encode()

    def run(rows, labels=(), base="main", limit=500):
        return evaluate(base, ns(*rows), list(labels), limit)

    assert run([("900", "100", ".github/workflows/ci.yml")]) == ("PASS", 0)
    assert run([("900", "100", "Cargo.lock"), ("600", "0", "fuzz/Cargo.lock")]) == ("PASS", 0)
    assert run([("300", "0", "src/x.so_helper.rs")])[1] == 300, "so_helper.rs is counted"
    assert run([("300", "0", "docs/a.lock.md")])[1] == 300, "a.lock.md is counted"
    assert run([("300", "0", "src/lib.so"), ("1", "1", "a/b.snap")])[1] == 0
    assert run([("300", "0", "target/x.rs"), ("1", "0", "vendor/y.rs")])[1] == 0
    assert run([("300", "0", "x/.github/workflows/y.yml")])[1] == 300, "prefix only"
    assert run([("400", "101", "src/a.rs")]) == ("FAIL", 501)
    assert run([("400", "100", "src/a.rs")]) == ("PASS", 500)
    assert run([("400", "101", "src/a.rs")], ["size-exception"]) == (
        "LARGE_WITH_EXCEPTION",
        501,
    )
    hostile = ["x'; $(touch /tmp/pwned) `id`", "multi\nline", "size-exception-not"]
    assert run([("600", "0", "src/a.rs")], hostile)[0] == "FAIL"
    assert run([("600", "0", "src/a.rs")], hostile + ["size-exception"])[0] == (
        "LARGE_WITH_EXCEPTION"
    )
    assert run([("600", "0", "src/a.rs")], base="feature/x") == ("SKIP", 0)
    assert run([("600", "0", "src/a.rs")], base="") [0] == "FAIL"
    rename = b"10\t5\t\0old/name.rs\0new/name.rs\0" + b"3\t0\tsrc/b.rs\0"
    assert evaluate("main", rename, [], 500) == ("PASS", 18)
    rename_lock = b"0\t0\t\0a.lock\0b.lock\0"
    assert evaluate("main", rename_lock, [], 500) == ("PASS", 0)
    binary = ns(("-", "-", "assets/logo.png"), ("7", "0", "src/c.rs"))
    assert evaluate("main", binary, [], 500) == ("PASS", 7)
    assert evaluate("main", b"", [], 500) == ("PASS", 0)
    assert parse_numstat(ns(("1", "2", "path with space.rs"))) == [(1, 2, "path with space.rs")]
    print("evaluate_size_gate self-test: PASS")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--base-ref", default="")
    parser.add_argument("--numstat-file", type=Path)
    parser.add_argument("--labels-file", type=Path)
    parser.add_argument("--limit", type=int, default=500)
    parser.add_argument("--github-output", type=Path)
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if args.numstat_file is None or args.labels_file is None:
        parser.error("--numstat-file and --labels-file are required")
    labels = args.labels_file.read_text("utf-8").splitlines()
    result, total = evaluate(
        args.base_ref, args.numstat_file.read_bytes(), labels, args.limit
    )
    print(f"size_gate result={result} total_lines={total} limit={args.limit}")
    if args.github_output:
        with args.github_output.open("a", encoding="utf-8") as out:
            out.write(f"result={result}\ntotal_lines={total}\nsize_limit={args.limit}\n")
    return 1 if result == "FAIL" else 0


if __name__ == "__main__":
    sys.exit(main())
