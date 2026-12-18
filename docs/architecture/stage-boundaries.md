# MOD-05 Stage Boundaries

This note records the stage contracts introduced by MOD-05 under
`OD-MOD-BC-05-VALIDATED-HIR-01` and amendment
`OD-MOD-BC-05-VALIDATED-HIR-01-A1`.

## Lexer

- Input: source text.
- Output: lexer tokens or a lexer diagnostic.
- Owner: `lexer`.
- Boundary: lexical failures remain owned by the lexer and are classified by
  the existing message/driver path.

## Parser

- Input: lexer tokens.
- Output: AST or a parser diagnostic.
- Owner: `parser`.
- Boundary: parse failures remain parser-owned; no MOD-05 behavior change.

## HIR lowering

- Input: AST and module-loading context.
- Output: `hir::LoweredModule` carrying the HIR module, callable metadata,
  builtin provenance and native-test metadata.
- Owner: `hir`.
- Boundary: lowering does not decide final semantic validity.

## Semantic gate

- Input: `LoweredModule`, type registry, callable registry, capability policy
  and I/O gate.
- Output: `semantic_gate::ValidatedHir` or `Vec<Diagnostic>`.
- Owner: `semantic_gate` is the sole constructor authority. `ValidatedHir` has
  private fields, a `pub(super)` constructor, no `Clone`, no setters and no
  mutable access.
- Boundary: `check_lowered_module_for_codegen` consumes the semantic context
  after one complete validation pass and transfers the checked values to the
  codegen boundary.

## Codegen

- Input: owned `semantic_gate::ValidatedHir`.
- Output: `CodegenArtifact` or an internal codegen error.
- Owner: `codegen` owns LLVM emission; `compile_validated` performs no semantic
  validation. The existing `compile_lowered*` functions remain defensive
  wrappers for direct library callers and preserve their signatures, messages
  and diagnostics.
- Contract: `codegen_contract::CodegenBackend` remains contract-only under
  D-MOD-4; LLVM does not implement it in MOD-05.
- Dependency note: the `codegen -> semantic_gate` edge remains intentionally;
  codegen consumes the previous stage's validated output and its defensive
  wrappers. A `ValidatedHir` → `CodegenInput` adapter is deferred to FUT-40
  together with any real `CodegenBackend` implementation (D-MOD-4); adding it
  would create a production edge into `codegen_contract`, which no production
  module has today.

## Production path

The driver performs:

```text
lower -> check_lowered_module_for_codegen -> F-ENTRY-001 check
      -> codegen::compile_validated
```

The `check` and `test` paths retain their existing plain-HIR validation calls.
Only the production compile path changes from validating and then defensively
revalidating to validating once and consuming `ValidatedHir`.
