# Owner decision — compile-time gate applied by practicality (MOD-D1 to MOD-D3)

**Decision ID:** `OD-MOD-BC-PERF-PRACTICAL-01` (amends `OD-MOD-BC-D-CAP-01` §3)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-perf-practical-20261221.md`, in the next MOD-BC PR that is open or starting when you receive it (MOD-D3 if still open, otherwise MOD-13).

---

## 1. Owner direction

The card's "corpus compile time within 2%" is applied **according to practicality**. It is evidence for the owner's judgement, not an automatic stop. Equivalence zero-diff stays the hard proof that nothing is compromised; this decision does not change that.

## 2. How to apply it (MOD-D3, and any remaining decomposition)

1. **Measure when it is practical.** Run `scripts/dev/mod_bc_baseline.sh perf` (read-only) on the PR base and on the PR HEAD, on the same machine and profile, at least 5 samples each. Do not touch the baseline `perf.json`.
2. **Compute two figures:**
   - Δ = (median HEAD − median base) / median base;
   - the **noise band** N = (max − min) / median of the base samples.
3. **Outcome:**
   - **Δ ≤ max(2%, N): pass.** Record the numbers in the PR body.
   - **Δ > max(2%, N): continue to review and PR as normal**, but list it in the PR body under "owner attention: compile time", with the numbers. The owner decides at merge. It is not a stop.
4. **When measuring is not practical,** for example because the machine is shared or busy, a run would take too long, or the harness perf lane is unavailable: do not measure. Write "compile-time not measured: <reason>" in the PR body.

## 3. MOD-D1 and MOD-D2 (merged)

No retroactive measurement is required. If the MOD-D2 PR body (#224) has no compile-time numbers, nothing further is needed. The request in `OD-MOD-BC-D-CAP-01` §3 item 4 is withdrawn.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
