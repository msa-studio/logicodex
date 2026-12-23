# LEX-D8 AST migration note

LEX-D8 is the approved LEX-BC Stage 1 CARD 1 AST API break described by RFC
`docs/architecture/rfc-lex-bc.md` section 6.1. Consumers matching AST enums must
now tolerate future variants (`#[non_exhaustive]`), construct spans on the
listed statement forms, and use the new record shapes:

- plain enum variants are `GenericVariant` records;
- variant payloads and pattern bindings are vectors;
- generic type parameters are `GenericParam` records;
- declaration visibility is carried by `is_public`.

The RFC field migrations are recorded as before/after pairs:

```text
before: ast::Stmt::Block(Vec<Stmt>)
after:  ast::Stmt::Block { body: Vec<Stmt>, span: Span }
before: listed statement variants had no span
 after: listed Use/HardwareDecl/HardwareZone/ExprStmt/While/Loop/For/Block/
        EnumDecl/UnsafeBlock/Match/IndexAssign/Service variants carry span: Span
before: StructDecl/EnumDecl/GenericEnumDecl/GenericFunction had no is_public
 after: those declarations carry is_public: bool
before: EnumDecl.variants: Vec<String>
after:  EnumDecl.variants: Vec<GenericVariant>
before: GenericVariant.payload: Option<Type>
after:  GenericVariant.payload: Vec<Type>
before: GenericVariant had no span
after:  GenericVariant carries span: Span
before: MatchPattern::Variant.binding: Option<String>
after:  MatchPattern::Variant.bindings: Vec<String>
before: GenericFunction/GenericEnumDecl.type_params: Vec<String>
after:  those fields are Vec<GenericParam>
before: GenericParam { name: String }
after:  GenericParam { name: String, kind: GenericParamKind, span: Span }
before: GenericParam kind was implicit
after:  #[non_exhaustive] GenericParamKind currently has Type only
before: MatchArm had no span
after:  MatchArm carries span: Span
before: Param had no span
after:  Param carries span: Span, starting at mode or name
before: frozen AST/HIR enums were exhaustively matchable
after:  RFC-listed AST/HIR enums are #[non_exhaustive]
```

`GenericEnumDecl.span` is intentionally unchanged and still covers only the
`enum` keyword and name. HIR record fields and the meaning of the compiler
pipeline are unchanged. This note is for source/API consumers only; it does
not authorize P0-2, P0-3, or P0-4 behavior.

`Block` is now `Stmt::Block { body, span }`. `Param`, `MatchArm`, and
`GenericVariant` also carry spans. HIR record fields and the meaning of the
compiler pipeline are unchanged. This note is for source/API consumers only;
it does not authorize P0-2, P0-3, or P0-4 behavior.
