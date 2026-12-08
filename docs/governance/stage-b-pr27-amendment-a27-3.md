# Logicodex Stage B — PR-27 Owner Amendment (A27-3): evidence re-run on the pinned toolchain

**Date:** 2026-12-08
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as the first commit on the PR-27c branch.
**Base:** `origin/main = 13e9b39`. TC-2 (#187) pinned the Linux LLVM by SHA-256; the PR-27 results (#186) were produced earlier, on a branch snapshot (R-TC-2).

## 1. Re-run

Run `research/prototypes/m13_slice_evidence/` end to end on the pinned toolchain (`install_llvm_pinned.sh`, release recorded in `toolchain/llvm.lock.json`), with 3 deterministic reruns, at the PR-27c base SHA. Update `results.json` and the README results section.

- Record the toolchain manifest SHA-256 and the compiler build SHA in every result.
- Show a before/after comparison table against #186. Each changed value gets a diagnosis.
- A **differential arithmetic mismatch** or a **D1 contract mismatch** is a stop.

## 2. Freestanding runtime-ID aggregate: decision

D1 defines the freestanding failure action as `llvm.trap`, which carries **no runtime ID by design**. The #186 evidence shows that each of the fixtures 1001–1005 traps (`SIGILL` / `ud2`, 3/3 reruns) and that `pass_freestanding` exits normally.

**The aggregate becomes PASS against D1** when both of the following hold:

1. **Execution:** each fixture traps, which is already shown.
2. **Static attribution:** for each fixture, the emitted IR or object shows the trap reached from the guard for **its** failure kind (index bounds, text capacity, text range, scalar boundary, invalid byte). Record the guard or block name or label per fixture.

Runtime-ID **distinguishability** on freestanding is **not** a Stage B requirement. It is recorded as an observation (`OBS-FS-ID-1`) and is not a gap.

## 3. Remaining items

Every NOT_YET_VERIFIED item must end as MEASURED, PASS, or NOT_TESTED with the exact reason. No item may remain "NOT_YET_VERIFIED" without one. This includes the `f89a066` `.text` delta: if the old commit does not build on the pinned toolchain, record NOT_TESTED with the error.

## 4. Scope

`research/prototypes/m13_slice_evidence/**`, this record and `CHANGELOG.md`.
