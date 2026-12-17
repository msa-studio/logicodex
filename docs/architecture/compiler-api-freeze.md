# CPB-3 Compiler API Freeze

Status: `FROZEN_ACCEPTED` — CPB-3 freeze formally accepted under owner decision `OD-STAGE-B-FINAL-ACCEPTANCE-01` (PR #194, merge `5c6dc80aa1e18f594fd3180379ec20bff1fcb40c`). Formerly `CANDIDATE_PREPARED_NOT_FORMALLY_FROZEN`; the candidate wording below is retained as historical provenance.

This document was prepared as the PR-30 CPB-3 evidence package. It does not supersede the master roadmap and does not authorize release. Stage B, MEM-B and CPB-3 are closed per `docs/architecture/current-authority.md`; deferred scope remains deferred.

## Authority and sequencing

- Sole roadmap authority: `docs/architecture/master-roadmap.md`.
- Current execution authority: `docs/architecture/current-authority.md`.
- Stage B decision/PR plan: `docs/governance/stage-b-master-decisions-and-pr-plan.md`, PR-30 / CPB3-1.
- Replan: `docs/governance/stage-b-remaining-work-replan-r2.md`, sections 6.2 and PR-30 card.
- Memory model remains M13 core + M00 fixed-capacity inline storage under D10/D11.
- PR-29 MEM-B closure precedes PR-30 closure; both share one consolidated D19 audit.

## Frozen candidate identity

- Technical source candidate: `4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9`.
- Current governance worktree: `c376d7b1a5dc615ddd30e32383e66eb92d8c627d`.
- The two identities are intentionally separate: technical source provenance versus current governance/evidence candidate. Any production-source change requires a new technical candidate and impact revalidation.

## Public API surface under review

The following paths are public modules from `src/lib.rs` and are the CPB-3 candidate surface. The freeze test must compile against these names and fail when a listed item is removed or its public signature changes.

### Lexer input

- `logicodex::lexer::Token`
- `logicodex::lexer::TokenKind`
- `logicodex::lexer::Lexicon`
- `logicodex::lexer::Lexer<'a>`
- `Token::new(kind, lexeme, line, column)`
- `Lexicon::embedded()`
- `Lexer::new(source, &lexicon)`
- `Lexer::tokenize() -> Result<Vec<Token>, LexError>`

Source authority: `src/lexer.rs` lines 15–16, 142–150, 200–207, 461–482.

### Parser entry

- `logicodex::parser::CompilerPipeline`
- `logicodex::parser::Parser`
- `logicodex::parser::ParseError`
- `Parser::new(tokens: Vec<Token>) -> Parser`
- `Parser::with_pipeline(CompilerPipeline) -> Parser`
- `Parser::parse() -> Result<logicodex::ast::Program, ParseError>`

Source authority: `src/parser.rs` lines 16–40, 49–72, 74–95, 115.

### AST

- `logicodex::ast::Program`
- `logicodex::ast::Stmt`
- `logicodex::ast::Expr`
- `logicodex::ast::Type`
- `logicodex::ast::Param`
- `logicodex::ast::ParamMode`
- `logicodex::ast::BinaryOp`

Source authority: `src/ast.rs` public definitions.

### Canonical HIR

- `logicodex::hir::ModuleAst`
- `logicodex::hir::ItemAst`
- `logicodex::hir::FunctionAst`
- `logicodex::hir::BlockAst`
- `logicodex::hir::ExprAst`
- `logicodex::hir::StmtAst`
- `logicodex::hir::TypeAst`

Source authority: `src/hir.rs` public definitions. `semantic_gate` remains the sole Meaning Authority; HIR is the canonical execution path.

### Diagnostics and identity

- `logicodex::span::Diagnostic`
- `logicodex::span::DiagnosticCode`
- `logicodex::span::Severity`
- `logicodex::span::Span`
- `logicodex::span::Spanned<T>`
- `logicodex::messages::MessageClass`
- `logicodex::messages::Catalog`
- `logicodex::messages::placeholders`
- `logicodex::messages::LANG_MS`
- `logicodex::messages::LANG_EN`

Diagnostic identity remains governed by `docs/governance/stage-b-diagnostic-identities.json`; catalog text is data, not semantic authority.

### Module loader

- `logicodex::module_loader::LoadedModule`
- `logicodex::module_loader::ModuleGraph`
- `logicodex::module_loader::LoadError`
- `logicodex::module_loader::ParseFn<'a>`
- `library_roots()`
- `resolve_module_path(base_dir, module)`
- `load_graph(root_file, parse)`

### Codegen handoff

- `logicodex::codegen::CodegenOptions`
- `logicodex::codegen::CodegenArtifact`
- `logicodex::codegen::HOSTED_RUNTIME_FAILURE_STATUS`
- `logicodex::codegen::INDEX_OOB_FAILURE_FN`
- `logicodex::codegen::TEXT_CAPACITY_FAILURE_FN`
- `logicodex::codegen_contract::CodegenInput<'a>`
- `logicodex::codegen_contract::CodegenBackend`

LLVM is the sole production backend. No second backend or Stage C FFI contract is introduced by this candidate.

## Exception OD-MOD-BC-A-MOD-1 (D-MOD-8) — 2026-12-17

Owner-approved CPB-3 freeze exception for MOD-LV1 (and MOD-LV2) under `OD-MOD-BC-A-MOD-1`, Part II section 3 (D-MOD-8). Freeze rows touched by MOD-LV1:

| Frozen item | Change |
|---|---|
| `logicodex::parser::CompilerPipeline` | Sole variant renamed `CompilerPipeline::V130` → `CompilerPipeline::Hir`. The type, `Default`, `FromStr` accepted spellings, and `Parser::with_pipeline(CompilerPipeline)` are unchanged. |
| `logicodex::parser::CompilerPipeline` (`impl FromStr`) — MOD-LV2, 2026-12-17 (`OD-MOD-BC-LV2-RETIREMENT-01`) | `impl std::str::FromStr for CompilerPipeline` removed together with the CLI `--pipeline` selector; its only error key `parser.unrecognized_pipeline` is retired. `Default` and `Parser::with_pipeline(CompilerPipeline)` are unchanged. |

No other frozen item changes. The `codegen::compile_v130*` renames and the deletion of `codegen::compile_v130` and `PLAIN_HIR_CODEGEN_RETIRED` are not frozen rows; they are listed in the MOD-LV1 owner card.

## Compatibility rules

1. Listed public paths and signatures remain source-compatible through MOD-BC unless an owner-approved RFC supersedes this freeze.
2. Re-exports or façade paths are required for later internal modularization.
3. Removing, renaming, narrowing visibility, or changing a listed signature is a CPB-3 compatibility failure.
4. Adding new public APIs is outside this candidate and requires explicit governance.
5. `semantic.rs::Analyzer` remains `LegacyReferenceOnly`; it is not a competing public semantic path.
6. `LayoutEngine` remains the sole target-sensitive layout authority.

## Validation contract

`tests/cpb3_api_freeze.rs` must:

- compile-use every listed public module/API group;
- exercise lexer → parser entry on a minimal source;
- construct/read an AST value;
- instantiate/read representative HIR and diagnostic types;
- resolve module-loader function/type signatures;
- compile-use the codegen handoff types/constants;
- fail closed if the public surface is removed or renamed;
- avoid claiming semantic or runtime qualification from type presence alone.

## Limitations

- Historical: this record was prepared as a candidate; the freeze is now accepted (see Status above).
- Historical (pre-acceptance): D19/`OD-STAGE-B-FINAL-ACCEPTANCE-01` supersedes the blocking-provenance statement in this item for the accepted closure. The local audit environment then reported LLVM `23.1.6`; the historical PR-27 evidence contract references LLVM `23.1.7`. The mismatch is a blocking provenance dependency for D19 until HambaAdy supplies or verifies the pinned 23.1.7 environment, or an owner-authorized targeted reconciliation is recorded.
- Historical (pre-acceptance): the candidate did not itself close MEM-B, Stage B, PR-29 or PR-30; closure was recorded separately under `OD-STAGE-B-FINAL-ACCEPTANCE-01`.
- Reconciliation under `OD-STAGE-B-TECHNICAL-ACCEPTANCE-RESET-01` (2026-12-15): the LLVM `23.1.6`/`23.1.7` statement above is a historical observation. Stage B qualification accepts any LLVM 23.1.x; the binary under review links `23.1.7`. The inventory was mechanically verified against `src/` (52 items, none missing) and against the in-force `CPB3-1` contract categories; see `docs/governance/stage-b-cpb3-predecessor-compat-20261215.json`. Four listed items that the freeze test did not yet use (`ParseError`, `BinaryOp`, `TypeAst`, `CodegenBackend`) are now used by `tests/cpb3_api_freeze.rs`.
