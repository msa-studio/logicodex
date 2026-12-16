# MOD-BC Work Order — execution plan and Owner Amendment A-MOD-1

**Decision ID:** `OD-MOD-BC-A-MOD-1`
**Date:** 2026-12-16
**Addressed to:** implementation agent (Awang)
**Repository:** `msa-studio/logicodex`
**Baseline:** `main` at `a10be6dcb9935e48179ae9b6817838ab1e788ef3` (PR #195)
**Commit this file as:** `docs/governance/mod-bc-work-order-a-mod-1.md`, verbatim, in MOD-00.
**Supersedes:** the separate draft `mod-bc-owner-amendment-a-mod-1.md` of the same date. Use this file only.

---

## Owner approval

I, `adyabd79`, owner of Logicodex, approve this work order in full:

1. **MOD-BC is authorised to start**, subject to the entry gate in Part II section 1.
2. **Decisions D-MOD-1 to D-MOD-8** in Part II section 2 are accepted as written.
3. **A limited CPB-3 freeze exception** is granted for MOD-LV1 and MOD-LV2 only, exactly as Part II section 3 defines it. It closes when MOD-LV2 merges.
4. **The PR sequence, rules and cards** in Part II sections 4 to 8 are the binding instructions for MOD-BC.

This approval does not authorise Stage C work, any release, any change to language semantics, or any deletion of quarantined code.

**Signed:** adyabd79 — **ACCEPT** — 2026-12-16

---

## How to use this file

- **Part I** explains why the work is shaped this way: the measured state of the code, the gaps found in the 2026-12-04 plan, and the target architecture. It is context, not instruction.
- **Part II** is the instruction. Follow it PR by PR.

**Amends:** `docs/governance/stage-bc-modularization-gate-and-lmams.md` (2026-12-04). That document stays in force: its direction (section 1), isolation rules (section 2), acceptance checklist (section 7), stop conditions (section 8) and LMAMS (section 9) apply to every PR. Where this file and that document differ, this file wins.

---

# Part I — Context

## I.1 Summary

MOD-BC runs as **19 core PRs plus 3 function-decomposition PRs**, all behaviour-neutral except the listed CLI changes of MOD-LV2, in four phases. The owner-approved MOD-00 to MOD-13 skeleton of 2026-12-04 stays, reordered and extended with what the code shows at `a10be6d`.

The largest files grew 12–19% during Stage B, and the 2026-12-04 plan missed five things that would block or weaken it:

1. Five two-way dependency cycles between modules. Splitting files without breaking these first moves the tangle into more files.
2. The Gatekeeper 500-line size gate. Every move PR fails it unless move-only PRs get a verified exception.
3. Pipeline orchestration lives in `main.rs`, not in the library, so the library has no single compile entry point.
4. Production runs full semantic validation twice per compile: `main.rs` validates, then codegen revalidates.
5. About 3,000 lines are not compiled at all (`src/net/`, two `src/os/` files), and about 6,200 more are legacy (`semantic`) or reached mainly from tests (`tier2`, apart from its 325-line `gate` file).

Legacy release names also go first. The code still routes everything through names such as `CompilerPipeline::V130`, `compile_v130_lowered` and the `v130-check` command, although there has been one engine for a long time. MOD-LV1 and MOD-LV2 remove them before any file moves, and a hygiene rule stops them coming back.

The main maintainability gains are one module graph, explicit layers enforced by a test, and cohesive submodules. The main optimisation gains are a faster build (the binary stops compiling a second copy of the compiler) and one validation pass instead of two.

## I.2 Current state at `a10be6d`

`src/` holds 54 Rust files and 39,338 lines. Five files hold 53% of it.

| File | Lines now | Lines on 2026-12-04 | Inline test lines | Functions | Longest functions (lines) |
|---|---|---|---|---|---|
| `codegen.rs` | 6,844 | 6,129 | 727 | 155 | `emit_hir_expr` 679, `emit_hir_stmt` 320, `emit_hir_call` 247 |
| `hir.rs` | 5,354 | 4,820 | 236 | 116 | `lower_expr` 432, `lower_module_with_metadata` 230, `lower_program_with_tests` 195 |
| `semantic_gate.rs` | 4,740 | 3,967 | 1,200 | 120 | `check_callable_metadata_integrity` 290, `check_statement` 229, `check_expression` 226 |
| `parser.rs` | 2,115 | 1,978 | 92 | 73 | `primary` 368, `parse_type` 187 |
| `main.rs` | 1,748 | 1,615 | 44 | 53 | `compile_v130_pipeline` 149, `compile` 126 |
| `semantic.rs` (legacy) | 1,341 | 1,337 | 0 | 30 | `expression` 401, `statement` 320 |
| `lexer.rs` | 1,166 | 1,162 | 62 | 28 | `default_aliases` 282 |

Other facts:

- **Two module graphs.** `main.rs` declares its own 17 `mod …;` lines while `lib.rs` declares the same modules as `pub mod`. The binary compiles a second copy of the compiler and also calls `logicodex::tier2::gate` from the library, so it mixes both graphs.
- **Pipeline in the binary.** `lower_with_modules`, `compile_v130_pipeline`, `v130_validate_file`, `io_gate_for`, raylib registration and the tier2 capability check all live in `main.rs`, which also builds `semantic_gate::SemanticContext` from its 11 public fields.
- **Double validation.** `compile_v130_pipeline` calls `check_lowered_module`, then `codegen::compile_v130_lowered_with_gate` calls `validate_lowered_module_with_gate` again on the same module.
- **Dependency cycles.** `ffi↔hir`, `ffi↔types`, `layout↔types`, `lexer↔messages`, `messages↔parser`. `span` also imports `messages`, and `codegen` imports `semantic_gate` directly.
- **Unused contract.** `codegen_contract::CodegenBackend` is frozen, but only a test mock implements it.
- **Code not compiled.** `src/net/` (10 files, 2,326 lines; `pub mod net` is commented out), `src/os/interrupts.rs` and `src/os/source_provider.rs` (626 lines).
- **Legacy and narrow code.** `semantic` + `semantic/` (2,524 lines) is `LegacyReferenceOnly`; `tier2/pass.rs` still uses `SemanticError`. `tier2` (3,696 lines) reaches the binary only through `tier2::gate`.
- **Second keyword source.** `lexer::default_aliases()` (282 lines) is merged after `dict/core_map.json` with `or_insert`: the dictionary wins and code silently fills gaps.
- **Wide public surface.** `pub` items: `hir` 83, `types` 62, `messages` 43, `span` 30. CPB-3 freezes 52 items; integration tests use at least 69 more `logicodex::` paths.
- **Tests and gates.** 95 test files, 1,296 `#[test]` functions; 75 test files drive the CLI binary. Gatekeeper fails PRs over 500 changed lines without `size-exception`.
- **Legacy release names.** 93 matches in `src/` (58), `tests/` (28), `benches/` (4), `fuzz/` (3). `CompilerPipeline` has one variant, `V130`; the CLI offers `--pipeline` (default `v1.30`, six spellings for one engine) and `v130-check`; codegen keeps a retired `compile_v130` stub. The version-hygiene gate currently *requires* three of these markers in `main.rs`.

## I.3 Gaps in the 2026-12-04 plan

| ID | Gap | Effect if left | Fix in this work order |
|---|---|---|---|
| G1 | Entry gate names `stage-b-closure.json`, which does not exist. | Gate cannot be proven. | Part II section 1; D-MOD-1. |
| G2 | "Move-only size class" exists only in words; Gatekeeper knows only `size-exception`. | Every split PR fails Gatekeeper or needs an unchecked exception. | `verify_move_only.py` (MOD-01); D-MOD-2. |
| G3 | No step breaks the five cycles; dependency rules omit `types`, `layout`, `ffi`, `span`, `messages`, `module_loader`. | Splits copy the cycles into submodules. | MOD-04 before any split; ratchet test from MOD-01. |
| G4 | MOD-02 moves the CLI but leaves the pipeline with it. | Library still has no compile entry. | MOD-02a (one graph) and MOD-02b (`driver` + binary-only `cli`). |
| G5 | Double validation not mentioned. | Every compile validates twice. | MOD-05; D-MOD-7. |
| G6 | `CodegenBackend` assumed to be the switch boundary. | "Switchable backend" only on paper. | D-MOD-4: contract-only, recorded. |
| G7 | Legacy quarantine ran last, in parallel. | ~9,000 dead/legacy/narrow lines carried through every PR. | MOD-03, right after one graph. |
| G8 | Giant functions out of scope. | `emit_hir_expr` (679 lines) stays the hardest place to change. | MOD-D1 to MOD-D3; D-MOD-6. |
| G9 | No rule for ~2,300 lines of inline tests. | Façades stay large. | Each split moves its inline tests. |
| G10 | `default_aliases` duplicates the dictionary in code. | Two keyword sources, silent fallback. | Recorded in MOD-06; D-MOD-5 defers the move. |
| G11 | Legacy release names remain in code, CLI and the hygiene gate. | Future work reads release history into current names. | MOD-LV1, MOD-LV2; D-MOD-8. |

## I.4 Target architecture

Imports point down only. Stages run left to right; only `semantic_gate` creates `ValidatedHir`, and codegen's production entry accepts nothing else.

```
L4 Binary          main.rs (<= 50 lines)        cli/ (clap args, dispatch, rendering; binary only)
                                     |
L3 Library driver  driver: session, lower, check, compile, test (one library entry point)
                                     |
L2 Pipeline stages lexer -> parser -> hir lowering -> semantic_gate ==ValidatedHir==> codegen
                   codegen/target/: linux_x86_64, freestanding, wasm (MOD-12)
                   also at stage level: module_loader, ffi bindings, lod, package
                                     |
L1 Data model      ast | hir model | types, layout | abi (new) | naming (new)
                                     |
L0 Foundation      span: positions, Diagnostic   |   messages: ms and en catalog
```

`abi` takes the ABI data types out of `ffi`; `naming` takes symbol mangling out of `module_loader`. The `src/name.rs` + `src/name/` façade layout of LMAMS 9.1 applies inside every box. MOD-00 confirms the map before any move.

## I.5 Limits of these measurements

- All numbers are static measurements of the source at `a10be6d`. The project was not built during planning (the planning workspace had LLVM 18; the project pins `inkwell` to LLVM 23.1). MOD-01 records build time, binary size and compile time.
- Function lengths came from a brace-counting script and may be off by a few lines; MOD-00 re-measures with a parser-based tool.
- The dependency graph counted `crate::` paths and `use` lines between top-level modules; it does not see edges through re-exports or macros.

---

# Part II — Instructions

## 0. Read first

1. `docs/architecture/current-authority.md` (per `AGENTS.md`).
2. `docs/governance/stage-bc-modularization-gate-and-lmams.md`.
3. This work order.

Then start with MOD-00. Do **one PR at a time**, in the order of section 4. Each PR stops at "ready for owner review"; do not start the next PR until the owner merges the previous one, unless section 4 marks two PRs as parallel and the owner says so.

---

## 1. Entry gate (D-MOD-1)

The 2026-12-04 document names `docs/governance/stage-b-closure.json`, which does not exist. The entry gate is **replaced** by these checks. All must hold before MOD-00 merges:

| # | Check | How to prove it |
|---|---|---|
| E1 | Stage B, MEM-B and CPB-3 closed | `docs/governance/stage-b-memory-track-closure.json`, `docs/governance/stage-b-d19-final-audit-20261216/`, owner decision `OD-STAGE-B-FINAL-ACCEPTANCE-01` (PR #194, merge `5c6dc80`) |
| E2 | CPB-3 freeze record and test merged | `docs/architecture/compiler-api-freeze.md` status `FROZEN_ACCEPTED`; `tests/cpb3_api_freeze.rs` present |
| E3 | No known lowering gaps | `docs/governance/stage-b-known-lowering-gaps.json` → `gaps` empty |
| E4 | Malay review complete | `dict/lang/ms.review.json` → `status: REVIEWED`, `pending: 0` |
| E5 | Post-merge CI green | CI run on `main` at `a10be6d` (run #515) concluded **success**. At the time of writing it was still in progress. If it failed, stop and report. |
| E6 | Off-machine evidence copy | **Owner action.** The owner confirms in the MOD-00 PR conversation that a copy of `stage-b-post194-evidence-20261216.tar.gz` exists outside the host machine. Do not block MOD-00 drafting on this; block MOD-00 merge only. |

Record E1–E6 with links and SHAs in `docs/architecture/modularization-audit.md`.

---

## 2. Owner decisions (signed)

| ID | Decision |
|---|---|
| D-MOD-1 | Entry gate = section 1 of Part II. |
| D-MOD-2 | **Move-only size class.** A PR may carry the `size-exception` label when (a) `scripts/dev/verify_move_only.py` passes on every commit marked move-only, and (b) the PR's non-move commits total **500 changed lines or fewer**. Gatekeeper itself is not changed. The PR body must paste the verifier output. |
| D-MOD-3 | **Quarantine, not delete.** `src/net/` (10 files) and the unwired `src/os/interrupts.rs`, `src/os/source_provider.rs` move to `research/quarantine/` with a README (origin commit, lines, reason). `src/semantic.rs` + `src/semantic/` stay in place, marked legacy, until `tier2` no longer needs `SemanticError`. `src/tier2/` stays; its non-`gate` files get a lifecycle note. Any deletion is a later, separate owner decision. |
| D-MOD-4 | `codegen_contract::CodegenBackend` stays **contract-only** during MOD-BC. The LLVM backend does not implement it. Record this in the MOD-05 boundary note; revisit at FUT-40. |
| D-MOD-5 | `lexer::default_aliases()` stays as it is during MOD-BC. MOD-06 documents it in `lexicon.rs`. Moving it into `dict/` is a post-MOD-BC behaviour PR with its own decision on `--dict` override semantics. |
| D-MOD-6 | Function decomposition is **in scope for three functions only**: `parser::primary`, `hir::lower_expr`, `codegen::emit_hir_expr` (MOD-D1 to MOD-D3). No other function is restructured in MOD-BC. |
| D-MOD-7 | Production validates **once**. The driver calls `semantic_gate::validate` then a codegen entry that takes only `ValidatedHir`. The old codegen entry keeps its defensive check for direct library callers and tests. |
| D-MOD-8 | **Legacy release names are removed outright, with no deprecated aliases.** Scope and the freeze exception are in section 3. |

---

## 3. CPB-3 freeze exception (D-MOD-8)

The owner grants a **limited exception** to `docs/architecture/compiler-api-freeze.md` ("Compatibility rules", item 1) for MOD-LV1 and MOD-LV2 **only**.

### 3.1 Allowed

| Item | Change | Frozen? |
|---|---|---|
| `logicodex::parser::CompilerPipeline::V130` | Rename variant to `CompilerPipeline::Hir`. The type, `Default`, and `Parser::with_pipeline(CompilerPipeline)` stay. `CompilerPipeline::default()` returns `Hir`. | Type frozen; variant renamed under this exception |
| `impl FromStr for CompilerPipeline` | Delete (MOD-LV2). | Trait impl on a frozen type; removed under this exception |
| `codegen::compile_v130_lowered`, `codegen::compile_v130_lowered_with_gate` | Rename to `compile_lowered`, `compile_lowered_with_gate`. Behaviour and messages unchanged. | Public, not frozen |
| `codegen::compile_v130` and `PLAIN_HIR_CODEGEN_RETIRED` | Delete (retired stub that only returns an error). | Public, not frozen |
| CLI `--pipeline` on `compile` and `check` | Delete. | CLI surface |
| CLI subcommand `v130-check` | Rename to `self-check`; help text says what it checks. | CLI surface |
| Catalog key `parser.unrecognized_pipeline` | Retire through `retired_catalog_keys` in `docs/governance/stage-b-diagnostic-identities.json`, in `dict/messages.json` and `dict/lang/ms.json`, and in `tests/fixtures/nr3_m2/render_pins.json`. | Diagnostic identity |
| Tests, benches, fuzz | Edit only to follow the renames and deletions above (including the test that asserted the `compile_v130` error, and `tests/freestanding_v144_gaps.rs` → `tests/freestanding_gaps.rs`). | — |
| Gate scripts | `scripts/dev/verify_version_reference_hygiene.py` and `scripts/dev/test_version_reference_hygiene.py`: remove the three required markers (`default_value = "v1.30"`, `name = "v130-check"`, `CompilerPipeline::V130`) and add a rule that **fails** on any release-tagged identifier in `src/`, `tests/`, `benches/`, `fuzz/`. | Integrity gate |

### 3.2 Not allowed

- Any other change to the 52 frozen items, their paths or signatures.
- Any change to language semantics, HIR shape, diagnostics other than the retired key, codegen output, ABI or layout.
- Any alias, shim or `#[deprecated]` path for the removed names.

### 3.3 Records

- In MOD-LV1, add a dated section **"Exception OD-MOD-BC-A-MOD-1 (D-MOD-8)"** to `docs/architecture/compiler-api-freeze.md` listing exactly the rows of 3.1 that touch frozen items. Do not rewrite earlier sections.
- In MOD-LV2, add a `CHANGELOG.md` entry under **Breaking changes**: every removed spelling (`--pipeline v1.30|V130|130|v1.21|V121|121`, `v130-check`, `CompilerPipeline::V130`, `codegen::compile_v130*`) and its replacement.
- After MOD-LV2, the exception is closed. Every later MOD PR follows the freeze with no exception.

### 3.4 What is a release-tagged name

Matches of `v1[._]?[0-9]{2}\b`, `v[0-9]{3}\b`, `V1[0-9]{2}` (case-insensitive) that name a past Logicodex release.
**Keep:** LLVM versions (`llvm23`, `23.1.x`), governance IDs (`CPB-2`, `NR-3`, `PR-29`, `A28-2`, `D19`), and everything in `docs/archive/**`, `scripts/_archive/**`, `scripts/validators/_archive_pre_hir/**`, `spec/v*/**`, `CHANGELOG.md` history and governance records — these are provenance.

---

## 4. Execution order

| # | PR | Title | Kind | Depends on |
|---|---|---|---|---|
| 1 | MOD-00 | Readiness audit and this work order | Docs and data | Section 1 |
| 2 | MOD-01 | Equivalence harness, baselines, move-only verifier, dependency ratchet | Tooling and tests | MOD-00 |
| 3 | MOD-LV1 | Remove legacy release names from code | Edit (renames) | MOD-01 |
| 4 | MOD-LV2 | Remove legacy release surface from the CLI | Edit, intended CLI change | MOD-LV1 |
| 5 | MOD-02a | One module graph | Edit, small | MOD-LV2 |
| 6 | MOD-02b | Library `driver`, thin `main`, binary-only `cli` | Move, then edit | MOD-02a |
| 7 | MOD-03 | Quarantine | Move | MOD-02b |
| 8 | MOD-04 | Layers and cycle break | Move, then edit | MOD-03 |
| 9 | MOD-05 | Stage contracts, `ValidatedHir`, single validation | Edit | MOD-04 |
| 10 | MOD-06 | Lexer split | Move | MOD-05 |
| 11 | MOD-07 | Parser split | Move | MOD-06 |
| 12 | MOD-08a | HIR model and symbols | Move | MOD-05 |
| 13 | MOD-08b | HIR lowering and walkers | Move | MOD-08a |
| 14 | MOD-09 | Semantic gate split | Move | MOD-08b |
| 15 | MOD-10 | Codegen split I | Move | MOD-05 |
| 16 | MOD-11 | Codegen split II | Move | MOD-10 |
| 17 | MOD-12 | Target policy boundary | Move, then edit | MOD-11 |
| 18 | MOD-D1 | Decompose `parser::primary` | Edit | MOD-07 |
| 19 | MOD-D2 | Decompose `hir::lower_expr` | Edit | MOD-08b |
| 20 | MOD-D3 | Decompose `codegen::emit_hir_expr` | Edit | MOD-11 |
| 21 | MOD-13 | Visibility, module map, LMAMS doc, final fitness rules | Edit and docs | MOD-07, MOD-09, MOD-12, MOD-D1–D3 |
| 22 | MOD-14 | Qualification and closure | Docs and evidence | MOD-13 |

Strictly sequential through MOD-05. After MOD-05, three chains touch disjoint files — lexer/parser (MOD-06, 07, D1), HIR/semantic (MOD-08a, 08b, 09, D2) and codegen (MOD-10, 11, 12, D3). Run them one PR at a time in table order unless the owner assigns a second agent.

---

## 5. Rules for every PR

These add to section 7 of the 2026-12-04 document.

1. **One PR, one subsystem, one kind of change.** A commit is either move-only or an edit. Move commits come first and are labelled `move:` in the subject.
2. **Equivalence zero diff** against the MOD-01 baseline. The only intended diffs in all of MOD-BC are the CLI changes of MOD-LV2 (section 3.1); re-record the baseline for those items only, in a separate commit that names them.
3. **Dependency ratchet.** From MOD-01, `tests/architecture_fitness.rs` compares top-level module edges with `research/mod_bc/allowed-edges.json`. Remove edges; never add one. Update the baseline file in the commit that removes the edge.
4. **Stable paths.** The 52 CPB-3 items and every `logicodex::` path used in `tests/`, `benches/`, `examples/`, `fuzz/` keep working through façade `pub use` re-exports. No test edits except moving inline unit tests, and the renames of MOD-LV1/LV2.
5. **No new crate, trait object, plugin, feature flag or runtime dependency** for modularity.
6. **Visibility only narrows.** Nothing becomes `pub` to make a move compile; use `pub(crate)` / `pub(super)`.
7. **Measured cost.** Report against the MOD-01 baseline: clean build time, incremental build after touching `codegen`, release binary size, corpus compile time (median of 5). A change over 5% needs a written reason.
8. **Gates.** `make quick` while iterating; `make integrity` before push (it already runs full `cargo test`; do not run it twice).
9. **Stop, don't improvise.** Any stop condition below, or anything not covered here: stop, write `OWNER-QUESTION:` in the PR body, and wait.

### PR body template

```
## MOD-<id> — <title>
Authority: OD-MOD-BC-A-MOD-1, card MOD-<id>
Modules touched and why each owns the change (LMAMS 9.5):
Commits: <sha> move: … | <sha> edit: …
verify_move_only.py output:
Equivalence harness: PASS / intended diffs listed
Ratchet: edges removed / added (must be none)
Measurements vs baseline: clean build, incremental build, binary size, corpus compile time
Freeze test: PASS
make integrity: PASS
OWNER-QUESTION: (if any)
```

---

## 6. PR cards

### MOD-00 — Readiness audit and this work order

- **Files:** `docs/architecture/modularization-audit.md`, `docs/architecture/module-inventory.json`, this file at `docs/governance/mod-bc-work-order-a-mod-1.md`, a measurement script under `scripts/dev/`. No source change.
- **Do:**
  1. Prove section 1 (E1–E5); leave E6 for the owner.
  2. Re-measure at current `main`: lines and inline-test lines per file, functions and the 20 longest per file (parser-based, not brace-counting), `crate::` edges per top-level module, two-way edges, `pub` / `pub(crate)` counts.
  3. List the test-visible surface: every `logicodex::` path in `tests/`, `benches/`, `examples/`, `fuzz/`, next to the 52 frozen items.
  4. Record reachability of `src/net/`, `src/os/interrupts.rs`, `src/os/source_provider.rs`, `semantic`, `tier2`, `ffi/raylib*`.
  5. Produce the release-name inventory (section 3.4 regex) as the MOD-LV1 hit list.
  6. Collect `MOD-NOTE:` items from Stage B PR bodies.
  7. Confirm or adjust the target layout per subsystem (section 7).
- **Expected numbers at `a10be6d` (verify, do not copy):** 54 `.rs` files, 39,338 lines; `codegen.rs` 6,844, `hir.rs` 5,354, `semantic_gate.rs` 4,740, `parser.rs` 2,115, `main.rs` 1,748; two-way edges `ffi↔hir`, `ffi↔types`, `layout↔types`, `lexer↔messages`, `messages↔parser`; 93 release-name matches in `src/`, `tests/`, `benches/`, `fuzz/`.
- **Accept:** numbers reproducible by the committed script; owner approves the target map.
- **Stop if:** E1–E5 cannot be shown.

### MOD-01 — Equivalence harness, baselines, move-only verifier, ratchet

- **Files:** `tests/mod_bc_equivalence.rs`, `scripts/dev/mod_bc_baseline.sh`, `scripts/dev/verify_move_only.py` (+ its tests), `tests/architecture_fitness.rs`, `research/mod_bc/baseline/`, `research/mod_bc/allowed-edges.json`.
- **Do:**
  1. Corpus: `examples/`, `tests/fixtures/`, `stdlib/`, the C0 corpus, exit-proof and integration fixtures; freeze with a SHA-256 manifest.
  2. Capture per file: tokens (`logicodex tokens`), AST and HIR `{:#?}` dumps through the library (no new CLI command), `check` diagnostics in `ms` and `en`, `--emit-ir` with documented normalisation, exit code and stdout of native runs, freestanding `nm -u`, and every `--help` output.
  3. Performance baseline: clean build, incremental build after touching `codegen.rs`, release binary size, corpus compile time (median of 5); record host, LLVM and Rust versions.
  4. `verify_move_only.py <commit>`: every added line must match a removed line (whitespace-insensitive) except an allowlist (`mod`, `use`, `pub use`, visibility words, file headers); prints unmatched lines; non-zero exit on failure.
  5. Ratchet test from current edges.
- **Accept:** harness passes twice in a row on unchanged code; verifier passes a commit that moves a function and fails one that edits it; ratchet green.
- **Stop if:** an output is non-deterministic and no owner-approvable normalisation rule fixes it.

### MOD-LV1 — Remove legacy release names from code

- **Authority:** section 3 (freeze exception).
- **Rename map** (confirm against the MOD-00 inventory; extend it for any hit not listed, using names that describe behaviour):

| Today | New |
|---|---|
| `CompilerPipeline::V130` | `CompilerPipeline::Hir` |
| `codegen::compile_v130_lowered`, `compile_v130_lowered_with_gate` | `compile_lowered`, `compile_lowered_with_gate` |
| `codegen::compile_v130`, `PLAIN_HIR_CODEGEN_RETIRED` | deleted |
| `declare_v130_function`, `emit_v130_function`, `emit_v130_extern_function` | `declare_hir_function`, `emit_hir_function`, `emit_hir_extern_function` |
| `compile_v130_pipeline`, `v130_validate_file`, `format_v130_diagnostic`, `format_v130_diagnostics`, `format_v130_span`, `run_v130_subsystem_self_check`, `v130_check` | `compile_pipeline`, `validate_file`, `format_diagnostic`, `format_diagnostics`, `format_span`, `run_subsystem_self_check`, `self_check` |
| layout probe name `"V130Probe"` | `"SelfCheckProbe"` |
| `tests/freestanding_v144_gaps.rs` | `tests/freestanding_gaps.rs` |
| release-tagged comments and file headers (e.g. `module_loader.rs` "v1.30", "Phase 2 Deployment Integration") | plain description of current behaviour |

- **Do:**
  1. One commit per row group; fix every caller in `src/`, `tests/`, `benches/`, `fuzz/`.
  2. Replace the test that asserted the `compile_v130` error with an assertion that the production path calls `compile_lowered*` only (`tests/semantic_authority_boundary.rs`, `tests/cpb2_callable_semantic_consumers.rs`).
  3. Hygiene gate: replace the `CompilerPipeline::V130` marker with `CompilerPipeline::Hir`; add the forbid-rule from section 3.1 (it may allow the two CLI markers until MOD-LV2).
  4. Add the exception section to `compiler-api-freeze.md` (section 3.3).
- **Accept:** release-name inventory shows no hits outside section 3.4 keep-list (except the two CLI markers left for MOD-LV2); equivalence zero diff on all CLI output; `cpb3_api_freeze.rs` green; `make integrity` green.
- **Stop if:** a release-tagged name sits in any other frozen path or in a diagnostic catalog key other than `parser.unrecognized_pipeline`.

### MOD-LV2 — Remove legacy release surface from the CLI

- **Authority:** section 3.
- **Do:**
  1. Delete `--pipeline` from `compile` and `check`, and the `pipeline` plumbing in `main.rs`.
  2. Delete `impl FromStr for CompilerPipeline`; retire `parser.unrecognized_pipeline` in all four places (section 3.1).
  3. Rename `v130-check` → `self-check` (enum variant `SelfCheck`), new help text.
  4. Hygiene gate: drop the remaining two markers; the forbid-rule now covers everything.
  5. `CHANGELOG.md` Breaking changes entry (section 3.3).
  6. Search scripts, CI, `Makefile`, `examples/`, active docs for `--pipeline` and `v130-check` outside archive zones; fix callers.
- **Accept:** equivalence zero diff except `--help` of `compile`, `check`, top-level and `self-check`; baseline re-recorded for those only; NR-3 enforcement and diagnostic-identity freeze green; release-name inventory empty outside the keep-list.
- **Stop if:** an external caller you cannot change depends on the removed CLI spellings.

### MOD-02a — One module graph

- **Files:** `src/main.rs` only.
- **Do:** delete the 17 `mod …;` lines; import from `logicodex::…`; keep `#[cfg(test)] mod io_gate_tests` working.
- **Accept:** equivalence zero diff; all help output byte-identical; clean build time recorded (a drop is expected).
- **Stop if:** something used by `main.rs` is private in the library — raise it; MOD-02b moves that code into the library.

### MOD-02b — Library driver, thin main, binary-only cli

- **Files:** new `src/driver.rs` + `src/driver/` (library: session setup, `lower_with_modules`, compile, check, test, self-check, I/O-gate and capability selection, raylib registration); new `src/cli/` declared only from `main.rs` (clap types, dispatch, rendering, logo), so the library gains no clap dependency.
- **Do:** move commits first, then one edit commit that adds the `driver` public functions and a `SemanticContext` constructor in `semantic_gate` (fields stay public; 4 test files build it directly).
- **Accept:** equivalence zero diff; `main.rs` ≤ 50 lines.
- **Stop if:** the driver needs a type that is not public; propose `pub(crate)` + a driver wrapper.

### MOD-03 — Quarantine (D-MOD-3)

- **Do:** move `src/net/`, `src/os/interrupts.rs`, `src/os/source_provider.rs` to `research/quarantine/` with a README; mark `semantic` and non-`gate` `tier2` files in the lifecycle record.
- **Accept:** build and tests unchanged; `scripts/dev/verify_code_lifecycle.py` updated and green.
- **Stop if:** any moved file is compiled under some `cfg` on a supported target.

### MOD-04 — Layers and cycle break

- **Target layers** (imports point down only): L4 binary (`main.rs`, `cli/`) → L3 `driver` → L2 stages (`lexer → parser → hir lowering → semantic_gate → codegen`, plus `module_loader`, `ffi` bindings, `lod`, `package`) → L1 data model (`ast`, `hir` model, `types`+`layout`, new `abi`, new `naming`) → L0 foundation (`span`, `messages`).
- **Do** (MOD-00 may adjust):
  a. Move ABI data types (`CallingConvention`, `CallableSignature`, `SafetyContext`, `CapabilityPolicy`) from `ffi` to new `abi`, re-exported from `ffi`.
  b. Resolve `types↔layout` (move `EnumLayout` registry ownership, or make `layout` a submodule of `types`).
  c. Move the `LexError`/`ParseError` downcast out of `messages.rs` into `driver`.
  d. Make `span` stop rendering through `messages`; keep frozen `Diagnostic` methods as thin wrappers where needed.
  e. Move `mangle_symbol` and `is_reserved_symbol` from `module_loader` to new `naming`.
- **Accept:** equivalence zero diff; ratchet shows the five two-way edges removed and none added; all frozen paths resolve.
- **Stop if:** a cycle cannot break without changing a frozen signature.

### MOD-05 — Stage contracts, ValidatedHir, single validation (D-MOD-7)

- **Do:**
  1. Add `ValidatedHir` (private constructor) and `semantic_gate::validate(…) -> Result<ValidatedHir, Vec<Diagnostic>>`; add `codegen::compile_validated(ValidatedHir, …)`; make `compile_lowered*` thin wrappers that validate then call it (same behaviour and messages). Frozen `CodegenInput` keeps `hir: &HirModule`; add `ValidatedHir::codegen_input()`.
  2. Route the driver through `validate` → `compile_validated` (separate commit): production validates once.
  3. Move the validating wrappers so codegen proper no longer imports `semantic_gate`; update the ratchet.
  4. One-page boundary note per stage (input, output, errors, owner); record D-MOD-4.
- **Accept:** equivalence zero diff; all tests green without edits; a `compile_fail` doc-test shows `compile_validated` rejects plain HIR; corpus compile-time drop reported.
- **Stop if:** anything outside `semantic_gate` must construct `ValidatedHir`, or a wrapper message would change.

### MOD-06 — Lexer split

`lexer/token.rs`, `lexer/lexicon.rs` (dictionary loading, `default_aliases` with a D-MOD-5 comment), `lexer/scanner.rs`, `lexer/literals.rs`, `lexer/error.rs`, `lexer/tests.rs`. Move-only; equivalence zero diff; NR-3 and V2 identity green.

### MOD-07 — Parser split

`parser/cursor.rs`, `parser/declarations.rs`, `parser/statements.rs`, `parser/expressions.rs` (`primary` unchanged), `parser/type_syntax.rs`; `CompilerPipeline`, `ParseError` re-exported. Move-only; parse-error spans unchanged; `parser_nesting_limit` green.

### MOD-08a — HIR model and symbols

`hir/model.rs` (all HIR data types incl. the 7 frozen `*Ast` types), `hir/symbols.rs`, `hir/builtins.rs`, `hir/context.rs`; `hir.rs` re-exports every test-visible path. Move-only; HIR dumps identical; no new HIR type.

### MOD-08b — HIR lowering and walkers

`hir/lowering/` by concern (module/items, statements, expressions, match, generics, callables), `hir/walk.rs`, `hir/tests.rs`. Move-only; `hir.rs` façade ≤ 300 lines.

### MOD-09 — Semantic gate split

`semantic_gate/` modules: context, types, ownership (affine), control flow, callables and metadata integrity, numerics, text, arrays, generics, I/O gate, FFI, `validated.rs`; coordinator stays in `semantic_gate.rs`; the 1,200 lines of inline tests to `semantic_gate/tests/`. Move-only; all memory and rejection tests unchanged; fitness rule: no module outside `semantic_gate` imports its submodules.

### MOD-10 — Codegen split I

`codegen/context.rs`, `codegen/types.rs`, `codegen/abi.rs`, `codegen/functions.rs`, `codegen/statements.rs`, `codegen/control_flow.rs`. Move-only; normalised IR identical; freestanding `nm -u` unchanged.

### MOD-11 — Codegen split II

`codegen/expressions.rs` (`emit_hir_expr` unchanged), `codegen/calls.rs`, `codegen/numerics.rs`, `codegen/aggregates.rs`, `codegen/text.rs`, `codegen/memory.rs`, `codegen/failure.rs`, `codegen/io.rs`, `codegen/tests/`. As MOD-10; runtime failure-ID tests unchanged; `codegen.rs` façade ≤ 300 lines.

### MOD-12 — Target policy boundary

`codegen/target/{linux_x86_64,freestanding,wasm}.rs` behind one `TargetPolicy` (plain struct or enum match — no trait object): syscall numbers, I/O syscall helpers, failure actions. `os/` syscall table stays the single source; the existing cross-check test stays green. Equivalence zero diff; QEMU freestanding run unchanged; a test shows a dummy target touches only `codegen/target/`.

### MOD-D1 to MOD-D3 — Decompose three functions (D-MOD-6)

One PR each: `parser::primary` (≈368 lines), `hir::lower_expr` (≈432), `codegen::emit_hir_expr` (≈679). Split by expression kind into private helpers in the same submodule; no new types or traits. Equivalence zero diff; no function over 150 lines left in the touched submodule; corpus compile time within 2%. Stop if a split needs shared mutable state the original did not have.

### MOD-13 — Visibility, module map, LMAMS, final fitness rules

Narrow every item that is neither frozen nor test-visible to `pub(crate)` / `pub(super)`; write `docs/architecture/module-map.md`; copy LMAMS (section 9 of the 2026-12-04 document) to `docs/architecture/module-architecture-standard.md`; turn the ratchet into final layer rules; add a non-blocking CI report of file sizes and functions over 150 lines.

### MOD-14 — Qualification and closure

Final equivalence report; performance table vs MOD-01; LMAMS checklist per PR; update the Stage C entry gate in `docs/architecture/master-roadmap.md` (protected change, owner approval in the PR); closure record `docs/governance/stage-bc-modularization-closure.json`. Two independent reviews and owner signature. Stage C feature work starts only after this merge.

---

## 7. Closure targets (reported in MOD-14)

| Measure | Target |
|---|---|
| Equivalence harness | Zero diff (except MOD-LV2 CLI items) |
| Freeze test and test-visible paths | Green |
| Two-way module edges | 0 (from 5) |
| Module graphs compiled per build | 1 (from 2) |
| `main.rs` | ≤ 50 lines (from 1,748) |
| Façades `lexer.rs`, `parser.rs`, `hir.rs`, `semantic_gate.rs`, `codegen.rs` | ≤ 300 lines each |
| Functions over 300 lines in compiled code | 3 (from 6): `emit_hir_stmt` and two legacy `semantic` functions |
| Semantic validation passes per compile | 1 (from 2) |
| Release-tagged names outside the keep-list | 0 (from 93), enforced by the hygiene gate |
| Build time, compile time, binary size | Reported; no regression over 5% without a written reason |

---

## 8. Stop conditions

Stop the PR and write `OWNER-QUESTION:` when:

1. The entry gate (section 1) is not met.
2. The equivalence harness shows a diff not covered by an approved normalisation rule or by MOD-LV2's listed CLI changes.
3. A move needs a behaviour change, a frozen-API change outside section 3, or an HIR shape change.
4. A split needs a second authority, a new crate, a trait object or dynamic dispatch.
5. A commit labelled `move:` fails `verify_move_only.py`.
6. CI on `main` is red before you start a PR.

---

**Approved for execution by the owner:** adyabd79 — ACCEPT — 2026-12-16 (`OD-MOD-BC-A-MOD-1`).
