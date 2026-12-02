# M13 SCR Feasibility (research-only)

Schema `m13-scr-feasibility/1`. Status: **`BLOCKED_PENDING_REFERENCE_SYNTAX_AND_HIR`**.

SCR = scoped constrained reference: a reference that cannot be stored in an
aggregate/local field and cannot be returned from a function. `implementation_ready=false`.

## Authority boundaries

- Research only. Nothing under `src/`, `lib/`, `.github/workflows/`, the CLI, or
  `research/prototypes/c0_corpus` (frozen) is modified.
- Meaning authority stays with canonical HIR and `semantic_gate`
  (`docs/architecture/current-authority.md`). This package is not authorization to
  start, implement, or close M13 or Stage B.
- No performance, acceptance, or probe result is claimed. There is no native-performance
  claim of any kind; nothing was compiled or run.

## Observed evidence (line refs verified by `validate.py` against live source)

- Syntax: the only pointer-like surface is the type `PTR<T>` (`src/lexer.rs:721`,
  `src/parser.rs:809-813`). `unary()` emits only `-` and `!` (`src/parser.rs:1085-1095`).
  `&` lexes only as binary `BitAnd` (`src/lexer.rs:822`, `src/parser.rs:996`). There is no
  `*` deref or `&` borrow expression. `addr <int>` is a hardware address literal
  (`src/parser.rs:1465`).
- AST/HIR: `ast::Type::Pointer` (`src/ast.rs:351`), `TypeKind::Pointer{pointee,mutability}`
  (`src/types.rs:53`). HIR declares `UnaryOpAst::AddressOf`/`Deref` (`src/hir.rs:244-245`)
  and lowers `AddressOf` to an Immutable pointer (`src/hir.rs:1822`), but the AST->HIR
  mapping only produces Negate/LogicalNot (`src/hir.rs:2791-2792`), so the parser never
  reaches them. Codegen returns "not implemented" for both (`src/codegen.rs:1286,1289`);
  the semantic gate does nothing for them (`src/semantic_gate.rs:1891`).
- Return values: AST `Return` (`src/ast.rs:54`) and HIR `Return(Option<HirExpr>)`
  (`src/hir.rs:483`) carry no scope/escape data. Struct fields, params and return types
  all accept any `parse_type` result, including `PTR<T>` (`src/parser.rs:164,344,356`).
- Raw/FFI vs candidate scoped refs: `TypeKind::Pointer` is the one pointer kind, used by
  user `PTR<T>` and by FFI (`src/ffi/raylib.rs:558`). No distinct reference kind exists.
- Can SCR be done without parser/HIR changes? **No** (B1-B6 below).
- Compatibility risk: reinterpreting `TypeKind::Pointer` as SCR would reject legal
  `PTR<T>` fields/returns and FFI pointer types. Note: no pointer API was observed under
  `lib/` (whole-word `ptr` matches: 0), so the "lib/core pointer APIs" premise is not
  evidenced in the current tree; the real exposure is user `PTR<T>` code and FFI.

## Blockers

`B1_NO_REFERENCE_SURFACE_SYNTAX`, `B2_NO_REFERENCE_TYPE_IN_AST_HIR`,
`B3_ADDRESS_OF_DEREF_NOT_PARSER_REACHABLE`, `B4_POINTER_KIND_SHARED_WITH_FFI_AND_USER_PTR`,
`B5_NO_ESCAPE_STORAGE_OR_RETURN_METADATA`,
`B6_SCR_NOT_IMPLEMENTABLE_WITHOUT_PARSER_AND_HIR_CHANGES`.

## Rejected unsafe shortcuts

- Treat `TypeKind::Pointer` as an SCR reference.
- Reuse HIR `AddressOf`/`Deref` as borrow syntax.
- Regex/text detection of SCR over source.
- SCR checks in codegen or legacy `semantic.rs::Analyzer`.
- Fabricated probe or performance numbers.

## Minimum owner decisions

1. Reference surface syntax (borrow/deref spelling) and whether `&` is overloaded.
2. A distinct reference type kind separate from `TypeKind::Pointer`, and its AST/HIR shape.
3. Where scope tracking lives (`semantic_gate` over HIR) and the diagnostic codes.
4. Authorization and RFC for a bounded parser/HIR PR; M13/Stage B sequencing.

## Next-stage acceptance criteria

- Approved RFC and `current-authority.md` naming the work.
- Distinct reference kind; `PTR<T>` and FFI behavior unchanged (existing tests pass).
- Diagnostics on field store and return of a reference, with negative and positive tests.
- Quick gate and full integrity pass; measured results only, never estimated.

## Link to deferred probes C0-D-04..C0-D-08

SCR relates most directly to C0-D-06 (`scoped-reference-storage-return`), and also to
C0-D-04 (nested-region), C0-D-05 (temporary-region-escape), C0-D-07
(string-ownership-allocation) and C0-D-08 (array-capacity-overflow). All five remain
deferred and **not evaluated**; this package provides no result for any of them.

## Validate

`python3 research/prototypes/m13_scr_feasibility/validate.py`
