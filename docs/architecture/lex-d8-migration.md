# LEX-D8 AST migration note

LEX-D8 is the approved LEX-BC Stage 1 CARD 1 AST API break described by RFC
`docs/architecture/rfc-lex-bc.md` section 6.1. Consumers matching AST enums must
now tolerate future variants (`#[non_exhaustive]`), construct spans on the
listed statement forms, and use the new record shapes:

- plain enum variants are `GenericVariant` records;
- variant payloads and pattern bindings are vectors;
- generic type parameters are `GenericParam` records;
- declaration visibility is carried by `is_public`.

`Block` is now `Stmt::Block { body, span }`. `Param`, `MatchArm`, and
`GenericVariant` also carry spans. HIR record fields and the meaning of the
compiler pipeline are unchanged. This note is for source/API consumers only;
it does not authorize P0-2, P0-3, or P0-4 behavior.
