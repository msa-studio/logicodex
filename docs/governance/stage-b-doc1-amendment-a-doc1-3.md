# Logicodex Stage B — DOC-1 Owner Addendum (A-DOC1-3): hygiene self-test anchors

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed on the DOC-1 branch.
**Amends:** A-DOC1-2 §1.3 (file scope).

`scripts/dev/test_version_reference_hygiene.py` is added to the A-DOC1-2 §1.3 scope. It is the version-reference scanner's self-test: its mutation anchors copy the workflow lines that pin LLVM, so it must move with the pin.

Allowed change: replace old-pin strings and regexes with the new pin in the existing anchors only. No new test logic, no removed test case, no change to what each mutation asserts. The self-test case count stays the same, and every mutation still makes the scanner fail.

Evidence: `python3 -B scripts/dev/test_version_reference_hygiene.py` passes with the same case count as at `6d10a10`; record both counts in the PR body.
