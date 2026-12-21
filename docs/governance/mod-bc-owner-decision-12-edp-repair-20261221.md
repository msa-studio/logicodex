# Owner decision — MOD-12 moved-body evidence: two adaptations approved

**Decision ID:** `OD-MOD-BC-12-EDP-REPAIR-01` (amends `OD-MOD-BC-12-EDP-01` §3)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-12 moved-body evidence deviation"
**Branch checkpoint:** `3fd8506` (the Stage 2 implementation is uncommitted)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-12-edp-repair-20261221.md`, the next commit, before Stage 2 commit 2.

---

## 1. Decision: Choice A

Both differences come from extracting a method body into a free function. Neither can change behaviour or IR:

1. **`let void_ty = c.context.void_type();` in `freestanding::emit_failure_body`.** The old body used the outer `void_ty` of `runtime_failure_fn_for`, which was created by the same call on the same LLVM context. LLVM primitive types are uniqued per context, so both values are the same type, and the emitted IR is identical.
2. **`Self::io_param` → `LlvmCompiler::io_param`.** Inside `impl LlvmCompiler`, `Self` *is* `LlvmCompiler`. The path resolves to the same associated function.

Choice B is rejected: it would complicate the approved API to preserve a token that has no semantic weight.

## 2. Amended normalization list (`OD-MOD-BC-12-EDP-01` §3)

The moved-body diff may differ only by:

- `self` → `c` and `this` → `c`;
- removal of the surrounding `if`/`else` or closure wrapper;
- **in `freestanding::emit_failure_body` only:** the single added line `let void_ty = c.context.void_type();`;
- **in `linux_x86_64::emit_syscall_helper_body` only:** `Self::io_param` → `LlvmCompiler::io_param`.

Any other difference is still a stop.

## 3. Proof that no existing function is compromised (unchanged, mandatory)

The proof is the evidence already required in `OD-MOD-BC-12-EDP-01` §5:

- equivalence `verify` twice with zero diff;
- byte-identical IR for the hosted and freestanding fixtures;
- `nm -u` unchanged;
- `make boot-e2e` and `make boot` on both trees;
- the cross-check test, with `tests.rs` byte-identical;
- `nr3_enforcement` and `nr3_language_catalog`;
- `make integrity`.

Re-run the moved-body evidence after committing, and include it in the PR body. Then continue with the commit shape in `OD-MOD-BC-12-EDP-01` §4.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
