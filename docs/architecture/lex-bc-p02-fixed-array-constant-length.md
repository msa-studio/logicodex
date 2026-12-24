# LEX-BC P0-2: Fixed-Array Constant Length Design Note

**Status:** Owner decision required; design only. No implementation in P0-2.

## AST change

Add an explicit constant-length node to the array type syntax rather than storing a resolved `usize` directly:

```rust
TypeAst::Array {
    element: Box<TypeAst>,
    len: ArrayLengthAst,
}

enum ArrayLengthAst {
    Literal(u64),
    Constant(String),
}
```

The source spelling and span must remain available for diagnostics. `ArrayLengthAst::Constant` names a constant in the defining module; a qualified imported constant is resolved by the existing module-name resolver before HIR lowering. The AST must not evaluate the expression or silently convert an arbitrary integer expression into a length.

## Lowering change

Lowering resolves `ArrayLengthAst` after declaration and module constant resolution, then creates the existing fixed-array HIR/type representation with the checked `usize` length. The lowering path must reject an unresolved name, a private imported constant, a non-integer constant, or a value outside the target platform's `usize` range. Constant cycles remain a semantic error. No new `SemanticContext` public field is needed: the resolved length travels in the existing type/HIR node.

The semantic gate continues to validate array element types and array operations. It must not recompute a length from source text. Codegen receives the already-resolved fixed length through the existing type registry.

## Where length is computed

The authoritative computation belongs at the AST-to-HIR type-lowering boundary, after the module graph's defining-module name resolution and before fixed-array layout interning. The type registry stores the resulting length for layout/codegen consumers; semantic checks consume that stored length.

## Owner decision required

The owner must decide whether array lengths may reference only a single constant name (`[T; N]`) or may use a restricted integer constant expression (`[T; N + 1]`). This note deliberately does not implement either choice. The owner decision is also required for whether a public imported type may expose a private length constant.
