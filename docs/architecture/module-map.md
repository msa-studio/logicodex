# Logicodex Module Map (MOD-13)

## Purpose and status

This is a **navigation document only**. It is never authority (LMAMS §9.3 rule 12, `docs/architecture/module-architecture-standard.md`). It does not override RFCs, governance records, `docs/architecture/current-authority.md`, live source or executable tests. If this map disagrees with them, they win and this map must be corrected.

The map was written for MOD-13 on branch `mod/13-implementation-20261221`. It follows `OD-MOD-BC-13-BOUNDARY-01` §4 (`docs/governance/mod-bc-owner-decision-13-boundary-20261221.md`). Where a fact could not be observed, it is marked **[unavailable]**.

## Sources and method

| Source | Used for |
|---|---|
| `docs/governance/mod-bc-owner-decision-13-boundary-20261221.md` | Scope, Q1 visibility rule, Q2 exceptions, Q3 layer table, §4 map contents |
| `docs/architecture/module-architecture-standard.md` | LMAMS §9 copy (file roles, rules, §9.4 change placement) |
| `docs/governance/mod-bc-13-headers-packet-20261221.md` and the committed `//!` headers in `src/**` | Responsibility and extension point (headers are quoted or paraphrased from the committed files) |
| `tests/architecture_fitness.rs` (`LAYERS`, `UNLAYERED`) | Layer table |
| `research/mod_bc/allowed-edges.json` | Allowed top-level production and test dependencies |
| `src/**` module declarations and `pub` items | Interfaces kept |
| `tests/**`, inline `#[cfg(test)]` modules | Tests |

Conventions:

- "Allowed dependencies" at subsystem level are the top-level edges recorded in `research/mod_bc/allowed-edges.json`, which `live_production_edges_match_allowed_baseline` ratchets. Dependencies between children inside one subsystem are **not** enforced by any test; they are given from observation only.
- "Interfaces kept" lists items still `pub` or `pub(crate)` after MOD-13 narrowing, with the reason. The Q1 rule: keep `pub` only for the CPB-3 frozen surface or a path used by an in-repo consumer (`tests/`, `benches/`, `src/main.rs`, `src/cli/**`, `fuzz/`, `build.rs`, doctests). Where the exact consumer was not traced per item, the reason says so.
- Tests named are files that exist under `tests/` or inline modules in `src/`. A test is listed only if it imports or exercises the subsystem; it is not a statement of full coverage.

## Layer table (L0–L4)

Source: **`tests/architecture_fitness.rs`**, constants `LAYERS` (17 entries) and `UNLAYERED` (5 entries), enforced by `live_production_edges_respect_layers` and `layer_rule_flags_upward_edges_and_skips_exceptions`. The table below is the owner table from `OD-MOD-BC-13-BOUNDARY-01` Q3, reproduced unchanged:

| Layer | Modules |
|---|---|
| L4 | `main.rs`, `cli/` |
| L3 | `driver` |
| L2 | `lexer`, `parser`, `hir` lowering, `semantic_gate`, `codegen` (with `codegen/target/`), `module_loader`, `ffi` bindings, `lod`, `package` |
| L1 | `ast`, `hir` model, `types`/`layout`, `abi` |
| L0 | `span`, `messages` |

Rule: every production edge must point to the same or a lower layer. Modules absent from the table (`os`, `tier2`, `semantic`, `contract_metadata`, `codegen_contract`) are **unlayered exceptions**. Only the edge ratchet applies to them. Assigning them is post-MOD-BC work.

The test's per-node assignment (top-level graph nodes), as written in `LAYERS`:

| Node | Layer | Node | Layer |
|---|---|---|---|
| `main` | 4 | `lod` | 2 |
| `cli` | 4 | `package` | 2 |
| `driver` | 3 | `ast` | 1 |
| `lexer` | 2 | `types` | 1 |
| `parser` | 2 | `abi` | 1 |
| `hir` | 2 | `span` | 0 |
| `semantic_gate` | 2 | `messages` | 0 |
| `codegen` | 2 | | |
| `module_loader` | 2 | | |
| `ffi` | 2 | | |

Unlayered (`UNLAYERED`): `os`, `tier2`, `semantic`, `contract_metadata`, `codegen_contract`.

### How `hir` is treated

The fitness graph is built from **top-level modules**, so `hir` is a single node. That node takes the layer of its highest part: `hir/lowering/` is L2, so `hir` is L2 in `LAYERS`. The owner table keeps its split: the `hir` **model** (`hir/model.rs`) is L1 and the `hir` **lowering** (`hir/lowering/`) is L2. The model is not a separate graph node and is not listed separately in `LAYERS`. This map does not change the owner table. This explanation matches the doc comment above `LAYERS` in the test.

## MOD-BC subsystems

Subsystem-level allowed dependencies (production, from `research/mod_bc/allowed-edges.json`):

| Subsystem | Allowed production dependencies | Allowed test-only dependencies |
|---|---|---|
| `lexer` | `messages` | none recorded |
| `parser` | `ast`, `lexer`, `messages`, `span` | `lexer` |
| `hir` | `abi`, `ast`, `module_loader`, `span`, `types` | `abi` |
| `semantic_gate` | `ast`, `ffi`, `hir`, `messages`, `span`, `types` | `ast`, `ffi`, `hir`, `lexer`, `parser`, `types` |
| `codegen` | `ast`, `ffi`, `hir`, `messages`, `os`, `semantic_gate`, `span`, `types` | `ffi`, `hir`, `os`, `span`, `types` |
| `driver` | `ast`, `codegen`, `ffi`, `hir`, `lexer`, `lod`, `messages`, `module_loader`, `os`, `parser`, `semantic_gate`, `span`, `tier2`, `types` | none recorded |
| `cli` | `driver`, `messages`, `os` | none recorded |
| `types` | `abi`, `span` | `span` |
| `abi` | none | none recorded |

Note: LMAMS §9.3 rule 5 describes `cli → (lexer, parser, hir, semantic_gate, codegen)`. The observed edge for `cli` is `driver`, `messages`, `os` only; `driver` fans out to the pipeline stages. The baseline file is the observed truth.

### lexer

`src/lexer.rs` is the coordinator (20 lines). Children are private (`mod`), so nothing outside `lexer` can name them. The coordinator re-exports `LexError`, `Lexicon`, `Lexer`, `Token`, `TokenKind`.

Subsystem tests: inline `src/lexer/tests.rs` (1 `#[test]`); integration tests that import `logicodex::lexer` include `tests/cpb3_api_freeze.rs`, `tests/v2_dictionary_identity.rs`, `tests/diag_identity_freeze.rs`; `tests/lexer_parser_test.rs` drives the binary (`CARGO_BIN_EXE`) instead. Child-specific tests: **[unavailable]**; none observed per child.

| Path | Responsibility | Allowed dependencies | Interfaces kept (reason) | Extension point |
|---|---|---|---|---|
| `lexer.rs` | Coordinator: declares children, re-exports | children; none external observed | `pub use` of `LexError`, `Lexicon`, `Lexer`, `Token`, `TokenKind` (CPB-3 frozen surface via `cpb3_api_freeze`; also used by `parser`, `driver`, `fuzz/`, tests) | Re-export new public lexer types only with an owner decision |
| `lexer/token.rs` | `Token`, `TokenKind`, string conversion, `Display`; pure data | none observed | `pub enum TokenKind`, `pub struct Token`, `Token::new` (CPB-3, `cpb3_api_freeze`) | Add new token kinds here and in the dictionary together |
| `lexer/lexicon.rs` | `Lexicon`: loads embedded or `--dict` dictionary; lexeme and alias mapping | `messages` (via `LexError`) | `pub struct Lexicon`, `Lexicon::from_path`, `Lexicon::embedded` (CPB-3; used by tests) | New dictionary formats |
| `lexer/scanner.rs` | `Lexer`: cursor and `tokenize()` loop | `Lexicon`, `token`, `literals`, `error` (siblings) | `pub struct Lexer`, `Lexer::new`, `Lexer::tokenize` (CPB-3) | New punctuation dispatch |
| `lexer/literals.rs` | Numeric and string literal scanning (`Lexer` methods), suffix rules | siblings | no item `pub` outside the module observed | New literal forms |
| `lexer/error.rs` | `LexError`; messages rendered via `crate::messages` | `messages` | `pub enum LexError` (re-exported; used by `driver`, `parser`) | New failures as variants with message keys |
| `lexer/tests.rs` | Unit tests (`cfg(test)`) | `Lexicon` with `dict/core_map.json` | none | Add cases; do not rewrite assertions |

### parser

`src/parser.rs` (163 lines) is the coordinator: `CompilerPipeline`, `ParseError`, `Parser`, nesting limit. Grammar lives in private children. An inline `mod tests` is in `parser.rs`.

Subsystem tests: inline `parser.rs::tests`; `tests/cpb3_api_freeze.rs`, plus pipeline tests that import `logicodex::parser` (e.g. `tests/p0_type_checking.rs`, `tests/generics_core.rs`); `tests/lexer_parser_test.rs` and `tests/parser_nesting_limit.rs` drive the binary (`CARGO_BIN_EXE`), which reaches the parser through `driver`.

| Path | Responsibility | Allowed dependencies | Interfaces kept (reason) | Extension point |
|---|---|---|---|---|
| `parser.rs` | Coordinator; owns types and nesting limit | `ast`, `lexer`, `span`, `messages`; child modules | `pub enum CompilerPipeline`, `pub enum ParseError`, `pub struct Parser` (CPB-3, `cpb3_api_freeze`) | New grammar goes in the matching child |
| `parser/cursor.rs` | Construction, token navigation, layout, terminators, nesting guard | `use super::*` | `Parser::new`, `Parser::with_pipeline` (`pub`; CPB-3) | Cursor primitives only; no productions |
| `parser/declarations.rs` | `parse()` entry; struct, enum, extern, use, hardware, test, function items | `use super::*` | `Parser::parse` (`pub`; CPB-3) | New item kinds |
| `parser/statements.rs` | let, control flow, match, assignment, unsafe, actor, service, blocks | `use super::*` | none `pub` observed | New statement forms |
| `parser/expressions.rs` | Precedence ladder, postfix, literals, calls | `use super::*` | none `pub` observed | New operators at the matching precedence level |
| `parser/type_syntax.rs` | `parse_type`, generic type-parameter lists | `use super::*` | none `pub` observed | New type forms |

### hir

`src/hir.rs` (85 lines) is the coordinator: module wiring, re-exports and `LoweringContext` diagnostic helpers. Children `builtins`, `context`, `lowering`, `model`, `symbols`, `walk` are private. There is no `hir/lowering.rs`; lowering is a directory (`hir/lowering/`) with its own `mod.rs`.

Layering: `hir` is L2 as a graph node; `model.rs` is L1 and `lowering/` is L2 (see "How `hir` is treated").

Subsystem tests: inline `src/hir/tests.rs` (11 `#[test]`); `tests/cpb2_callable_metadata_boundary.rs`, `tests/cpb2_callable_closure.rs`, `tests/no_unknown_after_gate.rs`, `tests/m13_pass_modes.rs`, `tests/cpb3_api_freeze.rs`, `tests/p0_type_checking.rs`, `tests/generics_core.rs`, `tests/generic_option_result.rs`, and others importing `logicodex::hir`.

| Path | Layer | Responsibility | Allowed dependencies | Interfaces kept (reason) | Extension point |
|---|---|---|---|---|---|
| `hir.rs` | L2 (node) | Coordinator; re-exports; `LoweringContext` diagnostic helpers | `abi`, `ast`, `span`, `types`; children | `pub use context::LoweringContext`; `pub use model::{…}` (the HIR and `*Ast` node types: CPB-3 re-exports `BlockAst`, `ExprAst`, `FunctionAst`, `ItemAst`, `ModuleAst`, `StmtAst`, `TypeAst` are asserted by `cpb3_api_freeze`; the rest are used by `semantic_gate`, `codegen`, `driver`, tests); `pub use symbols::{LocalId, SymbolId, SymbolTable}`; `pub use walk::monomorphize`; `pub(crate) use builtins::{IO_RESULT_INSTANCE, MATCH_PAYLOAD_PREFIX}` (crate-internal use) | Public surface changes need an owner decision |
| `hir/const_eval.rs` | L2 | One constant evaluator: declaration ordering, cycles, integer arithmetic, type agreement and range checks; returns typed errors without creating diagnostics | `hir::model`, `span`, `types` | `pub(crate) evaluate_constants`, `ConstError`, `ConstErrorKind`, `integer_fits` (used by `semantic_gate` and HIR lowering) | Constant evaluation |
| `hir/model.rs` | L1 | Data model: AST-level (`*Ast`) and HIR node types only | `ast`, `types`, `span` (observed imports) | `pub` node types, re-exported by `hir.rs` | New language nodes added here first, then lowering and `semantic_gate` |
| `hir/context.rs` | L2 | `LoweringContext`: mutable lowering state and enum annotation checks | `use super::*` | `pub struct LoweringContext` (consumers: `driver`, tests) | Shared lowering state |
| `hir/symbols.rs` | L2 | `SymbolTable`: scopes, locals, callable signatures, visibility | `use super::*` | `pub struct SymbolTable`, `SymbolId`, `LocalId` and lookup/define methods (used by `semantic_gate` and tests) | New symbol kinds |
| `hir/builtins.rs` | L2 | Builtin names: IO error variants, match temp prefixes, builtin generic enum catalog; constants and lookups only | `use super::*` | `pub(crate)` constants `IO_RESULT_INSTANCE`, `MATCH_PAYLOAD_PREFIX` (used outside `hir`; exact users not traced) | New builtins |
| `hir/walk.rs` | L2 | Monomorphization walk: `monomorphize()` entry and AST item traversal | `ast`, `hir` | `pub fn monomorphize` (consumers: `driver`; `fuzz/` imports `hir`); `pub(in crate::hir)` walkers | Traversal only; type decisions stay in `lowering/generics.rs` |
| `hir/lowering/mod.rs` | L2 | Children registry, `pub(super)` modules sealed to `hir` | n/a | none (all `pub(super) mod`) | Add a lowering concern as one child file here |
| `hir/lowering/module.rs` | L2 | Module lowering entry points: programs, modules, items, tests, type resolution | siblings, `hir` | `LoweringContext` methods `lower_program`, `lower_program_with_metadata`, `lower_program_with_tests`, `lower_module_program`, `lower_module_program_with_metadata`, `lower_module_as_with_metadata`, `lower_module`, `lower_module_with_metadata` (`pub`; reached via the public `LoweringContext`; used by `driver` and tests) | New top-level item kinds |
| `hir/lowering/expressions.rs` | L2 | AST expressions to typed HIR expressions | siblings, `hir` | `pub(in crate::hir)` only | New expression forms |
| `hir/lowering/statements.rs` | L2 | AST statements to HIR statements; channel annotation diagnostics | siblings, `hir` | `pub(in crate::hir)` only | New statement forms |
| `hir/lowering/callables.rs` | L2 | Builtin callable registration, IO result returns, channel references | siblings, `hir` | `pub(in crate::hir)` only | New builtin callables |
| `hir/lowering/generics.rs` | L2 | Monomorphizer state, unification, instance naming, catalog diagnostics | siblings, `hir` | `pub(in crate::hir)` only | Type decisions for instantiation |
| `hir/lowering/matching.rs` | L2 | `match` rewritten onto `if` chains (syntactic only) | siblings, `hir` | `pub(in crate::hir)` only | New patterns |
| `hir/tests.rs` | n/a | Unit tests, `cfg(test)` | `use super::*` | none | Add cases |

Meaning checks do **not** belong in `hir`. `semantic_gate` is the Meaning Authority.

### semantic_gate

`src/semantic_gate.rs` (200 lines) is the sole Meaning Authority coordinator. Children are private `mod`s. Only `semantic_gate` constructs `ValidatedHir` (`ValidatedHir::new` is `pub(super)`). `tests/architecture_fitness.rs` (`sealed_semantic_gate_children_are_not_referenced_outside_the_gate`) fails if code outside `semantic_gate` names a child path.

Subsystem tests: inline `src/semantic_gate/tests.rs` (33 `#[test]`); `tests/semantic_authority_boundary.rs` (uses `compile_validated`); `tests/cpb2_callable_semantic_consumers.rs`, `tests/cpb2_assignment_return_compatibility.rs`, `tests/diag_span_coverage.rs`, `tests/p0_type_checking.rs`, `tests/numeric_contextual_width.rs`, `tests/numeric_contextual_agreement.rs`, `tests/float_arithmetic.rs`, `tests/diag_identity_freeze.rs`, `tests/architecture_fitness.rs`.

| Path | Responsibility | Interfaces kept (reason) | Extension point |
|---|---|---|---|
| `semantic_gate.rs` | Coordinator: validation entry points, re-exports | `pub fn validate_module`, `validate_lowered_module`, `validate_lowered_module_for_codegen`, `validate_lowered_module_with_gate`, `validate_lowered_module_tracing_lpe_types`, `validate_module_with_reporting` (used by `driver`, `codegen`, tests); `pub use` of `SemanticContext`, `IoGate`, `io_intrinsic_capability`, `IoCapability`, `IoGateViolation`, `IoGrants`, `TargetClass`, `LpeTypeObservation`, `AffineState`, `ValidatedHir` | New check = wire a child; never duplicate decisions in `codegen` or `hir` |
| `semantic_gate/context.rs` | `SemanticContext`: gate state, module check entry points dispatching to children | `pub struct SemanticContext`, `new`, `check_module`, `check_lowered_module`, `check_lowered_module_for_codegen` (used by tests and `driver`/`codegen`; exact consumers not traced per method) | Wire a new child check here |
| `semantic_gate/validated.rs` | `ValidatedHir`: proof artifact that a module passed the gate | `pub struct ValidatedHir` (consumed by `codegen`); `new` is `pub(super)`; `lowered`, `into_codegen_parts` are `pub(crate)` | Never add a public constructor |
| `semantic_gate/types.rs` | Value types, integer ranges, casts, field access, struct declarations, assignment targets | `pub(super)` methods only | Type rules |
| `semantic_gate/numerics.rs` | Literal fit, literal-polymorphic types, operators, implicit conversions | `pub struct LpeTypeObservation` (re-exported by the coordinator; used by tracing entry point); other methods `pub(super)` | Numeric rules (e.g. a new float width) |
| `semantic_gate/ownership.rs` | Affine state, moves, borrowed params, call pass modes | `pub enum AffineState` (re-exported); rest `pub(super)` | Ownership rules |
| `semantic_gate/control_flow.rs` | Blocks, statements, conditions, returns, loops, affine flow joins | `pub(super)` only (not enumerated individually) | Statement or expression rules |
| `semantic_gate/callables.rs` | Callable references, spawn targets, thread boundaries, channel sends, call-result use | `pub(super)` only | Callable rules |
| `semantic_gate/arrays.rs` | Array length, literal elements, constant index bounds | `pub(super)` only | Array rules |
| `semantic_gate/text.rs` | Owned text declarations, text arrays, capacity, text intrinsic specs | `pub(super)` only | Text rules |
| `semantic_gate/generics.rs` | Generic instance payload flow and affine copy rules | `pub(super)` only | Generic rules |
| `semantic_gate/hardware.rs` | Hardware variables: types, zone and accesses | `pub(super)` only | Hardware rules |
| `semantic_gate/ffi.rs` | Extern signature types and call safety through the FFI gatekeeper | `pub(super)` only; depends on `crate::ffi` | FFI rules |
| `semantic_gate/io.rs` | IO gate: capabilities, grants, target classes, IO intrinsic arguments | `pub enum TargetClass`, `pub struct IoGrants`, `pub struct IoGate`, `pub enum IoCapability`, `pub enum IoGateViolation`, `pub fn io_intrinsic_capability`, `IoGate::deny_all` (re-exported; used by `driver` and tests) | New IO intrinsics |
| `semantic_gate/metadata.rs` | Callable metadata integrity: builtin and canonical-constructor signatures | `pub(super)` only | New builtin signature rules |
| `semantic_gate/tests.rs` | Unit tests, `cfg(test)` | none | Add cases |

Allowed dependencies for all children: the subsystem set above (`ast`, `ffi`, `hir`, `messages`, `span`, `types`), plus sibling children through `SemanticContext`. Which child imports which sibling is **not enforced** and was not traced.

### codegen

`src/codegen.rs` (291 lines) is the coordinator: entry points, `CodegenOptions`, `CodegenArtifact`, the failure constants, re-exports. Child modules are private. Children `extend LlvmCompiler` by concern through `use super::*`. Codegen has no semantic policy; it consumes `ValidatedHir` (LMAMS §9.3 rule 4).

Subsystem tests: inline `src/codegen/tests.rs` (20 `#[test]`); `tests/llvm23_codegen_api.rs`, `tests/cpb3_api_freeze.rs`, `tests/m13_owned_text.rs` (import `logicodex::codegen`); `tests/wasm_codegen.rs` and `tests/llvm23_target_contract.rs` (import `logicodex::os`, target-related); `tests/codegen_target_policy.rs` (a source scan; its exact rule was not traced); `tests/p1b3_array_codegen_barrier.rs` and `tests/mod_bc_equivalence.rs` (drive the binary).

| Path | Responsibility | Interfaces kept (reason) | Extension point |
|---|---|---|---|
| `codegen.rs` | Coordinator | `pub struct CodegenOptions`, `CodegenArtifact`; `pub const HOSTED_RUNTIME_FAILURE_STATUS`, `INDEX_OOB_FAILURE_FN`, `TEXT_CAPACITY_FAILURE_FN` (CPB-3, `cpb3_api_freeze`); `pub trait CodegenBackend`; `pub fn compile_lowered`, `compile_lowered_with_gate`, `compile_validated`; `pub use` of `LlvmCompiler`, `index_oob_emergency_record`, `runtime_emergency_record`, `MemoryIntegrityPlan`, `PhysicalMemoryAccessPlan`, `basic_type_fn_type`, `wrap_width_int_type` (used by `driver` and tests such as `llvm23_codegen_api`) | New entry points need an owner decision |
| `codegen/context.rs` | `LlvmCompiler` state and construction | `pub struct LlvmCompiler`, `with_callables` | Per-compilation state |
| `codegen/types.rs` | HIR and primitive types to LLVM types | `pub fn basic_type_fn_type`, `wrap_width_int_type` (re-exported) | New type kinds |
| `codegen/numerics.rs` | bool and i64 conversion, float arithmetic, numeric casts, width wrapping | none `pub` outside the crate observed | New numeric types |
| `codegen/expressions.rs` | HIR expressions: literals, locals, operators, casts, results, options, fields, concurrency primitives | none | New expression kinds |
| `codegen/statements.rs` | Blocks and statements; dispatch to expression and control-flow emitters | none | `emit_hir_stmt` for new statement kinds |
| `codegen/control_flow.rs` | `if`, `while`, `loop` into basic blocks | none | Branching structure |
| `codegen/calls.rs` | HIR call expressions to LLVM calls (callee resolution) | none | Callee resolution |
| `codegen/functions.rs` | Declares and emits HIR functions, extern functions, native entry wrapper | none | `predeclare_callables` for new callable kinds |
| `codegen/abi.rs` | Extern and runtime function declarations; ABI bit-width conversion | none | Calling-convention rules |
| `codegen/aggregates.rs` | Array and struct lowering; bounds guards | none | New aggregate shapes |
| `codegen/text.rs` | Text value lowering | none | New text operations |
| `codegen/io.rs` | Hosted I/O intrinsic lowering over target-selected syscalls | none | I/O intrinsics |
| `codegen/failure.rs` | Runtime failure codes, emergency records, failure functions | `pub fn index_oob_emergency_record`, `runtime_emergency_record` (re-exported) | New failure kinds |
| `codegen/memory.rs` | Memory integrity and physical-access plans, hardware zones, volatile MMIO | `pub struct MemoryIntegrityPlan`, `PhysicalMemoryAccessPlan` (re-exported; used by `driver`) | Hardening policies |
| `codegen/target/mod.rs` | Target policy dispatch by enum match | `pub(super)` / `pub(in crate::codegen)` only | New target = one variant + one file |
| `codegen/target/linux_x86_64.rs` | Linux x86_64 hosted policy: syscall numbers, inline-asm emitters | `pub(super) mod`; sole home for these platform specifics | Hosted-target specifics |
| `codegen/target/freestanding.rs` | Freestanding policy: failure body traps with no syscall | none | Bare-metal lowering |
| `codegen/target/wasm.rs` | Wasm policy: fail-closed failure actions (4-line file) | none | Wasm-specific lowering |
| `codegen/tests.rs` | Unit tests, `cfg(test)` | none | Add cases |

Allowed dependencies: subsystem set above. OS syscalls and failure actions belong under `codegen/target/` (LMAMS §9.3 rule 8). The MOD-12 source scan and `tests/architecture_fitness.rs` header test cover that area; the MOD-12 scan's exact script path is **[unavailable]** in this map.

### driver and render

`src/driver.rs` (1,409 lines) is the L3 coordinator for `check`, `build` and `test`. `src/driver/render.rs` (74 lines) renders diagnostics. `driver.rs` exceeds the LMAMS 300-line coordinator band; it is a pre-existing size signal, and splitting it is not part of MOD-13.

Tests: inline `driver.rs::io_gate_tests`; about 99 `CARGO_BIN_EXE` uses under `tests/` run the binary, which dispatches through `driver` (e.g. `tests/e2e_pipeline.rs`, `tests/b_q1_check_implies_compile.rs`, `tests/diagnostics_fail_fast.rs`, `tests/mod_bc_equivalence.rs`). Direct `logicodex::driver` imports are rare (`DiagnosticLanguage`, `Profile`).

| Path | Responsibility | Allowed dependencies | Interfaces kept (reason) | Extension point |
|---|---|---|---|---|
| `driver.rs` | Orchestrates parse, lowering, gate, codegen, link; owns profile and diagnostic policy | subsystem set above | `pub enum Profile` (+`Profile::parse`), `pub fn compile`, `report_check`, `validate_file`, `run_native_tests`, `self_check`, `print_tokens`, `is_catalog_failure`; `pub use render::DiagnosticLanguage`, `report::Output` (consumed by `src/cli/mod.rs` and tests) | New pipeline stage wiring; profile policy |
| `driver/render.rs` | Language selection and span-aware formatting of catalog diagnostics | `messages`, `span` (observed) | `pub enum DiagnosticLanguage`, `DiagnosticLanguage::parse` | New output languages |
| `driver/report.rs` | Output options of `compile` and `check`; time of each step for `--timings` | `os` | `pub struct Output` | New steps |

### cli

`src/cli/mod.rs` (250 lines) is the clap front end for the binary only, with `src/main.rs` (20 lines) as the L4 entry. Allowed dependencies: `driver`, `messages`, `os` (baseline). `library_sources_do_not_use_clap` in `tests/architecture_fitness.rs` keeps clap out of the library.

| Path | Responsibility | Interfaces kept | Tests | Extension point |
|---|---|---|---|---|
| `src/main.rs` | Start the program, call the CLI, return status | n/a (binary) | exercised by the `CARGO_BIN_EXE` integration tests | none |
| `src/cli/mod.rs` | Argument parsing and command dispatch; never compiler logic | binary-internal | `check_arm_reaches_semantic_gate` in `tests/architecture_fitness.rs`; other binary tests **[unavailable]** (not traced) | New subcommands in `Commands` |

### types / layout / callable

`src/types.rs` (888 lines) is outside MOD-BC restructuring except for its two children. `src/types.rs` declares `pub(crate) mod callable;` and `pub mod layout;`; `src/lib.rs` also has `pub use types::layout;`.

| Path | Responsibility | Allowed dependencies | Interfaces kept (reason) | Tests | Extension point |
|---|---|---|---|---|---|
| `types/layout.rs` | Struct and enum layout engine: sizes, alignment, offsets from the type registry; pure computation | `types` registry; `span`, `abi` at the `types` level | `pub struct LayoutRequest`, `LayoutFieldRequest`, `LayoutEngine`, `TargetLayout`, `EnumLayout`, `EnumVariantLayout`, `LayoutRegistry`; `pub enum LayoutAttribute`, `Endian`, `EnumPayloadLayout`, `EnumReprAst`; `pub fn compute_struct_layout`, `TargetLayout::native`, `with_pointer_size`, `LayoutEngine::new`, `native` (used by tests and `codegen`; per-item consumer not traced); `pub(crate)` fields on `LayoutEngine` and `LayoutRegistry` | inline `layout.rs::tests`; `tests/layout_checked_arithmetic_inventory.rs`, `tests/f_txt_001_aggregate_text.rs`, `tests/m13_owned_text.rs`, `tests/m13_soundness_sweep.rs`, `tests/numeric_widths.rs` | Extend via `TargetLayout` or `LayoutAttribute` |
| `types/callable.rs` | `CallableSignature` data only (16 lines); no checks | `abi`, `types::TypeId` | `pub struct CallableSignature`, in a `pub(crate)` module; re-exported as `pub use crate::types::callable::CallableSignature` from `src/ffi.rs` (users: `codegen`, `ffi`, `semantic_gate`) | no dedicated test; covered through `tests/cpb2_callable_*.rs` | New signature fields (semantic_gate decides meaning) |

### abi

`src/abi.rs` (22 lines) is declared `pub(crate) mod abi;` in `src/lib.rs`. It holds plain data only: `pub enum CallingConvention`, `CallableSafety`, `SafetyContext` (`pub` items inside a crate-private module). Public reach is through `src/ffi.rs`: `pub use crate::abi::{CallableSafety, CallingConvention, SafetyContext}`. Allowed dependencies: none (baseline). Tests: no dedicated test; exercised through callable and FFI tests (`tests/cpb2_callable_closure.rs`, `tests/cpb2_ffi_span_propagation.rs`). Extension point: add new conventions or contexts as variants, then update every match.

## Q2 exceptions (explicitly not restructured by MOD-13)

Per `OD-MOD-BC-13-BOUNDARY-01` Q2 these modules are documented exceptions, unchanged in MOD-13. They keep their current visibility. Layer status is from `LAYERS` / `UNLAYERED`. Allowed production dependencies are from the edge baseline.

| Module | Layer | Reason (owner Q2 category) | Observed responsibility | Allowed deps (baseline) | Tests | Extension point |
|---|---|---|---|---|---|---|
| `tier2` | unlayered | Quarantine/lifecycle: per `code-lifecycle-inventory.md`, `src/tier2/` stays in place; `gate.rs` is reached by the driver, other files are compiled library surfaces used mainly by tests, kept until a separate owner decision | Streaming semantic compiler and capability fabric (8 files) | `ast`, `semantic` | `tests/capability_fabric.rs`, `tests/shard_topology.rs`, `tests/nr3_enforcement.rs` | None without an owner decision |
| `semantic` | unlayered | Lifecycle: `Analyzer::analyze` is `LegacyReferenceOnly`; `semantic_gate` is the authority | Legacy AST analyzer (`coercion`, `registry`, `type_checker`) | `ast`, `messages`, `types` | no integration test imports `logicodex::semantic` (inline tests **[unavailable]**, not traced) | None; reactivation needs an approved task or RFC |
| `ffi` | L2 | External FFI contract (`raylib_sys.rs` has 164 FFI declarations per the owner decision; count not re-verified here) | Callable registry, FFI gates, `math`, `raylib`, `raylib_sys` | `abi`, `hir`, `span`, `types` | `tests/cpb2_ffi_span_propagation.rs`, `tests/cpb2_callable_closure.rs`, `tests/cpb2_callable_semantic_consumers.rs` | New foreign bindings by owner decision |
| `lod` | L2 | Not restructured by MOD-BC | Manifest-driven C ABI linking (Stage 0) | `ffi` | no integration test imports it (inline **[unavailable]**) | Per its own header; not a MOD-13 change |
| `package` | L2 | Not restructured by MOD-BC | Read-only package metadata reader (P1-B7a) | none in baseline | `tests/package_metadata_reader.rs` | Per its own header |
| `os` | unlayered | Not restructured by MOD-BC; not in work-order diagram | Allocator, linux/windows, panic, startup, syscall, uart, `os::target` | none in baseline | `tests/llvm23_target_contract.rs`, `tests/wasm_codegen.rs` | `os/target.rs` supplies `CompilationTarget`, used by `codegen`, `driver`, `cli` |
| `module_loader` | L2 | Not restructured by MOD-BC | Stage 0 module graph loading | `ast`, `contract_metadata` | `tests/cpb3_api_freeze.rs`, `tests/fuzz_pipeline_parity.rs`, `tests/cpb2_callable_closure.rs`; `tests/module_system_stage0.rs` drives the binary | Per its own header |
| `messages` | L0 | Not restructured; NR-3 catalog | NR-3 message catalog; one English template per key | none | `tests/catalog_labels.rs`, `tests/nr3_language_catalog.rs`, `tests/nr2_m1_catalog_conformance.rs`, `tests/diag_identity_freeze.rs`, `tests/cpb3_api_freeze.rs` | New message = key in `dict/messages.json` |
| `ast` | L1 | Not restructured by MOD-BC | Parser AST types | `span` | `tests/cpb3_api_freeze.rs`, `tests/m13_pass_modes.rs` | Owner decision for surface changes |
| `span` | L0 | Not restructured by MOD-BC | Source spans and `Diagnostic` types | `messages` | `tests/diag_span_coverage.rs`, `tests/diag_structured_fields.rs` | Owner decision for surface changes |
| `types` (except `layout`, `callable`) | L1 | Not restructured by MOD-BC; `LegacyType` is `FutureReserved` per the lifecycle inventory | Registry-backed type identities (`TypeRegistry`, `TypeId`) | `abi`, `span` | inline `types.rs::tests`; many tests import `logicodex::types` | Owner decision |
| `contract_metadata` | unlayered | Not in work-order diagram | Contract-extension metadata hooks | none | none found **[unavailable]** | Owner decision |
| `codegen_contract` | unlayered | Not in work-order diagram | Backend contract between lowering and the LLVM backend | `ffi`, `hir`, `types` | `tests/cpb3_api_freeze.rs` | Owner decision |

`os`, `tier2`, `semantic`, `contract_metadata` and `codegen_contract` get no layer in MOD-13. Placing them is post-MOD-BC work. `tests/architecture_fitness.rs` still ratchets their edges.

## Change-placement guide (LMAMS §9.4, mapped to real paths)

LMAMS §9.4 uses "adding `F16` later" as an example. The LMAMS text names paths that no longer match the tree (`hir/lowering.rs`, `layout/target.rs`, `layout.rs`). The owner decision (Findings §1.3) says this map is authoritative for locations. Mapping:

| Stage | LMAMS §9.4 path | Real path in the tree | Note |
|---|---|---|---|
| Lexer | `lexer/literals.rs` (literal), `dict/` (aliases) | `src/lexer/literals.rs`; `dict/` | Unchanged |
| Parser | `parser/type_syntax.rs` | `src/parser/type_syntax.rs` | Unchanged |
| HIR | `hir/model.rs`, `hir/lowering.rs` | `src/hir/model.rs` (L1) and `src/hir/lowering/` (L2; start at `types` handling in `lowering/module.rs` `lower_type`/`lower_type_ast` and `lowering/expressions.rs`) | `lowering` is a directory, not a file. The exact child for a type form is determined by the change; `lower_type` is in `module.rs` |
| Semantic gate | `semantic_gate/numerics.rs` | `src/semantic_gate/numerics.rs` (also `semantic_gate/types.rs` for value types and casts) | Unchanged |
| Codegen | `codegen/types.rs`, `codegen/numerics.rs` | `src/codegen/types.rs`, `src/codegen/numerics.rs` | Unchanged |
| Layout | `layout/target.rs` | `src/types/layout.rs` (`TargetLayout`, `LayoutAttribute`) | There is no `layout/` directory or `target.rs`; layout is `types/layout.rs` |

A cross-pipeline feature still touches several stages; the table says which module owns each touch. Per LMAMS §9.5, state in the PR body which modules changed and why. If a change fits no module, stop and propose a map update rather than placing the code elsewhere.

## Unavailable or untraced facts

- Child-to-child imports inside a subsystem are not enforced or recorded by any test; they are given from observation only.
- Per-item consumer tracing for every `pub` item was not done. Reasons say "CPB-3" only where `tests/cpb3_api_freeze.rs` imports the item, and name consumers only where grep showed them.
- Child-specific tests do not exist for most children; coverage is at subsystem level.
- Inline tests of `semantic`, `lod`, `contract_metadata` and `tier2` were not traced.
- The MOD-12 source scan's script path is not recorded here.
- The `raylib_sys.rs` declaration count (164) comes from the owner decision and was not re-counted.

## Keeping this map aligned

Every module header (OD-MOD-BC-13-HEADERS-01 §5) must agree with its entry here. When a path, `pub` item or layer changes, update this file in the same PR as the code and the `LAYERS` table. The layer assignment source of truth stays in `tests/architecture_fitness.rs`.
