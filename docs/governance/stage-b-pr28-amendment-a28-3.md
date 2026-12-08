# Logicodex Stage B — PR-28 Owner Amendment (A28-3): PR-28c completes A28-2 §4–§5

**Date:** 2026-12-08
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as the first commit on the PR-28c branch.
**Base:** `origin/main = 13e9b39` (PR-28b #188 merged A28-2 §1–§3)

1. **Split recorded.** PR #188 delivered A28-2 §1 (IO-8), §2 (IO-9 `file_read_at` / `fail_baca_pada`) and §3 (EXIT-1 streaming). The split had no owner record; this record provides it. A28-2 §4 and §5 move to **PR-28c**, with their text unchanged.
2. **PR-28c scope** (A28-2 §4–§5, verbatim requirements):
   - `tests/stage_b_integration.rs`: ≥12 programs, each combining ≥2 areas, covering every area listed in A28-2 §4, with ≥4 in Malay spelling, golden stdout and exit codes; all added to the B-Q1 corpus walk, with updated counts listed;
   - F-ENTRY-001 `cli.compile_no_entry_point` (A28-2 §5, Start Package §5.3 text);
   - the `hello_native.ldx` rewrite (OD-1.1; no new language feature).
3. **Evidence host:** LLVM installed only through `scripts/dev/install_llvm_pinned.sh` (A-TC2-1).
4. **File scope and stop conditions:** A28-2 §6–§7, except that IO-8/IO-9/EXIT-1 files may change only if an integration program reveals a defect. In that case **stop and report**; do not fix in PR-28c.
5. PR-28 is complete only when PR-28c merges. CHANGELOG: "PR-28 complete (28a + 28b + 28c)".
