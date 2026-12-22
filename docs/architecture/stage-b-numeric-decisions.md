# Stage B Numeric Decisions

Status: `DECIDED_DOCS_ONLY` — written by plan card PR-04 from baseline `2401788`
(PR-03 merged). The decisions below are fixed by section 4.7 (NU-1..NU-5) and
D12 (section 3.2) of
[`../governance/stage-b-master-decisions-and-pr-plan.md`](../governance/stage-b-master-decisions-and-pr-plan.md)
(owner `adyabd79` signed `ACCEPT` with no amendments on 2026-12-02;
machine-readable in
[`../governance/stage-b-decisions-final.json`](../governance/stage-b-decisions-final.json)).
This document restates them and adds no new decision. Nothing here is
implemented: implementation is authorized only through plan cards PR-13, PR-14
and PR-15. Stage B / CPB-2L and MEM-B closure: NOT recorded.

Document ID: `DR-B-NUM`. Gate: Stage B docs-only decision-record gate.

## 1. Scope

This record contains exactly the decisions NU-1..NU-5 and D12. Any other numeric
decision (for example checked arithmetic, exponent literals, `NaN`/`Infinity`
literals, 128-bit integers, implicit widening) is outside this record and goes
to the future register (plan section 10) through the PR body; the implementing
agent then stops. A change to any decision below requires amending the plan
first.

Current state at the baseline (plan section 2): the token `F64` exists; the F64
RFC design was approved without implementation authorization; integer widths
collapse to `i64` in codegen (F-REP-001).

## 2. Decisions

| ID | Decision |
|---|---|
| NU-1 | F-REP-001 fixed first: integer types lower to their real LLVM widths (`I8..I64`, `U8..U64`) consistently with `LayoutEngine` |
| NU-2 | Typed integer literals by suffix: `10i32`, `255u8`; unsuffixed literals default to `I64`; out-of-range literal → compile error |
| NU-3 | Explicit cast `expr as Type` (Malay `SEBAGAI` in dictionary): integer→integer wraps/truncates two's-complement (defined); float→integer saturates, NaN→0; integer→float rounds to nearest. No implicit numeric conversions anywhere |
| NU-4 | Integer arithmetic overflow in safe code: wraps (defined, documented) in Stage B; checked arithmetic deferred. Division by zero keeps existing behaviour (`DivisionByZero` for constants; document runtime behaviour). See [the expression semantics amendment](#amendment-expression-semantics-od-lex-bc-02) |
| NU-5 | F32/F64 implemented per the approved `rfc-f64-typed-input-foundation.md`; implementation authorization granted by PR-01 |
| D12 | As recorded in plan section 3.2: text operations, value semantics, in place. See TX decisions in plan section 4.1; memory-relevant rules: no borrowed views; results written into an `UBAH dst: STR[N]`; every capacity overflow → 1002; every range or boundary violation → 1003/1004 |

D12 is carried verbatim from the plan. It is a text-operations rule, not a
numeric rule, and it is listed here only because PR-04 is specified to record
it. It adds nothing to the numeric surface.

## 3. Integer width fidelity (NU-1)

- `I8`, `I16`, `I32`, `I64`, `U8`, `U16`, `U32`, `U64` lower to LLVM `i8`, `i16`,
  `i32`, `i64` of the same bit width.
- The widths agree with `LayoutEngine`, which remains the layout authority.
- This is fixed before casts and floats (PR-13 before PR-14 before PR-15) so
  that no cast or float rule is built on collapsed `i64` lowering.
- Conversion between widths exists only through the explicit cast of NU-3.
  There is no implicit widening or narrowing, including at call sites and FFI
  arguments.
- `STR[N]` `len` stays `U32` (D8); array element widths follow this section
  (for example arrays of `U8`).

## 4. Typed literals (NU-2)

- Integer suffix form, for example `10i32`, `255u8`.
- An unsuffixed integer literal has type `I64`.
- A literal whose value does not fit its (suffixed or defaulted) type is a
  compile error with a source-backed diagnostic. It is never truncated.
- Existing integer programs and field-access grammar remain compatible.
- Decimal (floating) literals are governed by section 7 and the F64 RFC grammar
  (`DIGITS '.' DIGITS [f32|f64]`), not by this section.
- New diagnostic codes are allocated only in the PR that introduces them
  (plan standing rule 9).

## 5. Explicit casts (NU-3)

- Syntax: `expr as Type`. The Malay spelling `SEBAGAI` is added to
  `dict/core_map.json` (PR-14); English `AS` is the canonical name (NR-1).
- Defined results:
  - integer → integer: wraps/truncates in two's complement;
  - float → integer: saturates to the destination range; `NaN` → 0;
  - integer → float: rounds to nearest.
- No implicit numeric conversion exists anywhere: assignment, argument passing,
  return, arithmetic operands, comparison, and FFI arguments all require the
  same type or an explicit cast.

## 6. Integer arithmetic overflow and division (NU-4)

- Overflow in safe code wraps (two's complement) in Stage B. This is defined and
  must be documented where arithmetic is documented.
- Checked arithmetic and overflow traps are deferred (plan FUT-19).
- Division by zero keeps existing behaviour: `DivisionByZero` for constant
  divisors; PR-14 documents the runtime behaviour. PR-14 changes no existing
  diagnostic, assertion, or pinned span.

## 7. F32/F64 foundation (NU-5)

- F32/F64 are implemented per
  [`rfc-f64-typed-input-foundation.md`](rfc-f64-typed-input-foundation.md),
  which this record does not amend. Its design contract (grammar, IEEE-754
  contract, diagnostic contract, authority flow, F64-1..F64-4 staging) stays as
  written there.
- Plan card PR-15 implements it; the card is "as `rfc-f64-typed-input-foundation.md`
  test section, plus casts from PR-14". Implementation of a later F64 stage must
  not start before the earlier stage is done under its own validation; the RFC's
  per-stage gates remain in force.
- Unsuffixed decimal literals default to `F64`; `f32` and `f64` suffixes are
  accepted; implicit integer-to-float conversion is rejected (NU-3). Explicit
  casts, deferred by the F64 RFC to a separate RFC, are supplied by NU-3 and
  PR-14.
- Authority is unchanged: lexer → parser → AST → HIR → `semantic_gate` → LLVM,
  `semantic_gate` sole Meaning Authority, HIR canonical, LLVM sole production
  backend, `LayoutEngine` target layout authority.

## 8. Hosted and freestanding policy

This section restates existing policy; it creates no numeric-specific profile.

- Plan standing rule 1 (no mandatory runtime in freestanding) and the plan stop
  condition (freestanding object gains an undefined symbol, allocator, or libc
  call) apply to PR-13..PR-15. This record adds no runtime requirement.
- Failure policy D1 is unchanged; numeric work does not extend it.
- The deferred FFI-C1 libm proof (F64-4) is not part of Stage B numerics
  authorization beyond what the F64 RFC states.
- Hosted-only behaviour (for example integer printing through `PAPAR`) is
  unchanged by this record (OUT-1: existing integer printing unchanged).

## 9. Implementation authorization boundaries

- This PR (PR-04) is docs only. It changes no `src/`, `tests/`, dictionary,
  library, workflow, or research file.
- Authorization granted by this record, and only as specified here:
  - PR-13: NU-1 (files `src/codegen.rs`, `src/layout.rs` if needed,
    `tests/numeric_widths.rs`);
  - PR-14: NU-2, NU-3, NU-4 (files per plan card PR-14);
  - PR-15: NU-5, F64 RFC stages as specified there.
- Order: PR-13 → PR-14 → PR-15. PR-13 depends on PR-04 and PR-06; PR-14 on
  PR-13; PR-15 on PR-14. Each PR still needs its entry gate, scope lock, and the
  plan standing rules (section 9 of the plan) and owner instruction before push
  or merge.
- The F64 RFC status moves from `implementation authorization pending` to
  `IMPLEMENTATION_AUTHORIZED` only as specified in this record and the RFC's own
  staged boundary. Per-stage validation, full integrity, review, and owner
  transition between F64 stages still apply.
- No release, push, merge, MEM-B closure, or Stage B / CPB-2L closure is
  authorized or claimed.

## 10. Tests required from PR-13, PR-14 and PR-15

PR-13 (`tests/numeric_widths.rs`, new):
- each width's IR type;
- arithmetic at each width, including wrap (NU-4);
- struct layout agreement with `LayoutEngine`;
- arrays of `U8`;
- `STR[N]` `len` stays `U32`.

PR-14 (`tests/numeric_casts.rs`, new):
- every NU-2 and NU-3 rule, including boundaries, `NaN`, and saturation;
- out-of-range literals rejected;
- implicit conversions rejected (at least one negative case per new rule);
- existing integer programs unchanged.

PR-15:
- the test section of `rfc-f64-typed-input-foundation.md`, plus casts from PR-14;
- F32/F64 literal, typing, lowering, and C ABI evidence per the RFC stages.

Every PR also runs the existing quick gate and full integrity, with pasted
output.

## 11. Stop conditions

The implementing agent stops and reports when:

- an entry gate is not met (PR-13 needs PR-04 and PR-06; PR-14 needs PR-13;
  PR-15 needs PR-14);
- a file, keyword, flag, dependency, or runtime symbol outside the card is
  needed;
- an existing assertion or pinned span would change;
- a plan section 10 concept is needed;
- a freestanding object gains an undefined symbol, allocator, or libc call;
- host float conversion behaviour is unresolved (F64 RFC: a blocker, not to be
  guessed);
- a second diagnostic authority or a second layout authority would be created;
- reviewers disagree on a fact.

## 12. Explicit non-goals

- Checked arithmetic and overflow traps (FUT-19).
- Implicit numeric conversions of any kind.
- Exponent notation, leading-dot or trailing-dot decimals, hexadecimal float
  literals, `NaN`/`Infinity` literals (F64 RFC).
- New numeric types beyond `I8..I64`, `U8..U64`, `F32`, `F64`.
- Changes to `semantic_gate` as sole Meaning Authority, to HIR as canonical
  path, to LLVM as sole backend, or to `LayoutEngine`.
- Reactivation of `semantic.rs::Analyzer` (`LegacyReferenceOnly`) or any
  dormant or `FutureReserved` path.
- Any change to the master roadmap.

## 13. Traceability

| Item | Source |
|---|---|
| NU-1..NU-5 | plan section 4.7; decisions JSON ids `NU-1`..`NU-5` |
| D12 | plan section 3.2; decisions JSON id `D12` |
| PR-04, PR-13, PR-14, PR-15 | plan sections 6 and 7 |
| F64 design and stages | [`rfc-f64-typed-input-foundation.md`](rfc-f64-typed-input-foundation.md) |
| Standing rules and stop conditions | plan section 9 |
| Deferred items | plan section 10 (FUT-19) |

## Amendment: expression semantics (OD-LEX-BC-02)

Authority: [`OD-LEX-BC-02`](../governance/lex-bc-owner-directive-02.md) section 3, recorded here under `OD-LEX-HF2-ENTRY-01` section 2.

| ID | Rule |
|---|---|
| S-1 | `a && b` evaluates `b` only if `a` is true. `a \|\| b` evaluates `b` only if `a` is false. A move in `b` still counts as moved afterwards. |
| S-2 | Integer `/` or `%` by zero at runtime fails with ID 1006, for all widths. A literal zero divisor stays a compile error (`DivisionByZero`). |
| S-3 | Signed `MIN / -1` wraps to `MIN`, and `MIN % -1` is `0`, for all widths. |
| S-4 | An invalid literal shift count is a compile error. A runtime count at or above the width gives the mathematical result. A negative runtime count fails with ID 1007. |
| S-5 | Failure action for 1006 and 1007: hosted Linux x86_64 writes `logicodex-rt:<id>` and exits 70. Freestanding, wasm and other hosts trap. IDs 1001 to 1005 keep their policy. |
| S-6 | Evaluation order is left to right for operands, call arguments, constructors and array literals. In `xs[i] = v`, `v` is evaluated before `i`. |

### Shift counts

`w` is the width of the left operand type. Only a literal, or a negated literal, counts as a literal; the check applies to concrete types, per generic instance.

| Count `n` | Result |
|---|---|
| Literal, `0` to `w-1` | Normal shift, no guard |
| Literal, negative or at least `w`, that fits the type | Compile error `LiteralOutOfRange` (`semantic_gate.shift_count_out_of_range`) |
| Literal that does not fit the type | Existing `literal_out_of_range` error, once |
| Runtime, `0` to `w-1` | Normal shift |
| Runtime, at least `w` | `<<` gives `0`; unsigned `>>` gives `0`; signed `>>` gives `0` or `-1` (sign fill) |
| Runtime, negative | Runtime failure, ID 1007 |

### Runtime IDs

| ID | `DiagnosticCode` |
|---|---|
| 1006 | `IntegerDivideByZero` |
| 1007 | `ShiftCountNegative` |
