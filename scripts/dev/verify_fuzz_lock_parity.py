#!/usr/bin/env python3
"""Check that fuzz/Cargo.lock agrees with the root Cargo.lock.

Every package present in both lockfiles must have the same version and
checksum set (D24 section 7), including no extra versions on either side.
Packages only in fuzz/Cargo.lock (libfuzzer-sys, arbitrary, ...) or only in
the root lock are allowed; the root lock is never changed.
"""

from __future__ import annotations

import argparse
import sys
import tomllib
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]


def packages(text: str) -> dict[str, set[tuple[str, str | None]]]:
    found: dict[str, set[tuple[str, str | None]]] = {}
    for package in tomllib.loads(text).get("package", []):
        found.setdefault(package["name"], set()).add(
            (package["version"], package.get("checksum"))
        )
    return found


def mismatches(root: str, fuzz: str) -> list[str]:
    root_packages = packages(root)
    fuzz_packages = packages(fuzz)
    problems = []
    for name in sorted(root_packages.keys() & fuzz_packages.keys()):
        # The version/checksum sets of a shared name must be identical; an
        # extra or missing version on either side is a mismatch.
        if root_packages[name] != fuzz_packages[name]:
            problems.append(
                f"{name}: root {sorted(map(str, root_packages[name]))} "
                f"!= fuzz {sorted(map(str, fuzz_packages[name]))}"
            )
    return problems


def self_test() -> None:
    def lock(*entries: tuple[str, str, str | None]) -> str:
        out = []
        for name, version, checksum in entries:
            out.append(f'[[package]]\nname = "{name}"\nversion = "{version}"\n')
            if checksum:
                out.append(f'checksum = "{checksum}"\n')
            out.append("\n")
        return "".join(out)

    base = lock(("a", "1.0.0", "aa"), ("b", "2.0.0", "bb"), ("logicodex", "0.1.0", None))
    assert mismatches(base, base) == []
    extra = base + lock(("libfuzzer-sys", "0.4.13", "ff"))
    assert mismatches(base, extra) == [], "fuzz-only packages are allowed"
    drift = lock(("a", "1.0.1", "aa"), ("b", "2.0.0", "bb"), ("logicodex", "0.1.0", None))
    assert len(mismatches(base, drift)) == 1, "version drift is rejected"
    bad_sum = lock(("a", "1.0.0", "zz"), ("b", "2.0.0", "bb"), ("logicodex", "0.1.0", None))
    assert len(mismatches(base, bad_sum)) == 1, "checksum drift is rejected"
    missing = lock(("a", "1.0.0", "aa"), ("logicodex", "0.1.0", None))
    assert mismatches(base, missing) == [], "root-only packages are allowed"
    extra_version = base + lock(("a", "1.1.0", "a2"))
    assert len(mismatches(base, extra_version)) == 1, (
        "an extra fuzz version of a shared package name is rejected"
    )
    print("verify_fuzz_lock_parity self-test: PASS")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--root", type=Path, default=REPO_ROOT / "Cargo.lock")
    parser.add_argument("--fuzz", type=Path, default=REPO_ROOT / "fuzz" / "Cargo.lock")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    problems = mismatches(args.root.read_text("utf-8"), args.fuzz.read_text("utf-8"))
    for problem in problems:
        print(f"ERROR: lock parity: {problem}", file=sys.stderr)
    if problems:
        return 1
    print("fuzz lock parity: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
