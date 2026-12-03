# Logicodex Stage B — Amendment A12-1: PR-12 Generic Option/Result (scope extension, plan order unchanged)

**Date:** 2026-12-03
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `4c99c2dcbc8a593ecc70a388221a167cb7f0f4a4` (#161, PR-11 merged)
**Commit as:** `docs/governance/stage-b-pr12-amendment-a12-1.md` (first commit of the PR-12 branch)
**Parent:** `docs/governance/stage-b-master-decisions-and-pr-plan.md` (PR-12 card), `docs/architecture/rfc-stage-b-generics.md` (RFC-B-GEN), `docs/architecture/rfc-stage-b-io.md` (RFC-B-IO)
**PR order:** **unchanged.** PR-12 stays after PR-11 and before PR-17. This amendment only widens PR-12's file scope, moves the `IoError` type from PR-17 into PR-12, and adjusts PR-17's card accordingly.
**Status:** OWNER DECISION — effective when committed or handed to the agent by the owner.

---

## 1. Why the PR-12 agent stopped (verified)

The agent's three blockers are real:

| Blocker | Evidence at `4c99c2d` |
|---|---|
| Built-in `Option`/`Result` are not generic | They are dedicated AST/HIR types (`ast::Type::Option{some}`, `ast::Type::Result{ok,err}` → `TypeKind::Option`/`TypeKind::Result`) with a **transitional 8-byte scalar ABI** valid only for `I64` payloads (`src/types.rs:421-422,481-482`; `src/layout.rs:151-155`; `src/semantic_gate.rs:2346-2360` `is_option_result_i64_scalar_abi`) |
| `Option<STR[8]>` unsupported | The built-in path walks `Some(x)`/`Ok`/`Err` payloads as `I64` (`src/hir.rs:3609-3613` defines match bindings as `I64`); an `STR[8]` payload cannot fit the scalar ABI |
| `IoError` not available to user programs | `lib/core/io_error.ldx` is legacy, non-compilable code (`[]u8` return type, variants differ from IO-2) and Module System Stage 0 **cannot export enums** (`docs/modules/STAGE0.md:141`; `src/hir.rs:1274-1337` rejects cross-module enum) |

Two further facts the plan did not anticipate:

1. **The PR-12 card's file scope cannot work.** `lib/core/option.ldx` / `result.ldx` are modules; modules can export only functions, so generic enum definitions cannot live there.
2. **PR-11's match rewrite creates a field move.** A generic-enum `match` is rewritten to `let __matchN = scrutinee;` followed by payload extraction from `__matchN.<field>`. For an Affine payload (`STR[8]`) this is a field move, which D16 (`PartialMoveNotSupported`, PR-06) rejects. Without a rule, `match` on `Option<STR[8]>` would be rejected.

---

## 2. Decisions

### A12-1.1 — Route non-`I64` Option/Result through PR-11 generic enums

- The compiler provides two **built-in generic enums**, registered in the PR-11 monomorphizer before user items:
  - `Option<T>` with variants `Some(T)`, `None`
  - `Result<T, E>` with variants `Ok(T)`, `Err(E)`
  They cannot be redeclared by users (redeclaration → `DuplicateDefinition`).
- **Representation rule (decided once, in the monomorphizer):**
  - `Option<I64>` and `Result<I64, I64>` keep the **existing transitional scalar ABI**, unchanged. Every existing test and program behaves exactly as before.
  - **Every other instantiation** (`Option<STR[8]>`, `Option<Bool>`, `Result<I64, IoError>`, `Option<Option<I64>>`, …) is rewritten to the built-in generic enum instance and lowered exactly like PR-11 user generic enums (tag + payload struct).
- `Some(x)`, `None`, `Ok(x)`, `Err(e)` expressions and `Some(b)` / `None` / `Ok(b)` / `Err(b)` patterns are rewritten onto instance variants when the expected or scrutinee type is a non-scalar-ABI instance. The expected type comes from: the `LET` annotation, the parameter type at a call, the function return type, or the scrutinee's type. If none applies, `GenericTypeNotInferred` (GN-3); `None` with no expected type is always an error.
- The scalar-ABI coercion rule (`is_option_result_i64_scalar_abi`) stays restricted to `Option<I64>` / `Result<I64, I64>`. A generic instance never coerces to or from `I64`.
- `semantic_gate` sees only concrete items (GN-4). D5/D13 apply unchanged: `Option<STR[8]>` is Affine because its instance struct holds an `STR[8]` field; `Option<I64>` and `Result<I64, IoError>` are Copy.

**Why.** It reuses the merged PR-11 machinery, needs no new representation, and keeps the I64 forms byte-for-byte stable. Unifying `Option<I64>`/`Result<I64,I64>` onto the generic representation would change ABI and risk the existing coercion behaviour; that unification is recorded as FUT-26.

### A12-1.2 — `match` consumes an Affine scrutinee (extends D16)

- `match` on an Affine value **moves the scrutinee**: after the `match`, the scrutinee local is `Moved` (or `MaybeMoved` on paths where it is only conditionally matched, per the existing engine).
- A payload binding (`Some(s)`, `Ok(v)`, `Err(e)`) takes ownership of the payload. This is **not** a partial move: the whole scrutinee is consumed first.
- Implementation: the monomorphizer marks the generated temporary with a compiler-only flag (`HirLocal`/statement attribute `match_temp: true`). `semantic_gate` treats one payload extraction from a `match_temp` local as a whole-value move of that temporary; any other field move from it, or any read after it, is an internal error (cannot be produced by source). User-written field moves remain `PartialMoveNotSupported`.
- `match` on a `let` or `UBAH` parameter of Affine type → `MoveOutOfBorrowedParam` (D7 rule 3). Matching a Copy scrutinee is unchanged.

**Why.** This is the minimal rule that makes `Option<STR[8]>` usable without per-field move tracking (FUT-08), and keeps the single meaning authority in `semantic_gate`.

### A12-1.3 — `IoError` becomes a compiler-provided built-in enum, delivered by PR-12

- `IoError` is a **built-in non-generic enum** registered by the compiler alongside `Option`/`Result`, with exactly the IO-2 variants: `NotFound`, `PermissionDenied`, `TooLarge`, `InvalidUtf8`, `EndOfInput`, `Interrupted`, `Other`. Users cannot redeclare it.
- Canonical names are English (NR-1). Malay spellings, if wanted, are dictionary/lexer aliases only (`dict/core_map.json` `identifiers`), added in PR-12 or later; none are required for PR-12.
- RFC-B-IO IO-2 is amended: `IoError` is compiler-provided, not defined in `lib/core/io_error.ldx`. Reason: Module System Stage 0 cannot export enums, and the PR-17 I/O intrinsics must return a type the compiler already knows.
- **Moved from PR-17 to PR-12:** the `IoError` type itself. PR-17 keeps the I/O intrinsics and uses this type.
- `lib/core/io_error.ldx` is **not touched in PR-12**. PR-17 replaces it (see section 4).

---

## 3. PR-12 card (replaces the PR-12 card in the master plan)

**Entry gate:** PR-11 merged (MET at `4c99c2d`) and this amendment committed.

### 3.1 Files

| File | Change |
|---|---|
| `docs/governance/stage-b-pr12-amendment-a12-1.md` | This document (first commit) |
| `docs/architecture/rfc-stage-b-generics.md` | Add A12-1.1 and A12-1.2 as amendments; status line |
| `docs/architecture/rfc-stage-b-io.md` | IO-2: `IoError` compiler-provided (A12-1.3); PR attribution PR-12 |
| `src/hir.rs` | Register built-in `Option<T>`, `Result<T,E>`, `IoError` in the monomorphizer; representation rule; rewrite of constructors/patterns using expected/scrutinee type; `match_temp` flag |
| `src/semantic_gate.rs` | Keep scalar-ABI coercion restricted; `match_temp` whole-move rule; `match` on borrowed Affine parameter → `MoveOutOfBorrowedParam`; built-in redeclaration rejection if not already covered |
| `src/span.rs` | Only if a new diagnostic code is unavoidable (prefer existing `GenericTypeNotInferred`, `DuplicateDefinition`, `MoveOutOfBorrowedParam`, `UseAfterMove`) |
| `dict/messages.json` | Any new or changed template (NR-2) |
| `lib/core/option.std.toml`, `lib/core/result.std.toml` | Document the generic built-ins and the scalar-ABI forms; no `.ldx` generic definitions |
| `tests/generic_option_result.rs` | New (section 3.3) |
| Existing tests | SR-1 mechanical only; **no assertion changes** |

`src/codegen.rs`, `src/types.rs` and `src/layout.rs` are **not expected** to change: generic instances already lower through PR-11. If one must change, stop and report (SR-2 display/reject arms excepted).

Budget: record source files/lines; no stop for size (plan rule 6).

### 3.2 Rules recap for the implementer

1. Representation choice happens in one place (monomorphizer) by type: `Option<I64>`, `Result<I64,I64>` → scalar ABI; everything else → instance.
2. No implicit conversion between a scalar-ABI form and an instance.
3. `None` requires an expected type.
4. Built-in names `Option`, `Result`, `IoError`, `Some`, `None`, `Ok`, `Err` keep their current lexing/parsing; no new keyword.
5. NR-1/NR-2 apply.

### 3.3 Required tests (`tests/generic_option_result.rs`)

1. **Regression:** all existing tests in `tests/compiler_result_option_foundation.rs`, `tests/stdlib_core_result_option.rs`, `tests/generics_core.rs` and the full suite pass with no assertion change.
2. `Option<STR[8]>`: construct `Some(t)`, return it from a function, `match` it and use the payload (native run, expected exit code).
3. `Option<STR[8]>` move: `LET b = a;` then reading `a` → `UseAfterMove`.
4. `match` consumes: reading the scrutinee after `match` → `UseAfterMove`; conditional match → `MoveFromMaybeMovedValue` where applicable.
5. `match` on a `let` parameter of type `Option<STR[8]>` → `MoveOutOfBorrowedParam`; on an `UBAH` parameter → same.
6. User field move from an Affine struct is still `PartialMoveNotSupported` (D16 unchanged).
7. `None` without an expected type → `GenericTypeNotInferred`; `LET x: Option<STR[8]> = None;` accepted.
8. `Result<I64, IoError>`: return `Ok(3)` and `Err(TooLarge)`; `match` both arms; exit codes as expected. `Result<I64, IoError>` is Copy (use after copy accepted).
9. Every `IoError` variant constructible and matchable; unknown variant → `UnknownEnumVariant`.
10. Redeclaring `enum Option`, `enum Result` or `enum IoError` → `DuplicateDefinition`.
11. `Option<I64>` still uses the scalar ABI: an existing scalar-ABI coercion test passes, and `Option<Bool>` does **not** coerce to `I64` (rejected).
12. Nested: `Option<Option<I64>>` construct and match.
13. Instance counting: built-in instances count toward the GN-6 limit of 256.
14. V2 identity: the test programs in Malay spelling (keywords via dictionary) produce identical HIR.
15. Freestanding object for a program using `Option<STR[8]>`: `nm -u` shows no new undefined symbol.

### 3.4 Stop conditions (in addition to plan section 9)

1. Any existing assertion or scalar-ABI behaviour would change.
2. `codegen.rs`, `types.rs` or `layout.rs` need non-mechanical changes.
3. Supporting `match` on Affine values needs per-field move tracking.
4. Cross-module enum export becomes necessary.
5. A new keyword or dictionary token becomes necessary.

---

## 4. Adjustments to related planned PRs (order unchanged)

| PR | Adjustment |
|---|---|
| **PR-17** (files and I/O) | Remove "define `IoError` enum" from its scope (now PR-12). **Add:** replace the legacy, non-compilable `lib/core/io_error.ldx` with a documentation-only stub stating that `IoError` is compiler-provided (or remove it if `make integrity` and the stdlib manifest allow; record which), and update `lib/core` manifests accordingly. PR-17 intrinsics return the built-in `Result<I64, IoError>` instance. Entry gate unchanged (PR-03, PR-07, PR-10, PR-12) |
| **PR-19** (NR-2 M2) | Include any message text added to `src/hir.rs` by PR-11/PR-12 (`hir.generic_*` templates are already catalog entries; verify none remain as literals) |
| **PR-22** (identity freeze) | Add the built-in type names `Option`, `Result`, `IoError` and their variants to the frozen registry alongside diagnostic identities, so later stages cannot rename them silently |
| **PR-26** (P0 type-checking evidence) | Add rows: no implicit `Option<T>`↔`I64` conversion for non-`I64` T; `None` inference failure; `match` exhaustiveness on generic instances |
| **PR-28** (exit proof) | May use `Result<I64, IoError>` and `Option<STR[N]>` directly; no change in order |
| **PR-29** (MEM-B closure) | Rejection-test list in predicate 8.1.5 gains: `match` on borrowed Affine parameter; use of a matched Affine scrutinee |

---

## 5. Future register addition

| ID | Item | Trigger | Target |
|---|---|---|---|
| FUT-26 | Unify `Option<I64>` / `Result<I64, I64>` onto the generic enum representation and retire the transitional scalar ABI and its `I64` coercion | Stage C ABI work or when no program depends on the coercion | C |
| FUT-27 | Cross-module export of enums and structs (Module System beyond Stage 0), allowing library-defined error enums | Module system Stage 1 | C |
| FUT-28 | `match` by reference / non-consuming match on Affine values | Ergonomics evidence; needs borrowed views (FUT-06) | D |

---

## 6. Notes on current status

- **PR-13 may continue in parallel.** Its files (`codegen.rs`, `layout.rs`, numeric tests) do not overlap with PR-12's (`hir.rs`, `semantic_gate.rs`). If PR-13 must touch `hir.rs` or `semantic_gate.rs`, the master-plan rule applies: PR-12 merges first and PR-13 rebases.
- **PR-11 "Policy Summary" check:** the report says it stayed FAIL and the merge relied on a size exception. Before PR-12 merges, the coordinator records in the PR-12 body that the Policy Summary failure on `4c99c2d` is caused **only** by the size policy (link the check output). If it fails for any other reason, it is a red `main` and must be fixed first.
