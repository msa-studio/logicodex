# Result / Option Foundation

Status: minimum foundation PROVEN. The compiler supports generic
`Result<T, E>` and `Option<T>`, and `core.option` / `core.result` ship as Stage 1
contract-backed stdlib modules for the `I64` slice. Helper combinators and the
richer diagnostic intelligence layer remain deferred (see the LDX-DIP note
below).

This document defines the compiler and stdlib foundation required before
continuing deeper CPB Phase 1 stdlib expansion.

## Current Status (Proven)

The following is implemented and proven by live (non-ignored) e2e tests in
`tests/compiler_result_option_foundation.rs` and the stdlib acceptance tests in
`tests/stdlib_core_result_option.rs`:

- enum declarations lower to deterministic `i64` variant tags.
- `Result<I64, I64>` can be returned from functions and constructed via
  `Ok(I64)` / `Err(I64)`.
- `Option<I64>` can be returned from functions and constructed via `Some(I64)`
  / `None`.
- `match` destructures `Ok(v)` / `Err(e)` and `Some(v)` / `None`, binding the
  payload.
- LLVM module verification passes and compiled programs run with the expected
  stdout.

### Representation

Since DF-9 (`OD-LEX-BC-DF9-01`), every `Option<T>` and `Result<T, E>`,
including `Option<I64>` and `Result<I64, I64>`, is a compiler-provided generic
enum instance: a tag plus one payload slot per variant. There is no scalar
encoding.

- The payload keeps all 64 bits.
- Nothing converts between `Option`/`Result` and `I64`, implicitly or with
  `as`; both are `TypeMismatch`.
- `match` on an instance is exhaustive over its variants when every variant
  has an arm.
- A payload type must be known. In the root file, `Ok`/`Err` without an
  annotation is accepted only over an `I64` payload (the other side is then
  `I64`); an imported module infers the other side as `I64` for any payload.
  A payload of unknown type is `hir.generic_type_not_inferred`.

## Why This Exists

Logicodex has early parser/AST support for pieces of:

- enum declarations
- enum variants
- `Result<T, E>`
- `Ok(...)`
- `Err(...)`
- `match`

However, the current pipeline is not yet contract-proven end to end across:

- parser
- semantic analysis
- HIR/lowering
- type layout
- codegen
- LLVM verification
- runtime behaviour

Therefore `core.result` must not be migrated as a fake status-code bridge under
the name `core.result`.

## Original Blockers (Resolved)

These were the probe results that originally blocked the foundation. They are
kept as a record; each is now resolved by the proven slice described above:

- `Ok(5)` and `Err(9)` compiled only as smoke expressions. RESOLVED — they now
  lower as typed constructors.
- Returning `Result<I64, I64>` previously failed LLVM module verification.
  RESOLVED — verification passes.
- `match` with `return` inside `Ok(...)` / `Err(...)` arms previously failed
  parse. RESOLVED — match destructuring lowers via `lower_match_to_if`.
- enum declaration syntax needed canonical confirmation. RESOLVED — enum
  variants resolve to deterministic `i64` tags.
- enum variant layout/tag output was not contract-proven. RESOLVED — proven by
  `enum_variants_have_deterministic_i64_tags`.
- the legacy `lib/core/result.ldx` generic sketch was not suitable for
  ContractVerified status. RESOLVED — replaced by the Stage 1 `Result<I64, I64>`
  contract-backed module.

## Architectural Decision

Logicodex will use a dual-layer long-term model:

### Low-level status/error layer

A future module such as `core.error` or `core.status` may represent low-level
status codes for syscall, C ABI, FFI, runtime, file descriptors, hardware, and
loader boundaries.

This layer is not a replacement for typed `Result<T, E>`.

### High-level typed data layer

`core.option` and `core.result` must represent typed Option/Result semantics
once compiler support is proven.

They must not be faked using status-code helpers.

## Branch Rule

This branch must prioritize compiler foundation before adding more CPB stdlib
modules.

`core.option` and `core.result` are now Stage 1 ContractVerified for the
`Option<I64>` / `Result<I64, I64>` slice, because the matching compiler
behaviour is proven by tests. Any expansion beyond this slice (generic
payloads, combinators, error payload types) must again be proven by compiler
support, contracts, and tests before it is added as ContractVerified surface.

A future `core.error` or `core.status` module must not be faked using
status-code helpers wearing the `core.result` name.

## Minimum Foundation Target

The first stable target is intentionally small:

- enum declaration parses in canonical expert syntax.
- enum variants resolve to deterministic tags.
- `Result<I64, I64>` can be returned from functions.
- `Ok(I64)` and `Err(I64)` construct typed Result values.
- `match` can destructure `Ok(v)` and `Err(e)`.
- `Option<I64>` can be returned from functions.
- `Some(I64)` and `None` construct typed Option values.
- `match` can destructure `Some(v)` and `None`.
- LLVM verifier passes.
- compiled programs run with expected output.

## Out of Scope for First Foundation Pass

The first pass does not need to support:

- arbitrary generic payloads for all types
- nested `Result<Option<T>, E>`
- `String` payloads
- heap allocation
- slices or arrays as payloads
- `map`, `and_then`, `expect`, or panic-based helpers
- full exhaustiveness diagnostics

Those can be added after the I64 payload foundation is proven.

## Test Strategy

The branch carries executable compiler tests in:

- `tests/compiler_result_option_foundation.rs`

These tests defined the intended behaviour and were unignored one by one as the
compiler foundation became real. They are now live (non-ignored) and green for
the proven slice; they are the visible contract for enum tags,
`Result<I64, I64>`, `Option<I64>`, and match destructuring.

Ignored tests were never a way to hide failure. They were a visible backlog of
contract targets for this branch, now discharged for the I64 slice.

Current compiler-foundation tests validate compile success, stderr cleanliness,
and stdout behaviour. Process exit-code normalization is tracked separately
because generated executables can currently emit correct output while returning
a nonzero process status.

### Debuggability and smart-compiler constraints

Result and Option foundation work must preserve semantic truth for the future
Logicodex Diagnostic Intelligence Pipeline (LDX-DIP). Compiler changes must not
only make tests pass; they must keep enough structure for causal diagnostics,
AI-queryable debugging, and future safe self-treatment.

The following constraints apply to this branch:

- `Ok`, `Err`, `Some`, and `None` must not become anonymous values once match
  destructuring is introduced.
- Unsupported match patterns must not be silently ignored during lowering.
- Match lowering must preserve which branch was selected and which payload was
  bound, even if the first implementation uses a temporary scalar encoding.
- Transitional encodings must be documented as ABI/compiler-foundation steps,
  not as final language semantics.
- Any future optimization may erase representation details only after diagnostics
  and semantic metadata have had a chance to observe the original meaning.

This keeps Community compiler work aligned with the long-term smart compiler and
Enterprise Assurance direction without implementing Enterprise-only enforcement
inside the public compiler.

## Definition of Done

This branch's minimum foundation target is met. The following are green:

- [x] compiler e2e tests for enum tags
- [x] compiler e2e tests for `Result<I64, I64>`
- [x] compiler e2e tests for `Option<I64>`
- [x] match destructuring tests for Result and Option
- [x] LLVM module verification
- [x] CPB baseline regression (`verify_cpb_self_hosting_runway.sh`)
- [x] `core.option` ContractVerified (Stage 1)
- [x] `core.result` ContractVerified (Stage 1)

Process exit-code normalization remains tracked separately: the foundation
tests assert stdout behaviour, not process exit status.

## Integrity Rule

A green test must represent real behaviour.

Do not weaken tests, rename failures away, or replace typed Result/Option with
status-code helpers just to make the branch green.
