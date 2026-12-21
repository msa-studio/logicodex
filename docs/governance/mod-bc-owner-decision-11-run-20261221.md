# Owner decision — MOD-11: run ends with `wire:` then `facade:`

**Decision ID:** `OD-MOD-BC-11-RUN-01` (applies `OD-MOD-BC-08B-DIVIDERS-02` §3)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-11 wire/facade sequencing conflict"
**Branch checkpoint:** `76c8c29` (base `78d17db`)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-11-run-20261221.md`, the next commit on the MOD-11 branch.

---

## 1. Finding

The sequence you need is already authorized. `OD-MOD-BC-08B-DIVIDERS-02` §3, condition 3, says a non-compiling run ends with:

> a `wire:` commit, **or a short sequence of `wire:` then `facade:` commits, after which the tree compiles.**

So the build may resume after the façade commit or commits. It does not have to resume after `wire:`. "The wire run ends compiling" in `OD-MOD-BC-08B-REACH-01` describes the usual case, where no outside consumer needs a re-export. It is not a separate rule.

## 2. Decision: Choice B, as already permitted

1. **`wire:`** — non-`pub` wiring only. Run `--wiring --surface-base 78d17db`, which must PASS. This commit may fail `cargo check`.
2. **`facade:`** — one or more commits, `--facade --surface-base 78d17db`, each of which must PASS:
   - `pub use memory::{MemoryIntegrityPlan, PhysicalMemoryAccessPlan};`
   - `pub use failure::{index_oob_emergency_record, runtime_emergency_record};`

   If `wire:` added a private `use failure::…` or `use memory::…` of any of these names, apply the two-commit rule (`OD-MOD-BC-10-FACADE-01` §3): replacement first, then additions. The tree compiles after the last façade commit.

**Evidence in the PR body:**

- the run range, from the first `move:` to the last `facade:`;
- `cargo check` output at the `wire:` commit. Every error must be an unresolved import or path for these four names; list them, from `src/driver.rs` and the test targets. Any other error is a stop.
- `cargo check`, `cargo test --no-run` and `cargo test --lib codegen` passing at the last façade commit.

**Rejected:**

- **Choice A:** a combined commit can pass neither `--wiring` nor `--facade`, so it would have no mechanical gate.
- **Choice C:** duplicate definitions are not a move.

## 3. Then

Continue with `fmt:` (only if needed), the reader retargets, and the classification repin, under the standing rules. Then the acceptance of `OD-MOD-BC-11-MANIFEST-01` §6. Your 340-line coordinator is within the 360 cap; re-check it on the final HEAD. External review, push, PR titled `MOD-11: …`. No merge.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
