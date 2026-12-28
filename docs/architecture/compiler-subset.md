# Logicodex Compiler Subset

Status: Active CPB-1 planning document
Scope: Community self-hosting runway
Depends on: CPB Self-Hosting Runway

## Purpose

This document defines the minimum Logicodex language subset required to write
compiler-shaped programs on the path to self-hosting.

The compiler subset is not the full language. It is the stable subset that must
be reliable enough for compiler components.

## Goal

Enable small compiler components to be written in Logicodex before attempting a
full self-hosted compiler.

Recommended first components:

- token classifier
- module path normalizer
- diagnostic formatter
- simple contract case runner
- simple AST or HIR visitor prototype

## Non-Goal

This document does not start full self-hosting.

It also does not require:

- package manager
- network runtime
- actor runtime
- enterprise assurance
- AI governance
- dynamic plugins
- full standard library

## Required Language Surface

The compiler subset requires these language features:

- module imports
- function declarations
- explicit parameter and return types
- local variable bindings
- integer types
- boolean-like integer predicates
- string/text literals
- if/else
- loops
- return statements
- qualified module calls
- structs
- enums
- simple pattern matching or equivalent branching
- deterministic diagnostics output

## Required Type Surface

Minimum required types:

- `I64`
- `U64`
- `Bool` or boolean-compatible predicate result
- `Text` or string pointer-compatible representation
- fixed-size arrays
- simple structs
- simple enums
- result-like success/failure representation

## Phase 1 Library Blocker Priority

Phase 1 must remove foundational blockers before package manager or full
development tooling work begins.

The priority is:

0. `core.prelude`
1. `core.text` or `core.string`
2. `core.option`
3. `core.result`
4. `core.array` or `core.slice`
5. `std.path`
6. `std.file`
7. `std.io`
8. diagnostic formatter subset
9. package metadata reader
10. package manager MVP
11. real development tools

### P1-B0: Prelude

Prelude is the explicit bootstrap surface for tiny compiler-shaped programs.

Status: `core.prelude` is implemented as a Stage 1 contract-backed module.
It is explicit-import only:

```logicodex
import core.prelude;
PAPAR core.prelude.zero_i64();
```

It is not a magic auto-prelude, does not re-export other modules, and does
not depend on internal stdlib-to-stdlib delegation.

### P1-B1: Text/String

Text and string helpers are the first blocker because compiler-like programs
need stable text processing for tokens, paths, diagnostics, contract metadata,
and source messages.

Minimum trusted surface:

- length
- empty check
- equality
- prefix/suffix check
- simple byte or character access if supported by current language semantics

### P1-B2: Option/Result/Error

Option and result are required before file/io and package tooling.

They are needed for:

- fallible parsing
- missing file handling
- diagnostic construction
- package metadata validation
- contract verification result flow

Status: the monomorphic `Option<I64>` / `Result<I64, I64>` slice is now
implemented at the compiler level (enum tags, typed constructors, match
destructuring) and shipped as Stage 1 contract-backed `core.option` /
`core.result`. The legacy generic `core.result` sketch has been replaced by this
proven slice, so it is no longer an unproven surface.

Still deferred for this blocker: generic `Option<T>` / `Result<T, E>`,
combinators (`map`, `and_then`, `expect`), non-I64 error payloads
(String/IO), nested Result/Option, and exhaustiveness diagnostics. These remain
out of the CPB proof surface until proven by compiler support, contracts, and
tests.

### P1-B3: Array/Slice/List

Compiler-like programs need collection primitives for:

- token lists
- diagnostic lists
- import lists
- contract case lists
- path segment lists

Start with the simplest representation that current Logicodex can compile
reliably. Avoid advanced generics until the compiler subset supports them.

### P1-B4: Path

Path helpers must come before file/io and package manager work.

Minimum trusted surface:

- normalize module path
- join path segments
- split module path
- detect empty or invalid segment
- convert dotted module path to filesystem path

### P1-B5: File/IO

File and IO are required for package manager and real development tools, but
they should not be first.

They depend on:

- text/string
- result/error
- path
- diagnostics

Minimum trusted surface:

- read text file
- write text file
- exists check
- deterministic error reporting

### P1-B6: Diagnostic Formatter Subset

Diagnostics must become stable enough for compiler-shaped programs.

Minimum trusted surface:

- stable code
- Malay message
- English message
- position rendering
- deterministic ordering

### P1-B7: Package Metadata Reader

Before a package manager, Logicodex needs a small metadata reader.

Minimum trusted surface:

- package name
- version
- source files
- dependency names
- contract paths
- profile flags

### P1-B8: Package Manager MVP

Only after the above blockers are stable should `ldx-pkg` begin.

First package manager MVP:

- init
- build
- test
- local dependency resolution
- lockfile skeleton

No remote registry is required for the first MVP.

### P1-B9: Real Development Tools

Real development tools come after package metadata and file/io are stable.

Priority:

- formatter
- test runner
- doc generator
- LSP diagnostics
- project scaffolder

## Package Manager Hold Rule

Package manager work must not begin until these foundations are contract-backed
or explicitly accepted as experimental:

- text/string
- option/result
- path
- file/io
- diagnostics
- module/import regression tests

## Real Development Tools Gate

Formatter, LSP, test runner, and project scaffolding must not be treated as CPB
proof until the package metadata reader and file/io foundation are stable.

## Required Stdlib Surface

The minimum stdlib surface for compiler-like programs is:

1. `core.prelude`
2. `core.text` or `core.string`
3. `core.option`
4. `core.result`
5. `core.array` or `core.slice`
6. `std.path`
7. `std.file`
8. `std.io`

Each trusted module must follow the contract pattern:

- `.ldx` source
- `.std.toml` sidecar
- declared public exports
- non-empty run-cases
- focused e2e tests
- verify script coverage
- trust-state update

## Bootstrap Rule

The compiler subset must prefer simple, explicit features over advanced
language features.

Allowed early:

- simple functions
- simple structs
- simple enums
- fixed integer operations
- deterministic string/path helpers
- explicit error values

Deferred:

- generics
- traits
- macros
- reflection
- dynamic dispatch
- async runtime
- actor runtime
- package registry
- unsafe FFI
- theorem proving
- enterprise policy engine

## Runtime Rule

Compiler subset programs should initially run under the Rust-hosted Logicodex
compiler/runtime.

The first self-hosting loop compiles small Logicodex compiler components using
the existing Rust compiler host. It does not replace the host immediately.

## Diagnostics Rule

Compiler subset programs must produce deterministic diagnostics.

Minimum diagnostic requirements:

- stable error code
- Malay message
- English message
- source position when available
- deterministic ordering
- no hidden runtime-only failure for expected compiler errors

## Module Rule

Compiler subset programs must use the normal module/import path.

No direct filesystem hacks, generated imports, or ad hoc path bypasses may be
used to prove compiler subset readiness.

## Contract Rule

Any stdlib function used by compiler subset examples must be either:

- `ContractVerified`, or
- explicitly marked experimental in the example and excluded from CPB proof

Legacy modules cannot be used as CPB proof unless migrated under contract.

## First Proof Programs

The first proof programs should be small:

1. token classifier
2. module path normalizer
3. diagnostic formatter

A full parser or compiler rewrite is explicitly deferred until these pass.

## Exit Criteria

CPB-1 compiler subset is ready when:

- this document is committed
- CPB runway verify passes
- required subset terms are gated
- first three proof programs are defined
- no legacy unverified module is required for the proof plan

Text status update: `core.text` now includes contract-backed emptiness helpers `same_emptiness_i64` and `select_by_empty_i64`. These compare/select by empty vs non-empty status only; arbitrary non-empty `String == String` remains deferred.

### CPB Phase 1 Collections / IO Probe Result

Block 161 confirmed that collections and high-level IO remain blockers, not implemented stdlib APIs.

Collections:

- `[I64; 3]` fixed-array syntax / array literal construction is not compiler-proven.
- `Buffer<I64, 3>` type syntax exists, but declaration without initializer fails under current `let` rules.
- `[]I64` slice parameter syntax compiles, but slice construction / call / round-trip is not proven.

Therefore `core.collections`, `core.array`, `core.buffer`, Vec/List, and heap collections remain deferred until generic construction and round-trip semantics are implemented and contract-proven.

> **Historical note (2026-12-28):** The fixed-array foundation described above
> is now implemented and contract-tested. Keep this block as the historical
> CPB Phase 1 record; current capability status is in `docs/CAPABILITY_MATRIX.md`
> and the language tour in `docs/HANDBOOK.md`.

High-level IO:

- `PAPAR` is a statement, not a callable stdlib function.
- `core.file` and `core.io_error` are legacy/non-functioning under normal import.
- `Result<T, IoError>` is not implemented; current proven Result scope remains `Result<I64, I64>`.

Therefore high-level IO remains deferred until callable IO, runtime capability/profile enforcement, and the IO error model are designed generically.

### Collections compiler foundation update

Status: `CompilerFoundationPartial`.

The CPB Collections blocker is no longer a total compiler blocker. The compiler
now proves the first fixed-local-array foundation:

- fixed array type syntax: `[T; N]`
- array literal syntax: `[a, b, c]`
- index read: `xs[i]`
- index assignment: `xs[i] = v`
- HIR type lowering for fixed arrays
- LLVM local array storage as `[N x i64]`

This does not yet make `core.collections` production-ready. It unlocks the next
stdlib migration step: contract-backed collection helpers can now target a small,
proven fixed-array subset before slices, dynamic buffers, iterators, maps, or
higher-level collection APIs are promoted.

### P1-B3a Fixed-array boundary update

The active P1-B3 implementation boundary is recorded in
`docs/architecture/p1b3-fixed-array-cpb-boundary.md`.

Current CPB proof is limited to the compiler fixed-array subset: `[T; N]`,
array literals, local index read/write, and semantic rejection of representative
invalid array programs. This does not claim `core.array`, `core.slice`, `Vec`,
`List`, heap collections, or slice round-trip semantics as CPB-ready.

### P1-B3b Array parameter and return barrier

P1-B3b confirms that array parameters and array return values are still codegen
barriers. Do not introduce public `core.array` or `core.slice` APIs until array
ABI policy is implemented and proven.

See `docs/architecture/p1b3-array-codegen-barrier.md`.

### P1-B4a std.path lexical foundation

`std.path` now starts with a narrow contract-backed lexical foundation:
empty/non-empty path predicates and selection helpers only.

This does not claim filesystem access, path normalization, basename/dirname,
extension parsing, or platform path semantics.

See `docs/architecture/std-path-foundation.md`.

### P1-B5a std.file / std.io boundary

`std.file` and callable `std.io` remain blocked. `PAPAR` is currently a
compiler/runtime builtin output statement, not a public `std.io` API.

Do not add fake file/IO modules until capability policy, runtime profile policy,
handle lifetime, target behaviour, and IO error modelling are defined.

See `docs/architecture/std-file-io-boundary.md`.
