# Logicodex Stage B — Amendment A23-4: PR-23 post-implementation repairs

**Date:** 2026-12-04
**Repository:** `msa-studio/logicodex`
**Candidate:** `feat/stage-b-pr23-native-test-framework-20261204`
**Status:** OWNER DECISION.

## P1 — reserved prefix clarification

The reserved prefix is `__ldx_` (double underscore). The A23-3 text `ldx_test_1` lost its leading underscores through Markdown bold rendering.

- Keep the existing `__ldx_` rule.
- Keep/add the rejection tests for `__ldx_test_1()` and `let __ldx_test_1`.
- Do not add a separate `ldx_` rule.

## A1 — restore NR-2 anchor structure

- Restore the original function structure and names.
- Remove `lower_module_inner` and `v130_validate_file_lowered` if they exist only to preserve line numbers.
- Refresh `line` fields mechanically.
- Add only the 10 new TF-1 sites.
- Include a before/after comparison proving `anchor identity`, `class`, `key`, and `site text` are unchanged for every existing entry.

## M1 with flag — Malay review

- A draft PR is allowed while `dict/lang/ms.review.json` remains unchanged.
- Draft PR title must begin with `[MALAY-REVIEW PENDING]`.
- PR body must contain the full `MALAY-REVIEW` table.
- The PR is not mergeable until the owner approves the table and `docs/governance/reviews/pr-23-malay-review.md` is committed.
- Apply owner corrections verbatim if supplied.

## Output contract

In `logicodex test`:

- suppress the per-artifact `Native executable written to ...` line;
- CLI-only change in `src/main.rs`;
- output exactly one `PASS`/`FAIL` line per test and one summary line;
- tests assert the exact output.

All previous A23-1/A23-2/A23-3 protected boundaries remain active.
