# Stage B D2 Foundation Fix Plan

Status: OWNER-AUTHORIZED BOUNDED IMPLEMENTATION

## Baseline

- Repository: `msa-studio/logicodex`
- Base: `c31d2aa545e7f6b63b4bbd16533fd88a800af16`
- Governing acceptance: `docs/governance/stage-b-memory-owner-decisions-d1-d3.json`
- Scope: model-independent foundation corrections only.

## Authorized changes

1. **F-LO-001 — target propagation**
   - Make `LayoutEngine::new` retain the supplied `TargetLayout`.
   - Add tests for native, custom pointer-size and explicitly defined 32-bit layout cases.
   - Do not claim LLVM DataLayout parity until the oracle is explicit and tested.

2. **F-LO-002 — checked layout arithmetic**
   - Replace saturating/unchecked size and alignment arithmetic with checked operations.
   - Cover `src/layout.rs` array multiplication, alignment addition and field offset/size accumulation.
   - Cover the parallel array-size multiplication in `src/types.rs` or record an explicit bounded exclusion with evidence.
   - Overflow must produce a structured compile-time failure; no wrap, saturation or panic is accepted.

3. **F-ARR-001a — compile-time constant bounds**
   - Reject constant indices outside `[0, len)` on the active `semantic_gate` path.
   - Define negative, equal-to-length, in-range and unary/folded constant cases.
   - Prove unknown-type paths cannot reach codegen.

4. **F-ARR-001b — dynamic bounds**
   - Guard both index load and index store before `inbounds` GEP.
   - Use an unsigned comparison so negative i64 indices fail.
   - Apply the accepted D1 policy: freestanding trap; hosted Linux x86_64 fixed emergency record attempt then status 70. Other target mechanisms remain explicitly unimplemented until target policy exists.
   - Allocate/reserve one stable runtime diagnostic identity for index-out-of-bounds before claiming the path complete.

## Required tests

- Layout target propagation at native, custom pointer-size and explicit 32-bit oracle.
- Array size and alignment overflow boundaries, including `types.rs` parallel path.
- Constant index: negative, equal-to-length, in-range, unary/folded form.
- Dynamic index load and store: in-range, negative and out-of-range.
- IR/codegen guard dominance: no fixed-array `inbounds` GEP may be reachable without the bounds guard.
- Stable diagnostic identity and D1 failure action where the active target supports it.
- Existing full suite and freestanding suite.

## Explicit exclusions

- No model selection or ranking.
- No M13/M14/M15 ownership mechanism.
- No string ownership or allocation policy.
- No F-REP-001 integer-width repair.
- No new syntax or CLI flags.
- No broad runtime, allocator, ABI or Stage C/D work.
- No Stage B closure, release or publication.

## Acceptance gates

1. Decision record is committed before source implementation.
2. Exact changed source files and gross lines remain within D3 only for candidate work; D2 foundation files are tracked separately.
3. `semantic_gate` remains sole meaning authority.
4. HIR remains canonical execution representation.
5. LLVM remains sole production backend.
6. LayoutEngine remains target-sensitive layout authority.
7. `cargo fmt --all -- --check`, focused tests, `make lint`, `make build`, `make test`, and freestanding checks pass.
8. Implementation and push review gates are completed before PR creation.
9. PR remains open for owner merge; no merge is performed by Awang.
