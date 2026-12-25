# LEX-BC P0-2: Fixed-Array Constant Length Design Note

**Status:** Design only; needs owner approval. No code in P0-2.

## Accepted forms

The length in `[T; N]` is exactly one of:

- an integer literal (today's form, unchanged);
- one constant name of the same module;
- `module.NAME`, a public constant of an imported module.

No expression (`[T; N + 1]`) is accepted. A computed length is written as its own
constant first.

A named constant must have an integer type and a value in
`1..=4294967295` (`u32::MAX`). This is the limit for the card. It comes from the
current source:

- the parser stores a length as `usize`, and a literal above `i64::MAX` is
  rejected as an integer literal; there is no other check and no minimum
  (`[I64; 0]` is accepted today);
- codegen builds the LLVM array type with `len as u32`
  (`src/codegen/aggregates.rs`, `src/codegen/types.rs`), so a longer length is
  truncated. `[I64; 4294967296]` compiles today without a diagnostic.

The literal form is not changed by this card. The truncation is an existing
defect to be fixed separately.

A public type may use a private constant as a length. The value is part of the
type; the constant's name is not exposed, so the importer cannot use it.

## AST and HIR: additive variants only

LEX-D8 is frozen (`rfc-lex-bc.md` section 6.1), so `ast::Type::Array` and
`hir::TypeAst::Array` keep `len: usize`. Both enums are `#[non_exhaustive]`; add
one variant to each:

```rust
ArrayNamed {
    element: Box<Self>,
    module: Option<String>,
    name: String,
}
```

It is separate from the `Type::ArrayParam` that the RFC reserves for integer
generic parameters (P0-4).

The module-name resolver (`src/hir/lowering/names.rs`, `Resolver::ty`) turns
`name` into the defining module's generated constant name, using the same scope,
import and privacy checks as a qualified constant in an expression, and clears
`module`. Lowering then replaces the variant with the existing fixed-array type,
so the type registry, semantic checks and codegen see only a `usize`.

## One evaluator

The RFC gives constant evaluation to `semantic_gate`, but lowering needs the
value to intern the array type.

- **Evaluator (proposed, new):** `SemanticContext::evaluate_array_length` in
  `src/semantic_gate/constants.rs`. An associated function: it takes the type
  registry, the lowered `const` items and the named constant's `SymbolId`, and
  returns `Result<u32, Vec<Diagnostic>>`, including the integer-type and range
  checks above. It does its arithmetic only through the module's existing
  `evaluate_constant`; no constant arithmetic is written anywhere else.
- **Caller (only one):** `LoweringContext::lower_type` in
  `src/hir/lowering/module.rs`, in the `TypeAst::ArrayNamed` arm.

`fold_constants` is unchanged. Lowering does not fold, negate or range-check
anything itself. This adds the first call from `src/hir/` into `semantic_gate`;
it goes through the public `SemanticContext` type, so the sealed child modules
stay private.

Two consequences for the card: `const` items must be lowered in a pre-pass ahead
of struct fields and signatures, and graph lowering must keep the constants of
earlier modules available, because a length may name one.

## Failures

Unknown or private constant: the existing qualified-constant diagnostics.
Overflow, division by zero and cycles: the evaluator's existing diagnostics,
reported once. A non-integer constant or a value outside the range: one new additive
catalog key in both languages, with an existing `DiagnosticCode`.

## Baseline effect and estimate

Named lengths are rejected today, so no existing corpus program uses one. No
existing `ast`, `ir`, `run` or `check` record should change; a change to one is a
stop. New fixtures enter through a successor baseline.

Estimate: one card.
