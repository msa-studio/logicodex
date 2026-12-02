# M13 Affine Stage 1 (research candidate)

Status: research candidate on `research/stage-b-m13-affine-20261202`.
**This is Stage 1 affine tracking only. M13 is not complete.**

## What this stage does

`semantic_gate::SemanticContext` gains `affine_states: HashMap<LocalId, AffineState>`
with `AffineState { Owned, Moved, MaybeMoved }`, cleared per function and per run.

- Affine types: only `TypeKind::Struct` and `TypeKind::Array`. Primitives,
  pointers, enums, Option/Result and `String` stay copy/unchanged.
- Parameters and aggregate `let` bindings start `Owned`.
- `let b: T = a` or `b = a` with both aggregate locals: `a` becomes `Moved`,
  `b` becomes `Owned`. Assigning a whole local re-initializes it.
- Reading a `Moved` local: `DiagnosticCode::UseAfterMove`.
  Reading a `MaybeMoved` local: `DiagnosticCode::MoveFromMaybeMovedValue`.
  Both are bilingual (ms/en) errors; the gate fails closed before codegen.
  After reporting, the local is reset to `Owned` to avoid cascading duplicates.
- Field and index reads are non-consuming (they only read the base local).
- `if`/`else`: state is snapshotted per branch and joined (equal stays,
  disagreement is `MaybeMoved`); a missing `else` joins with the pre-branch state.
- `while`/`loop`: the body is analyzed from a snapshot, then once more from the
  joined state so a move in one iteration is seen by the next (identical
  diagnostics are de-duplicated); the post-loop state joins pre-loop and body
  effects, so no definite ownership is claimed after a loop.

Tests: `tests/m13_affine_stage1.rs`.

## Explicit exclusions

No new syntax, no CLI selector, no codegen/HIR/parser/lexer changes.
Excluded and deferred: SCR/regions, allocation, **string ownership**, moves via
call arguments / returns / struct-field moves, borrow tracking, and
control-flow-aware joins (a branch ending in `return`/`break` still joins
conservatively, so it can produce false `MaybeMoved` rejections).

## Claims

No native performance claim. Nothing here is closure evidence for M13.
The same frozen C0 harness (`research/prototypes/native_metrics_harness`)
must be rerun after this stage before any comparison is made.

## Mechanical side effects

Adding a public field required `affine_states: Default::default()` in the
`SemanticContext` literals of `src/main.rs` and three existing test files, and
two new variants in the exhaustive matcher of
`tests/cpb2_diagnostic_conformance.rs`. No behavior change there.
