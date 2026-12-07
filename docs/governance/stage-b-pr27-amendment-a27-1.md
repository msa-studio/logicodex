# Logicodex Stage B — PR-27 Owner Amendment (A27-1): native evidence M13 vs M00

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-pr27-amendment-a27-1.md`.
**Authority:** R2 §5 PR-27 card; AUD-4 §5 (AUD4-05/06); entry gate PR-26b-2 merged (MET). `origin/main = 6854930`.

## 1. Scope (research files only)

Output goes under `research/prototypes/native_evidence/`. It extends the R7 plan in `research/prototypes/native_evidence_plan/` and NQ-01..NQ-10. There are **no** changes to `src/**`, `tests/**`, `lib/**`, `examples/**`, `fuzz/**` or `.github/**`.

Measurements (card items plus the AUD-4 additions):

1. q per memory PR.
2. Metadata bytes per `STR[N]` and per struct/`Option` containing inline text, at 32-bit (wasm) and 64-bit.
3. Runtime checks per operation, counted from IR.
4. `.text` delta against `f89a066`.
5. C0 acceptance and false rejections.
6. NQ-01..NQ-10 status, each one PASS, FAIL or NOT_TESTED with a reason.
7. **Execute freestanding objects** for runtime IDs 1001–1005.
8. Differential arithmetic against a Rust reference, bit-exact, for integers (every width) and F32/F64.
9. Stack frame sizes, bytes copied per move, and peak RSS.
10. **AUD4-05:** F32/F64 bit-carrying instruction cost per op (`+`, compare, load/store) from IR.
11. **AUD4-06:** bytes copied per by-value array call and return (LG-001), and frame size for `[I64; 64]` and `[I8; 300]` parameters on hosted and freestanding. Flag any frame over 4 KiB as a freestanding risk; measure only.
12. Three deterministic reruns, each with identical results. Record anything that varies, with its diagnosis.

## 2. Methods the owner fixes now

- **`f89a066` baseline:** build it in a separate worktree with the **approved** toolchain only. If it does not build, record item 4 as NOT_TESTED with the exact error and continue. Do not change the toolchain, and do not patch the old commit.
- **Freestanding execution (item 7):** link each freestanding object with a minimal test-only `_start` stub written in the research folder, which calls the entry and exits with the trap or exit status, and run it on the Linux x86_64 host. Record the observed status for each runtime ID against the D1 contract (trap). If the host cannot run it, mark NOT_TESTED with the reason. Do not use QEMU or new tooling without an owner decision.
- **Reference implementations** live in the research folder (a Rust script or `python3`). No new dependencies.

## 3. Deliverables

- A `README.md` with method, commands and results tables.
- `results.json` (machine-readable, one object per measurement, including the SHA and target).
- A `runner` script that reproduces every number.
- A PR body summary, with every NOT_TESTED item and its reason.

## 4. Stop conditions

1. A differential arithmetic mismatch, or a runtime-ID mismatch against D1. **That is a compiler defect:** report it with a reproducer, and do not fix it here.
2. Any measurement needs a change outside `research/prototypes/native_evidence/`.
