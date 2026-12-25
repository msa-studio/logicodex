# LEX-BC P0-2: Fixed-Array Constant Length Design Note

**Status:** Design only; needs owner approval. No code in P0-2.

## Accepted forms

The length in `[T; N]` is exactly one of:

- an integer literal (today's form, unchanged);
- one constant name of the same module;
- `module.NAME`, a public constant of an imported module.

No expression (`[T; N + 1]`) is accepted. A computed length is written as its own
constant first.

A named constant must have an integer type and a value of at least 1 and at most
the current array limit. The source has no dedicated maximum length: the only
upper bound is `usize` and the existing size-overflow check
(`checked_array_size`, `src/types.rs`). This note adds no other maximum. A literal
`[T; 0]` is accepted today and is not changed here.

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
value to intern the array type. There is still one evaluator:

- **Function and module:** `SemanticContext::evaluate_constant` (with its helpers
  `const_value` and `const_expression`) in `src/semantic_gate/constants.rs`. The
  loop that drives it, now at the top of `fold_constants`, moves into one
  crate-visible function in the same module that returns the folded literals.
- **Caller for lengths:** `LoweringContext::lower_module_with_metadata` in
  `src/hir/lowering/module.rs`, after it has lowered the `const` items and before
  it lowers any type that names a length.
- `fold_constants` keeps calling that same function for value substitution.

Lowering does not fold, negate or range-check constant expressions itself. It
only checks that the returned literal is an integer from 1 up to the limit above.

Two consequences for the implementation card: `const` items must be lowered in a
pre-pass ahead of struct fields and signatures, and graph lowering must keep the
constants of earlier modules available, because a length may name one.

## Failures

Unknown or private constant: the existing qualified-constant diagnostics.
Overflow, division by zero and cycles: the evaluator's existing diagnostics,
reported once. A non-integer constant or a value below 1: one new additive
catalog key in both languages, with an existing `DiagnosticCode`.

## Baseline effect and estimate

Named lengths are rejected today, so no existing corpus program uses one. No
existing `ast`, `ir`, `run` or `check` record should change; a change to one is a
stop. New fixtures enter through a successor baseline.

Estimate: one card.
