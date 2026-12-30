# Logicodex Master Roadmap

Status: Active long-term direction
Owner: Mohamad Supardi Abdul (Chief Architect, MSA Studio)
Recorded: 2026-11-27
Amended: 2026-12-01 (Addendum 01, [`master-roadmap-addendum-01.md`](master-roadmap-addendum-01.md))
Amended: 2026-12-17 (Addendum 02, LEX-BC placement, [`master-roadmap-addendum-02.md`](master-roadmap-addendum-02.md))
Amended: 2026-12-19 (Addendum 03, Stage H Enterprise Engineering placement, [`master-roadmap-addendum-03.md`](master-roadmap-addendum-03.md))
Amended: 2026-12-25 (Addendum 04, compiler queries placement, [`master-roadmap-addendum-04.md`](master-roadmap-addendum-04.md))
Amended: 2026-12-29 (Addendum 05, optimization and compiler interface placement, [`master-roadmap-addendum-05.md`](master-roadmap-addendum-05.md))
Baseline: `origin/main` at `1c51c2c` (merge of PR #117, CPB-2S and Stage A closed)
Scope: Logicodex Community compiler, standard library, tooling and runtime profiles (Stages A–G); Stage H Enterprise Engineering placement (Addendum 03)

## 1. Purpose

This is the single long-term development reference for Logicodex. It unifies
four planning sources that previously ran on separate axes:

- the CPB runway (`cpb-self-hosting-runway.md`);
- the P0–P2 blocker inventory (`cpb-next-roadmap-blockers.md`);
- the Language Implementation Model (LIM-1 to LIM-5);
- the historical phase baseline (`ROADMAP_v2.md`, Phases 1–5).

Those sources keep their detail, but they no longer define direction or order.
When they disagree with this document on stage placement, this document wins.

This document is **not** an execution sequence. The only active execution
sequence lives in [`current-authority.md`](current-authority.md). This roadmap
says where Logicodex is going and in which stage each capability belongs; it
does not authorize any agent or contributor to start future-stage work.

## 2. Authority hierarchy

| Document | Authority |
|---|---|
| `current-authority.md` | The only active execution sequence and current invariants |
| `master-roadmap.md` (this file) | Owner-approved long-term direction and stage placement |
| Milestone RFCs | Architecture and implementation authorization for one stage or sub-milestone |
| `cpb-self-hosting-runway.md` | Detailed CPB capability requirements |
| `cpb-next-roadmap-blockers.md` | P0–P2 blocker inventory |
| `ROADMAP_v2.md` | Historical phase baseline, provenance only |
| `Cargo.toml` | Release version authority |

Rules:

1. Placement in this roadmap is not authorization. Each stage starts only when
   `current-authority.md` names it and its RFC is approved.
2. A stage may not be declared closed from a local branch, an unmerged pull
   request, or a demo alone (see section 8).
3. Assurance work — tool qualification artifacts, auditor-facing evidence packages, conformity and certification determinations, and customer-specific assurance policy — is outside this roadmap and remains in its separate private repository. Stage H (Enterprise Engineering) is placed in this roadmap; the edition, licensing and commercial model of its deliverables are reserved for a separate owner decision. No Stage A–G deliverable depends on Stage H or on Assurance work.

## 3. Current position

Snapshot at the baseline commit. `current-authority.md` and the governance JSON
records remain the source of truth for status and win on any conflict; this
section only orients readers.

- **Toolchain:** LLVM 23.1.6 and Rust 1.100.0 across CI, release workflow,
  Makefile and contributor docs (PRs #102, #103). Version-reference hygiene
  fails closed on any other LLVM major or Rust release in toolchain context.
- **Stage A:** `CLOSED`. CPB-2S items 1–3 closed by owner decision
  `CPB2S_AND_STAGE_A_CLOSED` (2026-12-01) against baseline `bf01548`, record
  `docs/governance/cpb2s-stage-a-closure.json`. Component evidence: PRs #104,
  #105, #108, #109.
- **Closure evidence:** clean-checkout full gate passes; full integrity with
  656 enumerated test entries.
- **Release qualification workflow:** Linux x86_64, macOS x86_64 and macOS
  aarch64 qualified (`publish=false`), record
  `docs/governance/macos-qualification-closure.json`. This is workflow
  qualification, not a release.
- **Stage B / CPB-2L:** `CLOSED` for the owner-approved implemented boundary; MEM-B and CPB-3 closure records are canonical. MOD-BC is the next gated milestone after post-merge verification. Planning and
  implementation are authorized only through a separate bounded PR
  (`docs/governance/stage-b-transition-authorization.json`). Overall CPB-2
  remains open until CPB-2L closes.
- **Inter-stage placement:** MOD-BC is closed (`docs/governance/stage-bc-modularization-closure.json`). LEX-BC and NCL-BC are placed after MOD-BC and before Stage C in section 6.1; LEX-BC is active in stages under `current-authority.md`; NCL-BC is not authorized.
- **Stage B design input:** `rfc-f64-typed-input-foundation.md` records an
  owner-approved F64 typed-input design contract with implementation
  authorization pending. It authorizes no implementation.
- Superseded and closed unmerged: PR #100 (R2 research matrix) and PR #101
  (content delivered through #102).

## 4. Invariants

These hold at every stage and cannot be traded for schedule:

- **One language, one meaning.** `semantic_gate` is the sole Meaning Authority.
  No interpreter, VM or backend may define semantics of its own.
- **Canonical HIR.** Every execution implementation conforms to the same HIR
  contracts.
- **Freestanding-first.** No program is forced to link a runtime. Runtime
  features are opt-in profiles.
- **Bilingual identity.** Every new user-facing syntax form has a Malay and an
  English spelling in `dict/core_map.json`, and every new diagnostic is
  emitted in both languages.
- **Fail closed.** Unsupported constructs produce structured diagnostics,
  never a silent fallback value or a plausible-looking binary.
- **Default-deny FFI.** External symbols require explicit capability policy.
- **Native-first.** Use Logicodex to build Logicodex where practical; the Rust
  host remains for infrastructure not yet expressible natively.
- **Evidence-driven.** A capability is complete only with execution and
  qualification evidence.
- **Anti-bloat.** No abstraction, framework or dependency without a present
  need.
- **LLVM is the sole production backend** until Stage H is separately
  authorized.
- **Evidence-bounded claims.** No document, release note or diagnostic may
  claim formal proof, memory safety, sandboxing, or suitability for
  safety-critical use beyond the evidence actually produced for that exact
  scope and profile. Every execution profile states its guarantees and its
  non-guarantees explicitly; a profile without a check is labelled unchecked,
  not safe.

## 5. Identifier mapping

### 5.1 CPB-2 disambiguation

Two documents previously used "CPB-2" for different scopes. From this document
onward:

| Identifier | Scope | Defined in |
|---|---|---|
| **CPB-2S** — Semantic Closure | Callable and function type closure; assignment and return compatibility; diagnostic end-to-end | `current-authority.md` sequence |
| **CPB-2L** — Library Closure | Bootstrap stdlib slice: text, option, result, array/slice, path, file, io | `cpb-self-hosting-runway.md` |

CPB-2 is closed only when both CPB-2S and CPB-2L are closed. Renaming the
items inside the `current-authority.md` sequence requires the normal authority
update process; until then, its three items are CPB-2S.

### 5.2 Legacy identifiers to stages

| Legacy identifier | Stage |
|---|---|
| SSM-D4, CPB-2S, P0 (active pipeline scope) | A |
| CPB-2L, CPB-3, P1.1–P1.4, numeric foundations | B |
| P2.1–P2.6 (FFI-C1 to FFI-C4, `ldx-pkg` MVP), CPB-4 | C |
| CPB-5, LIM-1, LIM-2, ROADMAP_v2 Phase 2 (formatter, LSP) | D |
| ROADMAP_v2 Phase 3 (runtime), networking, WASM | E |
| ROADMAP_v2 Phase 4 (platforms) | F |
| LIM-5, ROADMAP_v2 Phase 5 (production) | G |
| LIM-3 (LDB bytecode / VM), LIM-4 (native backend), MEL (LDX Measurement & Evidence Layer) | H |

## 6. Stages

| Stage | Name | Maturity | Version convention |
|---|---|---|---|
| A | Semantic Foundation | Alpha 1 | `0.x.y-alpha.n` |
| B | Usable Core | Alpha 2 | `0.x.y-alpha.n` |
| C | C Ecosystem Integration | **Beta** | `0.x.y-beta.n` |
| D | Language Maturity & Bootstrap | Self-Hosting Preview | `0.x.y-preview.n` |
| E | Runtime & Web | Pre-stable | `0.x.y` (minor bump per capability) |
| F | Platform Qualification | Pre-stable | `0.x.y` (minor bump per capability) |
| G | Production Community Compiler | RC, then Stable | `1.0.0-rc.n`, then `1.0.0` |
| H | Enterprise Engineering — Backend Independence and Measurement Infrastructure | Post-stable | `1.x`; `2.0.0` only for breaking API change |

Each stage below lists goal, scope, entry gate, exit proof and non-goals. The
exit proof is the functional demonstration; closure also requires the full
formula in section 8.

### Stage A — Semantic Foundation *(current)*

- **Goal:** the production compiler accepts valid programs and rejects invalid
  ones without silent fallback.
- **Scope:** SSM-D4 integration; CPB-2S (the three `current-authority.md`
  items); P0 limited to the active pipeline — callable, assignment/return,
  diagnostics, and removal of unsafe fallback-to-zero in lowering and codegen.
- **Entry gate:** already active. Items 1 and 2 have merged implementations;
  item 3 remains (see section 3).
- **Exit proof:** a negative/positive conformance suite over the active
  pipeline in which every unsupported construct fails with a coded bilingual
  diagnostic and no fallback path remains.
- **Non-goals:** activating dormant `FutureReserved` type-checker surfaces;
  broad type-checker cleanup; new language features.

### Stage B — Usable Core

- **Goal:** real command-line programs can be written in Logicodex.
- **Scope:**
  - CPB-2L: `core.array`/slice Stage 1, `core.text` Stage 2 (equality, length,
    concat, slicing, UTF-8 policy), `std.path`, `std.file`, `std.io` with an
    `IoError` model.
  - Numeric foundations: `F32`/`F64` literals and arithmetic, C-width integer
    types, typed integer literals, explicit cast syntax, numeric conversion
    rules.
  - **Minimal generics:** monomorphized generic enums and functions only, so
    `Option<T>` and `Result<T, E>` replace I64-only foundations. No traits.
  - **Memory model RFC** covering Stages B–D, implemented here only for string
    ownership, allocation policy and array bounds. The RFC must evaluate
    generational references, reference counting, regions/arenas and mutable
    value semantics before selecting a model. The model is Logicodex's own
    design; importing another language's borrow checker is not the default.
    The RFC must state, per execution profile, which memory errors are
    prevented statically, which are checked at runtime, and which are
    unchecked.
  - **Diagnostic message catalog foundation:** diagnostic identity (code and
    structured fields) is separated from rendered text, so additional
    languages are added as catalog entries without compiler changes. Malay and
    English remain mandatory.
  - **V1 fuzzing harness** and **V2 dictionary identity tests** (section 7).
  - Text output from `PAPAR`; dictionary embedded in the binary so the
    compiler runs from any directory.
  - Native test framework, first slice.
  - CPB-3 compiler API freeze at the end of the stage.
  - P0 scope: numeric, string and array/slice type checking.
- **Entry gate:** Stage A closed.
- **Exit proof:** a native `.ldx` CLI program that reads a file, processes text
  and prints correct text output.
- **Non-goals:** pointers, FFI beyond current behavior, traits, heap
  collections, runtime profiles.
- **Parallel work:** after Stage A, track-preparation work that does not alter
  production architecture (RFCs, design records, test fixtures) may start with
  specific owner approval. Full parallel implementation authority begins only
  after Stage B.

### 6.1 Inter-stage milestones between Stage B and Stage C

These milestones keep the Alpha 2 version convention (`0.x.y-alpha.n`). They close under section 8. Each starts only when `current-authority.md` names it and its RFC or work order is approved.

| Order | Milestone | Status |
|---|---|---|
| 1 | MOD-BC: compiler modularization | Closed (`docs/governance/stage-bc-modularization-closure.json`) |
| 2 | LEX-BC: language expressiveness | Active in stages (`OD-LEX-BC-RFC-APPROVAL-01`); see `current-authority.md` |
| 3 | NCL-BC: native core library qualification | Placed (`OD-LEX-BC-01`); not authorized |

**LEX-BC — Language Expressiveness**

- **Goal:** reusable, memory-aware native libraries and compiler-shaped programs can be written in Logicodex without type-specific duplication, capacity-specific APIs or avoidable copying.
- **Scope (candidates; the exact P0 cut is set by the LEX-BC RFC after LEX-00):**
  - repair of confirmed defects and surface hygiene (single dictionary source, contextual keywords, Malay spellings for existing forms);
  - module completeness: exported types, constants and generic functions; one monomorphization over the module graph;
  - generic structs and typed integer parameters, extending GN-1..GN-6;
  - algebraic data types with `LayoutEngine`-owned tagged-union layout, exhaustive matching and typed error propagation;
  - parameter-only array and text views (no first-class references), element places and replace/swap;
  - non-capturing, mode-aware function references;
  - defined integer operation semantics;
  - bounded constant expressions.
- **Entry gate:** MOD-BC closed (MOD-14). LEX-00 inventory complete on the post-MOD-14 tree. LEX-BC RFC approved with the selected P0 scope, the D7/D12/AR-1 amendment for parameter-only views, the frozen-API evolution decision (LEX-D8) and the logical/arithmetic semantics decision (LEX-D9).
- **Exit proof:** native modular workloads built through the normal module path: the CPB-4 token classifier, module path normalizer and diagnostic formatter; generic sort and search with unsigned and user-type comparators; a fixed-capacity vector and map with owned text; a binary record decoder on in-memory fixtures. Each has negative cases and bilingual equivalents.
- **Assurance:** reuse the MOD-01 equivalence and performance harness, V2 identity, D18 fuzzing, the CPB-3 freeze test or an approved versioned successor, and the integrity gates. Performance budgets are fixed from measured baseline noise before implementation.
- **Non-goals:** first-class references or lifetimes; capturing closures; dynamic dispatch; heap allocators and growable collections; regions, RC or generational handles; general compile-time evaluation, macros or reflection; SIMD; mutable statics; foreign ABI expansion or FFI callbacks; recursive value types and destructors. Static traits enter only as P1 with an owner-approved evidence trigger.

**NCL-BC — Native Core Library Qualification**

- **Goal:** a bounded set of `core.*` (and selected `std.*`) libraries in Logicodex, built on LEX-BC features, qualified as production APIs.
- **Entry gate:** LEX-BC closed. NCL-BC RFC approved with library inventory, API stability policy and profile availability.
- **Exit proof:** the qualified libraries pass contract tests through the normal import path on every declared profile, with no external C implementation standing in for a library function.
- **Non-goals:** external C ecosystem (Stage C); heap collections unless separately approved by an allocator-policy RFC.

- **Priority:** small, reusable libraries chosen from real workloads (numbers, text and bytes, sort and search, bounded collections), without hidden copies or allocations. A production API is frozen only after a workload has used it.

**Compiler queries (planning window, not a milestone)**

- **Goal:** people and tools can ask the compiler which diagnostics, modules, functions and features it really supports.
- **Placement:** a read-only review after LEX-BC closes, beside preparation of the NCL-BC RFC. Slices Q1 and Q3-A are approved in `OD-COMPILER-INTERFACE-01`; every other slice needs its own owner approval. This work is not an entry condition for NCL-BC or Stage C.
- **Rules:** `OD-TOOL-QUERY-01` section 3. Queries are read-only and optional, and reuse compiler facts. They add no second grammar, catalogue or Meaning Authority.

**Optimization and compiler interface (bounded cards, not a milestone)**

- **Goal:** native programs use the LLVM optimizer without a change of meaning, and tools can read compiler results as data.
- **Placement:** after LEX-BC closes, in the order of `OD-COMPILER-INTERFACE-01`. These cards are not an entry condition for NCL-BC or Stage C.
- **Deferred:** the build manifest goes to Stage C with `ldx-pkg`; HIR output waits for the public HIR specification.

### Stage C — C Ecosystem Integration → **Beta**

- **Goal:** Logicodex applications can use mature C libraries.
- **Platform scope:** Linux x86_64 (System V ABI) only. Other ABIs belong to
  Stage F.
- **Scope:**
  - FFI gates in order: **FFI-C1** libm (primitive numeric ABI) → **FFI-C2**
    custom C library (pointers, `char*`, null diagnostics) → **FFI-C3** sqlite3
    (opaque pointers, resource ownership, error strings) → **FFI-C4** Raylib
    (struct layout, by-value struct ABI, minimal draw loop).
  - Pointer types, nullability, function pointers / callbacks.
  - Memory model: pointer lifetime, borrowed versus owned FFI resources.
  - **Verified layout for generated bindings:** `lod bind` also generates a
    C-side check file asserting `sizeof`, `alignof` and `offsetof` for every
    bound type, compiled with the target's real C compiler, plus ABI
    round-trip tests for every by-value struct signature. A binding without
    passing checks is not accepted.
  - **Ownership and nullability contracts:** declared in a reviewable contract
    annotation file per library; never inferred from headers.
  - **Boundary checks:** in checked profiles, nullable pointers crossing the
    FFI boundary are checked at runtime with bilingual diagnostics. Opaque C
    resources (for example `sqlite3*`) are wrapped in generational handles so
    use-after-close fails closed.
  - **Per-function FFI policy:** `ffi.allow` is expressed per function, not per
    library. It controls which C functions Logicodex code may call; it does
    not constrain what the C code does internally (see Stage E).
  - **Tooling moved forward from Stage D:** LSP foundation (bilingual
    diagnostics, go-to-definition, hover types) and DWARF line-table debug
    information sufficient for source-level breakpoints in a native debugger.
    The LSP foundation uses the compiler's own diagnostic and module facts and does not rebuild them.
  - **Community foundation:** public RFC process, `CONTRIBUTING.md`, code of
    conduct and a contributor ladder, published with the Beta.
  - **V3 policy model** for FFI policy decisions (section 7).
  - **`lod bind` MVP:** generates reviewable `.ldx` binding source from C
    headers with explicit target triple, include paths, type mapping, layout
    and calling convention. Unsupported declarations are rejected with a
    diagnostic, never approximated.
  - `ldx-pkg` local MVP (local metadata, path dependencies, build/check,
    contract verification; no network registry).
  - **Minimum C export:** plain functions with scalar and pointer parameters
    callable from C.
  - CPB-4 compiler-shaped programs.
  - P0 scope: pointer, FFI and struct/enum layout validation.
- **Entry gate:** Stage B closed; MOD-BC, LEX-BC and NCL-BC closed (section 6.1); FFI RFC approved. FFI-C1 has no technical dependency on LEX-BC; running it earlier requires a separate explicit owner decision.
- **Exit proof:** a desktop Logicodex application using SQLite and Raylib,
  built through package tooling and generated bindings.
- **Non-goals:** universal C importer; C++ interop; static/shared library
  output; Windows or macOS ABIs; network package registry.

### Stage D — Language Maturity & Bootstrap → Self-Hosting Preview

Sub-milestones close independently, in this order unless an RFC reorders them:

- **D1** CPB-5 first self-hosting loop. Not blocked by traits.
- **D2** Full generic types and functions.
- **D3** Generic collections (`Vec<T>`, `Map<K, V>`), allocators and the
  complete memory contracts.
- **D4** Traits / interface abstraction.
- **D5** HIR interpreter (LIM-2) as reference evaluator: compiler subset
  execution, differential testing against LLVM output, compile-time evaluation
  under approved contracts. A smaller reference subset (LIM-2a: numeric
  evaluation, control flow, pure functions) may be built during B or C, but it
  is optional there and never a Beta gate.
- **D6** `ldx-fmt` and LSP completion and rename (the LSP foundation moved to
  Stage C).
- Change-impact analysis and suggested corrections may be considered with D6 if earlier compiler queries have proved useful. They are not D6 exit conditions.
- **Cross-milestone transfer note:** selected D2 to D5 obligations may transfer to LEX-BC only through the crosswalk in the approved LEX-BC RFC. Until that RFC is approved, D1 to D6 scope is unchanged. A transferred obligation is qualified once, in its owning milestone, and recorded as satisfied by that evidence.
- Across D: LIM-1 — formal semantics, numeric semantics, ABI and data layout
  contracts, undefined-behavior boundaries. P0 scope: generics, traits and
  ownership diagnostics.
- **Assurance:** **V4 differential execution** and **V5 formal core
  semantics**, including the memory model core calculus (section 7).
- **Entry gate:** Stage C closed.
- **Exit proof:** a native compiler component that uses generic collections,
  with interpreter and LLVM outputs matching on its conformance suite.
- **Non-goals:** full self-hosting; alternative production backends.

### Stage E — Runtime & Web

- **Goal:** concurrent services and web targets, without making runtime
  mandatory.
- **Scope:**
  - Optional concurrent runtime profile: actors, M:N scheduler, channels,
    supervision, deterministic execution profile, runtime capability
    enforcement.
  - Networking (TCP, UDP, HTTP) and JSON serialization.
  - **WASM/WASI** profile: CLI and compute modules, tested in Wasmtime.
  - **WASM/Browser** profile: Raylib through Emscripten, including JavaScript
    glue, canvas and event-loop adaptation, with application logic kept in
    shared `.ldx` source.
  - Static and shared library generation; extended C export.
  - **Sandboxed C library profile:** behavioral policy over C code (for
    example "may write this database file, may not open network sockets") is
    enforced only through isolation: an OS sandbox (seccomp-bpf and Landlock
    on Linux) and/or running the C library inside a WASM sandbox in the style
    of RLBox. Policy is declared alongside `ffi.allow`. In-process C code
    without a sandbox is documented as unconstrained.
  - **Actor memory isolation:** actor heaps are isolated with
    capability-scoped allocators; cross-actor data moves by copy or explicit
    transfer.
  - **Zero-cost-when-unused runtime capabilities:** runtime capability checks
    occur only at FFI and mailbox boundaries. A benchmark gate proves no
    measurable regression for programs that do not select the runtime profile,
    and no loss of LLVM inlining or vectorization inside actor bodies.
  - **V3 policy model** for runtime capability decisions (section 7).
- **Entry gate:** Stage D closed (D1–D4 at minimum).
- **Exit proof:** a Raylib application running on desktop and in the browser
  from shared source, talking to an HTTP backend written in Logicodex.
- **Non-goals:** runtime linked into freestanding or hosted programs that do
  not request it.

### Stage F — Platform Qualification

- **Goal:** the same application and kernel qualify across operating systems
  and CPU architectures.
- **Scope:** explicit target-triple support matrix with support tiers; ABI
  lowering for Win64 and AAPCS64; Linux, Windows and macOS hosted targets;
  x86-64, ARM64 and RISC-V freestanding targets; debug information; full
  debugger support on every qualified platform (variables, types and
  stepping), extending the Stage C line-table baseline; multi-architecture CI.
- **Entry gate:** Stage E closed.
- **Exit proof:** one common application passes on three operating systems,
  and one common freestanding kernel boots on three CPU architectures in QEMU.
- **Non-goals:** platforms outside the published support matrix.

### Stage G — Production Community Compiler → Stable 1.0

- **Goal:** a production-qualified, self-hosting Community release.
- **Scope:** LIM-5 full self-hosting with a three-stage bootstrap; package
  registry; production LSP; complete language, stdlib and tooling
  documentation; public API and compatibility policy; security review;
  release qualification suite.
  - **Language-pack system:** surface syntax is a projection of the canonical
    AST; `ldx fmt --lang=<pack>` re-renders any source in any approved pack. A
    third approved pack (Bahasa Indonesia proposed) with V2 identity evidence
    and a complete diagnostic catalog is the proof of generality.
  - **V6 independent security audit** (section 7).
  - **Progressive governance:** once at least three active maintainers exist,
    a technical steering committee or foundation charter replaces owner-only
    closure authorization for Community decisions.
- **Entry gate:** Stage F closed; feature scope frozen before `1.0.0-rc.1`.
- **Exit proof:** reproducible self-hosting bootstrap (stage 2 matches stage 1
  for equivalent input, target and deterministic build environment) and a
  passing production qualification suite.
- **Non-goals:** alternative backends; identical binaries across different
  host operating systems.

### Stage H — Enterprise Engineering: Backend Independence and Measurement Infrastructure *(post-stable, separately authorized)*

- **Goal:** backend independence and a backend-independent measurement and evidence infrastructure, without changing Core language semantics. Stages A–G remain the primary development roadmap for the Logicodex Core language and toolchain.
- **Scope:**
  - LIM-3 Logicodex bytecode (LDB), verifier and VM with sandboxed, deterministic execution;
  - LIM-4 independent native backend;
  - LLVM remains the optimized production backend;
  - **LDX Measurement & Evidence Layer (MEL):** a lean, modular, backend-independent infrastructure for objective measurement of software and execution parameters; defined measurement methods and parameter specifications; reproducible measurement records and evidence; evidence integrity, traceability and provenance; and extensible measurement adapters across supported backends.
- **MEL boundary:** MEL is strictly limited to measurement and evidence generation. It does not determine conformity, safety, quality, risk acceptance or certification outcomes.
- **Invariants:** `semantic_gate` remains the sole Meaning Authority; canonical HIR remains the shared semantic representation; Enterprise capabilities preserve Core language compatibility; no mandatory runtime is introduced; existing licensing arrangements are unchanged.
- **Entry gate:** Stage G closed and a dedicated architecture RFC approved.
- **Exit proof:** a common conformance suite producing matching observable behavior through LLVM, the VM and the native backend. The MEL exit proof is defined by the Stage H architecture RFC.
- **Non-goals:** removing LLVM; a mandatory runtime; conformity, safety, quality, risk-acceptance or certification determinations; any change to Core semantics. Stage H does not block Logicodex being production-grade.

## 7. Cross-stage tracks

| Track | A | B | C | D | E | F | G |
|---|---|---|---|---|---|---|---|
| P0 diagnostics / type checking | active pipeline | numeric, string, array | pointer, FFI, layout | generics, traits, ownership | runtime | platform | qualification |
| Memory model | — | RFC; strings, allocation, bounds | pointer lifetime, FFI ownership | full model, allocators | runtime ownership | — | stability |
| Bilingual syntax + diagnostics | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Native test framework | — | first slice | library testing | generics-aware | — | — | stable |
| Interop direction | — | — | call C; minimum export | — | libraries out | — | stable ABI policy |
| Performance and security regression | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Trust-state and documentation hygiene | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Assurance and Verification (Community) | — | V1, V2 | V1, V2, V3 (FFI policy) | V1–V5 | V3 (runtime capabilities) | V1–V5 continue | V6 audit |

A capability is promoted only with complete diagnostics for its own scope.
Diagnostics are not built for features that do not exist yet.

### 7.1 Assurance and Verification (Community)

Each layer is cheap enough for a small team and strengthens the existing
fail-closed invariant.

| Layer | What | Stage | Gate status |
|---|---|---|---|
| V1 Fuzzing | Coverage-guided fuzzing of lexer, parser, HIR lowering and `semantic_gate`; any panic or silent acceptance is a defect | B onward | Harness required at B closure; continuous after |
| V2 Dictionary identity | The same program in Malay and English spelling produces an identical canonical AST and HIR | B onward | Required at B closure; extended per language pack |
| V3 Policy model checking | The capability and FFI policy decision logic modelled in a small checker (Alloy, TLA+ or equivalent) | C (FFI policy), E (runtime capabilities) | Required for each policy surface at its stage closure |
| V4 Differential execution | Interpreter (LIM-2) and LLVM outputs compared on the conformance suite | D onward | Required at D closure |
| V5 Formal core semantics | Mechanized semantics for the canonical HIR core subset, including the memory model's core calculus | D | Required for the subset only |
| V6 Independent audit | Third-party security review of compiler, FFI boundary and runtime | G | Required for Stable 1.0 |

Non-goals of this track: a formal proof of the whole compiler; a formal proof
attached to every stage; proof maintenance that blocks ordinary development.
This track is roadmap direction only and authorizes no implementation.

### 7.2 Community and Assurance boundary

The Assurance edition remains separate and private. Stage H Enterprise Engineering (section 6) is a roadmap stage, not the Assurance edition: MEL produces measurements and evidence only, and every conformity, safety, quality, risk-acceptance or certification determination stays on the Assurance side of this boundary.

| Belongs to Community | Belongs to Assurance |
|---|---|
| Fail-closed compiler, V1–V6 verification layers | Tool qualification artifacts (for example IEC 61508 / DO-330 style evidence) |
| FFI boundary checks, generational handles, verified binding layout | Auditor-facing trace and evidence packages |
| Sandboxed C library profile | Extended formal proofs beyond the Community core subset |
| Formal core semantics for the HIR subset | Certification-oriented safety-critical profiles |
| Independent security audit for Stable 1.0 | Customer-specific assurance policy |

Assurance may consume Community meaning but must not redefine it (existing
locked fact). Community must not claim safety-critical suitability.

## 8. Milestone closure

A stage or sub-milestone closes only when all of the following are present on
the target branch:

1. **Functional demonstration** — a real program written in `.ldx`, not a
   hardcoded or special-cased path.
2. **Conformance evidence** — positive, negative and boundary tests.
3. **Regression evidence** — every earlier capability still passes.
4. **Architecture integrity** — no ownership drift and no bypass of
   `semantic_gate`.
5. **Bilingual evidence** — Malay and English syntax and diagnostics for every
   new surface.
6. **Reproducibility** — the evidence regenerates from a clean checkout.
7. **Release qualification** — platform and artifact verification for the
   stage's declared scope.
8. **Owner authorization** — evidence reviewed and closure approved by the
   owner, recorded in `CHANGELOG.md` and `current-authority.md`.

## 9. Target capability by stage

✓ means the capability is a qualified deliverable once the stage closes. It is
not a statement of current implementation status.

LEX-BC and NCL-BC deliverables are qualified at their own closure and count as available from Stage C onward. The exact capability rows are added by the LEX-BC RFC after LEX-00, not by this amendment.

| Capability | A | B | C | D | E | F | G | H |
|---|---|---|---|---|---|---|---|---|
| Fail-closed semantic foundation | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Practical CLI, file and text processing | — | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Float and C-width numerics | — | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| `Option<T>` / `Result<T, E>` | — | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Calling C libraries (Linux x86_64) | — | — | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Desktop graphics (Raylib) and SQLite apps | — | — | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Generated C bindings, local packages | — | — | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Generic collections and traits | — | — | — | ✓ | ✓ | ✓ | ✓ | ✓ |
| First self-hosting loop | — | — | — | ✓ | ✓ | ✓ | ✓ | ✓ |
| Formatter and LSP | — | — | — | ✓ | ✓ | ✓ | ✓ | ✓ |
| Concurrent runtime, networking | — | — | — | — | ✓ | ✓ | ✓ | ✓ |
| WASI and browser applications | — | — | — | — | ✓ | ✓ | ✓ | ✓ |
| Library output for other languages | — | — | — | — | ✓ | ✓ | ✓ | ✓ |
| Windows, macOS, ARM64, RISC-V | — | — | — | — | — | ✓ | ✓ | ✓ |
| Full self-hosting, package registry | — | — | — | — | — | — | ✓ | ✓ |
| Independent VM and native backend | — | — | — | — | — | — | — | ✓ |
| LDX Measurement & Evidence Layer (MEL) | — | — | — | — | — | — | — | ✓ |
| Fuzzing and dictionary identity evidence (V1, V2) | — | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Verified C binding layout, boundary checks, FFI policy model (V3) | — | — | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Formal core semantics and differential execution (V4, V5) | — | — | — | ✓ | ✓ | ✓ | ✓ | ✓ |
| Sandboxed C library profile, runtime capability model (V3) | — | — | — | — | ✓ | ✓ | ✓ | ✓ |
| Independent security audit (V6), language packs | — | — | — | — | — | — | ✓ | ✓ |

## 10. Recorded decisions

1. Eight stages, A–H, each closed by section 8.
2. C interoperability and Raylib desktop define Beta (Stage C).
3. CPB-2 is split into CPB-2S (Stage A) and CPB-2L (Stage B).
4. Minimal monomorphized generics for enums and functions enter at Stage B;
   full generics and traits at D2–D4.
5. The memory model is designed once, in a Stage B RFC, and implemented in
   forward-compatible slices across B–D.
6. The HIR interpreter is a reference evaluator. Its reduced subset is
   optional before Stage D and never gates Beta.
7. Beta platform scope is Linux x86_64 System V only.
8. Bilingual syntax and diagnostics are a closure gate at every stage.
9. Runtime is an opt-in profile; WASM is split into WASI and Browser profiles.
10. Stable Community is `1.0.0`. VM and native backend come after it and do
    not require `2.0.0` unless the public API breaks.
11. Claims are evidence-bounded per scope and profile (section 4).
12. A Community Assurance and Verification track (V1–V6) runs across stages.
13. The memory model is selected by RFC after evaluating non-borrow-checker
    models, with per-profile guarantees stated.
14. Generated C bindings require compiled layout assertions and explicit
    ownership/nullability contracts.
15. LSP foundation and DWARF line tables move to Stage C.
16. Behavioral control over C libraries is provided only by the Stage E
    sandbox profile.
17. Surface syntax is a projection over the canonical AST; a third approved
    language pack is a Stage G proof.
18. Governance opens progressively: public RFCs at Beta, steering committee
    or foundation at Stage G once the maintainer threshold is met.
19. LEX-BC (language expressiveness) is a permanent inter-stage milestone after MOD-BC and before NCL-BC and Stage C. Its P0 scope is hard-capped and selected after LEX-00 on the post-MOD-14 tree. Scope candidates are drawn from the FUT register, not from a parallel catalogue.
20. NCL-BC (native core library qualification) follows LEX-BC and precedes Stage C. Small native libraries written during LEX-BC are reference workloads, not frozen production APIs.
21. Confirmed correctness defects in closed stages are repaired through bounded owner-authorized fixes with targeted revalidation. Stage B stays closed, and its general audit is not reopened.
22. Stage H is repositioned as Enterprise Engineering — Backend Independence and Measurement Infrastructure (owner directive `OD-STAGE-H-ENTERPRISE-01`, 2026-12-19). It retains LIM-3, LIM-4 and LLVM as the optimized production backend, and adds the LDX Measurement & Evidence Layer (MEL), limited to measurement and evidence generation. Placement only: implementation, architecture selection, procurement and qualification remain deferred to Stage H authorization; licensing, edition and commercial model are reserved for a separate owner decision.
23. Read-only compiler queries are placed in a planning window after LEX-BC (`OD-TOOL-QUERY-01`, 2026-12-25). Placement only: no stage, gate or implementation is authorized.
24. Optimization for native builds, JSON diagnostics, compiler facts and first explanations are placed after LEX-BC (`OD-COMPILER-INTERFACE-01`, 2026-12-29). Program arguments and binary file input and output need an approved RFC. No stage or gate is added.

### 10.1 Considered and not adopted as stated

Rationale only; these rows are not recorded decisions and authorize nothing.
References to "section 4 layers" below mean the V1–V6 layers in section 7.1.

| Proposal | Decision | Reason |
|---|---|---|
| Formal proof of every invariant at every stage closure | Replaced by section 4 layers | Proof maintenance at that scale would halt a small team |
| Whole-language memory safety proof without any borrow-style or runtime mechanism | Replaced by Stage B RFC plus V5 core proof | Static use-after-free and data-race freedom requires ownership typing, GC, or runtime checks |
| Language-level enforcement of what in-process C code may do | Replaced by Stage E sandbox profile | C code shares the address space; only isolation can constrain it |
| Formally SMT-proved bindings | Replaced by compiled C layout assertions and ABI round-trip tests | Equivalent assurance for layout at far lower cost; ownership cannot be derived from headers |
| Full LSP, debugger and registry at Beta | Partially adopted (Stage C LSP foundation and line tables) | Full scope would delay Beta |
| Steering committee before contributors exist | Deferred to Stage G with a maintainer threshold | Governance without members is overhead |
| Arbitrary organization dictionaries in shared code | Not adopted | Fragments readability; approved packs plus projection instead |
| Safety-critical use "with full confidence" in Community | Not adopted | Requires tool qualification, which is Assurance scope |
| First-class view or reference types with lifetimes in LEX-BC | Not adopted | Conflicts with M13 (D7, D12). Parameter-only views are the design direction. |
| Traits as mandatory P0 | Not adopted as stated | Trigger-gated P1 |
| Capturing closures and allocator interfaces in LEX-BC | Deferred | Escape and lifetime problems; FUT-04 |
| Moving all Stage D features before Stage C | Not adopted | Unbounded scope; Beta delay |
| Automatic source rewriting or repair by the compiler | Deferred | A suggestion is not proof of correctness; the user must validate the change |
| A separate dialect, grammar or feature catalogue for tools | Not adopted | It would compete with the dictionary and `semantic_gate` |

## 11. Change control

- Changes to stage placement, stage order or recorded decisions require owner
  approval and an update to this file, `CHANGELOG.md`, and any affected
  subordinate record in the same change.
- Each stage needs its own RFC before implementation, stating entry gate, exit
  gate, dependencies, non-goals and authorization boundary.
- Detailed implementation plans belong in stage RFCs, not here.
