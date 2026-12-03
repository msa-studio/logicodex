# Logicodex Stage B — Amendment A18-1: PR-18 `std.path` — fix `Bool` at function boundaries, keep PA-2

**Date:** 2026-12-03
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `cd0fea4` (#167, PR-17 merged)
**Commit as:** `docs/governance/stage-b-pr18-amendment-a18-1.md` (first commit of the PR-18 branch)
**PR order:** unchanged. PR-18 gains a bounded codegen fix as its first code commit.
**Status:** OWNER DECISION — effective when committed or handed to the agent by the owner.

---

## 1. Finding (verified at `cd0fea4`)

The agent's observation is a real compiler defect, and it is **not specific to `std.path`**:

- Function signatures lower `Bool` to LLVM `i1` (`src/codegen.rs:3022`, `hir_type_to_llvm`: `PrimitiveType::Bool => bool_type`).
- Expression values use the uniform `i64` working value (`bool_to_i64`, `src/codegen.rs:1686`).
- At the return boundary, `narrow_for_storage` (`src/codegen.rs:1573-1588`) only narrows **integer** primitives (`narrow_int_primitive`); `Bool` is not narrowed, so an `i64` is returned from an `i1` function and LLVM verification fails. The same mismatch is expected at `Bool` parameters and call results.
- Existing `-> Bool` tests (`tests/cpb2_assignment_return_compatibility.rs:390,400,606,638`, `tests/cpb2_diagnostic_span_propagation.rs:201`) are **check-level** only; none compiles and runs a `Bool`-returning function.

This is exactly the B-Q1 class from AUD-1: a program accepted by `semantic_gate` that codegen cannot lower. **Defect ID: F-BOOL-001.**

---

## 2. Decision

### A18-1.1 — Fix F-BOOL-001 in PR-18 (option 2), not by changing PA-2

PA-2 keeps `path_is_absolute(p) -> Bool`. Returning `I64` 1/0 would build a known compiler defect into a Stage B public library API that CPB-3 later freezes. `Bool` returns are a basic language feature that the exit proof and every predicate function need.

**Fix (codegen only, bounded):** treat `Bool` as a 1-bit narrow value at every ABI/storage boundary, using the existing NU-1 boundary helpers:

- narrowing to storage/ABI (`narrow_for_storage` or its caller): `i64` → `i1` via compare-not-equal-zero (not plain truncate, so any non-zero working value is `true`);
- widening from storage/ABI (`widen_from_storage` and call-result paths): `i1` → `i64` via zero-extend;
- applies to: function returns, parameters (callee entry and caller argument), call results, locals, struct fields, array elements and generic-instance payloads where `Bool` is stored with `i1`.

No change to `semantic_gate`, HIR or `LayoutEngine` meaning. `Bool` layout stays as `LayoutEngine` reports it.

### A18-1.2 — Boundary audit for every non-`i64` scalar

While fixing `Bool`, the agent checks the same boundary set (return, parameter, call result, local, struct field, array element, `Option<T>`/`Result<T,E>` payload) for `Bool`, `I8`/`U8`/`I16`/`U16`/`I32`/`U32`, `F32`, `F64`, with one native-run test per type per boundary class. Any additional failure found is fixed in the same commit **only if** it is the same boundary-helper omission; anything else is recorded in `docs/governance/stage-b-known-lowering-gaps.json` (created here if PR-25 has not created it yet) with its owning PR, and reported.

### A18-1.3 — Test file and contract cases

- Stage B path behaviour goes into the **new** file `tests/std_path_stage_b.rs` (as the master plan names it). `tests/stdlib_std_path.rs` (Stage 1 predicates) stays unchanged.
- The contract verifier (`tools/verify_stdlib_contracts.py`) supports `expect_i64` only. PR-18 does **not** extend it. `lib/std/path.std.toml` lists every Stage B function signature; contract **cases** are added only where `expect_i64` can express the result (existing `*_i64` predicates). Text-output and `Bool` behaviour is proven by native tests in `tests/std_path_stage_b.rs`. Extending the verifier with `expect_bool` / `expect_text` is recorded as a PR-26b scope item (P0 evidence tooling).

---

## 3. PR-18 file scope (replaces the master-plan list)

| File | Change |
|---|---|
| `docs/governance/stage-b-pr18-amendment-a18-1.md` | This document |
| `src/codegen.rs` | F-BOOL-001 fix and same-class boundary fixes (A18-1.1, A18-1.2) — separate commit `fix: lower Bool at ABI and storage boundaries (F-BOOL-001, A18-1)` |
| `tests/f_bool_001_boundaries.rs` | New: boundary matrix tests (A18-1.2) |
| `lib/std/path.ldx` | PA-1..PA-3 functions |
| `lib/std/path.std.toml` | Signatures; `expect_i64` cases where expressible |
| `tests/std_path_stage_b.rs` | New: behavioural tests (master plan PR-18 list) |
| `docs/governance/stage-b-known-lowering-gaps.json` | Create or update only if A18-1.2 finds a gap it cannot fix in scope |
| Existing tests | SR-1 mechanical; SR-3 only if a test pins F-BOOL-001 (none known) |

Size: record; codegen fix should be small. Two reviews if total > 1,000 changed lines (AUD-1 §3.1).

---

## 4. Required tests

**F-BOOL-001 (`tests/f_bool_001_boundaries.rs`, native runs):**

1. `function flag() -> Bool` returning `true` and `false`; caller branches on the result; exit codes as expected.
2. `Bool` parameter: `function pick(b: Bool) -> I64`; called with literals and with a computed comparison.
3. `Bool` local, struct field, array element, `Option<Bool>` payload: store and read back.
4. A non-zero working value converted to `Bool` storage reads back as `true`.
5. Boundary matrix (A18-1.2) for narrow integers, `F32`, `F64`: one return and one parameter test each at minimum.
6. Freestanding: IR verifies; `nm -u` unchanged.

**`std.path` (`tests/std_path_stage_b.rs`):** the master-plan PR-18 list (join; normalize `a//b`, `./a`, `a/../b`, `/..`; basename; dirname; extension with no dot, leading dot, multiple dots; `path_is_absolute` returning `Bool`; overflow → runtime 1002 hosted exit 70 with `logicodex-rt:1002`).

---

## 5. Effects on other PRs

| PR | Change |
|---|---|
| PR-25 | B-Q1 corpus test must include a `Bool`-returning program set; if `stage-b-known-lowering-gaps.json` was created by PR-18, PR-25 adopts it |
| PR-26b | Adds `expect_bool` and `expect_text` support to `tools/verify_stdlib_contracts.py` and back-fills `path.std.toml` and `text.std.toml` cases |
| PR-29 / PR-30 | F-BOOL-001 listed as fixed with its test; boundary matrix cited as B-Q1/B-Q3 evidence |

---

## 6. Why not option 1

| Option | Result |
|---|---|
| PA-2 → `path_is_absolute -> I64` | Hides F-BOOL-001; ships a public API shaped around a compiler bug; every later predicate would repeat the workaround; CPB-3 would freeze it |
| Separate compiler PR before PR-18 | Adds a PR to the plan for a small, directly blocking fix; the master-plan rule allows bounded scope additions instead |
