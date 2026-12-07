# Logicodex — TEST-1 Owner Addendum (A-TEST1-2): accept Phase 1 below threshold

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed on the TEST-1 branch.
**Amends:** A-TEST1-1 §7 stop condition 4, for Phase 1 only.

Phase 1 measured 844.15 s → 787.25 s (6.74%) with `enumerated_test_entries` unchanged (1404) and every gate rc=0. The 20% guard was meant to prevent low-value work. The work is complete, it loses no coverage, it removes duplicated steps, and it parallelises the release build in CI. The owner-perceived "~30 min" was mostly R6 (a standalone `cargo test` after integrity), which the `AGENTS.md` process note removes. Phase 1 is accepted. Phase 2 and TEST-2 follow the plan below.

Next steps (not authorized here; each needs its own record):
- **TEST-2 (after PR-26b-4 merges):** fold `no_unknown_after_gate` into the B-Q1 corpus pass, so each unit/target is enumerated and checked once; profile `nr3_language_catalog` and `nr3_enforcement` for per-key process spawning and batch it. Every `#[test]` still runs once; no assertion weakened; entry count unchanged or explained.
- **Phase 2 Option A (window after PR-29 or Stage B closure):** consolidate integration test binaries to cut repeated LLVM links.
   Commit message: docs(governance): A-TEST1-2 accept TEST-1 Phase 1 below threshold (owner decision)
