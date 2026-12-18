# Logicodex — Stage B → C Modularization Gate (MOD-BC) and Modular Architecture Standard (LMAMS)

**Date:** 2026-12-04
**Repository:** `msa-studio/logicodex`
**Baseline observed:** `origin/main` `670983d` (#169) — Stage B in progress (PR-20 next)
**Commit as:** `docs/governance/stage-bc-modularization-gate-and-lmams.md` in one **docs-only** PR. That PR changes no code, no tests and no Stage B card.
**Status:** OWNER DIRECTION — **DEFERRED_UNTIL_STAGE_B_CLOSED.** Recorded now; **no agent may start any MOD work until the entry gate in section 2 is met.**
**Supersedes:** FUT-33 (AUD-1), which covered only `semantic_gate.rs` and `codegen.rs`.

---

## 1. Direction (owner)

After Stage B is closed and **before any Stage C feature work**, the compiler is restructured into a **cohesion-based hierarchical modular architecture with thin façades**, governed by the Logicodex Modular Architecture and Maintainability Standard (**LMAMS**, section 9 of this document).

Goals, in the owner's terms: easy to **maintain**, easy to **upgrade**, easy to **manage**, able to **switch** implementations behind stable boundaries, and **stable** (no behaviour change).

Principle: *Thin entry points. Stable interfaces. Cohesive implementation. Explicit dependencies. Single semantic authority.* One authority does not mean one file; one compiler does not mean one monolith.

---

## 2. Isolation from Stage B (hard rules)

1. **No MOD work during Stage B.** No MOD branch, PR, refactor commit or file move until the entry gate holds. Stage B PR cards, order and closure predicates are unchanged by this document.
2. **Entry gate (all required):**
   - Stage B closure record `docs/governance/stage-b-closure.json` committed and **owner-signed** (PR-30 merged);
   - CPB-3 API freeze document and freeze test merged (PR-30);
   - `stage-b-known-lowering-gaps.json` empty; NR-3 enforcement green; `ms.review.json` `REVIEWED` and empty.
3. **Exit gate:** MOD-13 closure record owner-signed. **Stage C feature PRs may start only after it.**
4. During Stage B, maintainability problems agents notice are written only in their PR bodies under `MOD-NOTE:`. MOD-00 collects them. No repository file is created for them during Stage B.
5. The master-roadmap change (adding the MOD-BC gate to the Stage C entry) is made **in MOD-13**, as an owner-approved protected change, not now.

---

## 3. Facts that shape the plan (observed at `670983d`)

| Fact | Evidence | Consequence |
|---|---|---|
| Largest files: `codegen.rs` 6,129; `hir.rs` 4,820; `semantic_gate.rs` 3,967; `parser.rs` 1,978; `main.rs` 1,615; `semantic.rs` 1,337; `lexer.rs` 1,162 lines | `wc -l src/*.rs` | Priority order for splitting |
| Function counts: `codegen.rs` 171, `semantic_gate.rs` 145, `hir.rs` 122 | grep of `fn` items | Enough mass for 6–10 cohesive submodules each |
| **`main.rs` re-declares every module** (`mod ast; mod codegen; … mod types;`, `src/main.rs:8-25`) while `lib.rs` also declares them as `pub mod` | `src/main.rs`, `src/lib.rs:36-59` | The binary compiles a **second copy** of the compiler instead of using the library crate. Fix first (MOD-02): one module graph |
| `semantic.rs` is `LegacyReferenceOnly`; `tier2/*`, `net/*` reachability under review in PR-20 | A20-1.3 | Quarantine decision (MOD-11) |
| CPB-3 will freeze the public Rust API | Master plan PR-30 | Every move must keep frozen paths working (re-exports) |

All numbers must be re-measured in MOD-00 on the post-Stage-B commit.

---

## 4. Target structure (indicative; MOD-00 confirms)

```
src/
  main.rs                 thin entry: calls cli::run()
  lib.rs                  library root; the only module graph
  cli.rs   cli/           args, dispatch, check, compile, inspect, reporting
  lexer.rs lexer/         token, lexicon (dictionary/aliases), scanner, literals, error
  parser.rs parser/       cursor, declarations, statements, expressions, type_syntax
  hir.rs   hir/           model, context, lowering, symbols, callables, generics, builtins
  semantic_gate.rs semantic_gate/
                          context, types, ownership (affine), control_flow, callables,
                          numerics, text, arrays, generics_instances, capabilities (io_gate), ffi,
                          validated (ValidatedHir)
  codegen.rs codegen/     context, types, abi, functions, control_flow, expressions,
                          numerics, aggregates, text, memory, failure, io
  codegen/target/         linux_x86_64 (syscalls, failure action), freestanding, wasm
  layout.rs layout/       target, aggregates, alignment
  legacy/                 quarantined legacy modules (MOD-11), if retained
```

A module that is already cohesive is not split. One-function-per-file is not allowed.

---

## 5. Stability and switchability mechanisms

| Mechanism | What it gives | Introduced in |
|---|---|---|
| **Equivalence harness** | Proves every MOD PR changes no behaviour: tokens, AST dump, HIR dump, diagnostics (both languages), normalized LLVM IR, exit codes and stdout for a fixed corpus are byte-identical to the MOD-00 baseline | MOD-01 |
| **Single module graph** | Binary uses the library; no duplicate compilation; one place per type | MOD-02 |
| **Stage boundary contracts** | Each pipeline stage has one entry function and one output type: `lex → Tokens`, `parse → Ast`, `lower → Hir`, `semantic_gate::validate(Hir) → ValidatedHir`, `codegen::emit(ValidatedHir, TargetSpec) → Artifact` | MOD-03 |
| **`ValidatedHir` newtype** | Only `semantic_gate` can construct it; codegen accepts only it. Makes "single meaning authority" and B-Q1 a type-level guarantee | MOD-03 |
| **Target policy boundary** | Syscalls and failure actions live per target under `codegen/target/`; adding a hosted target later (FUT-13) means adding one module, not editing lowering everywhere | MOD-10 |
| **Data-driven language layer** | Already in place (NR-3): dictionary and language templates; lexicon isolated in `lexer/lexicon.rs` | MOD-04 |
| **Architecture fitness tests** | Dependency-direction rules checked by a test (e.g. `lexer` must not import `parser`; `codegen` must not import `semantic_gate` internals; only `semantic_gate` constructs `ValidatedHir`) | MOD-12 |
| **Façade re-exports** | Frozen CPB-3 paths keep working after files move | Every MOD PR |

"Switch" here means **replaceable implementations behind stable boundaries**. It does **not** add a second backend, an alternate HIR, plugins or dynamic dispatch. LLVM stays the only production backend (multi-backend remains a later roadmap layer).

---

## 6. Candidate PRs (MOD-00 … MOD-13)

**Superseded (2026-12-18, `OD-MOD-BC-NEXT-01D-01`):** this candidate list is historical. The authoritative cards and numbering are in `docs/governance/mod-bc-work-order-a-mod-1.md` §4.

Each PR touches **one subsystem**. Move-only commits are separate from edit commits. Every PR runs the equivalence harness (from MOD-01 on) with **zero diff**.

| PR | Title | Scope | Key acceptance evidence | Depends on |
|---|---|---|---|---|
| **MOD-00** | Modularization readiness audit (docs/data) | Re-measure sizes, functions per file, longest functions, `use crate::` dependency graph, public API vs CPB-3 freeze list, test inventory, collected `MOD-NOTE:` items; confirm or adjust section 4 per subsystem | `docs/architecture/modularization-audit.md` + `module-inventory.json`; owner approves the per-subsystem target map | Entry gate (section 2) |
| **MOD-01** | Equivalence harness and baseline | Script + test that records and compares tokens, AST, HIR, diagnostics (ms+en), normalized IR, run results over a frozen corpus (examples, C0, V2, integration suite, exit proof); compile-time and binary-size baseline | Baseline committed; harness passes on unchanged code; documented normalization rules | MOD-00 |
| **MOD-02** | Single module graph + thin `main` + `cli/` | `main.rs` uses `logicodex::…`; remove duplicate `mod` declarations; move CLI args/dispatch/commands/reporting into `cli/` | `main.rs` ≈ entry only; equivalence zero diff; CLI help/output byte-identical; binary size and build time recorded | MOD-01 |
| **MOD-03** | Stage boundary contracts + `ValidatedHir` | Introduce stage entry functions and `ValidatedHir`; codegen signature takes `ValidatedHir`; docs of each boundary | Compile-fail test: codegen cannot be called with plain HIR; equivalence zero diff | MOD-02 |
| **MOD-04** | Lexer split | `lexer/`: token, lexicon, scanner, literals, error | Equivalence zero diff; V2 identity tests unchanged; lexicon tests run in isolation | MOD-03 |
| **MOD-05** | Parser split | `parser/`: cursor, declarations, statements, expressions, type_syntax | Equivalence zero diff; parser error spans unchanged | MOD-04 |
| **MOD-06** | HIR split | `hir/`: model, context, lowering, symbols, callables, generics, builtins (Option/Result/IoError) | Equivalence zero diff; one canonical HIR (no new model types) | MOD-05 |
| **MOD-07** | Semantic gate split | `semantic_gate/` internal modules (section 4); one coordinator decides acceptance | Equivalence zero diff; all memory/rejection tests unchanged; fitness rule: submodules not callable from outside `semantic_gate` | MOD-06 |
| **MOD-08** | Codegen split I | `codegen/`: context, types, abi, functions, control_flow | Equivalence zero diff (IR byte-identical after normalization); freestanding `nm -u` unchanged | MOD-07 |
| **MOD-09** | Codegen split II | `codegen/`: expressions, numerics, aggregates, text, memory, failure, io | Same as MOD-08; runtime ID tests unchanged | MOD-08 |
| **MOD-10** | Target policy boundary | `codegen/target/{linux_x86_64,freestanding,wasm}`; syscall table and failure actions behind one `TargetPolicy` façade | Equivalence zero diff; QEMU freestanding run unchanged; adding a dummy target in a test needs one module only | MOD-09 |
| **MOD-11** | Legacy quarantine | Decide per module (`semantic.rs`, `tier2/*`, `net/*`, others found in MOD-00): keep in place, move to `src/legacy/` with re-exports, or propose removal (removal needs a separate owner decision and CPB-3 impact note) | Reachability evidence; equivalence zero diff | MOD-02 (can run after MOD-03 in parallel with MOD-04..MOD-10 if files do not overlap) |
| **MOD-12** | Module map + architecture fitness tests | `docs/architecture/module-map.md` (navigation, not authority): each module's responsibility, allowed dependencies, public interface, tests. Copy section 9 (LMAMS) verbatim to `docs/architecture/module-architecture-standard.md`. Fitness test enforcing dependency rules and `ValidatedHir` construction; advisory file-size report in CI (non-blocking) | Fitness test green; report generated | MOD-10, MOD-11 |
| **MOD-13** | Modularization qualification and closure | Final equivalence report; performance comparison (build time, binary size, compile time on corpus) with justification of any material change; CPB-3 freeze test green; LMAMS checklist per PR; master-roadmap Stage C entry gate updated (protected change); closure record `docs/governance/stage-bc-modularization-closure.json` | Two independent reviews + owner signature | MOD-12 |

Expected size: large line counts from moves. These PRs use a **move-only size class**: lines in move-only commits are reported separately and do not need a size exception; edit commits follow normal rules (two reviews above 1,000 edited lines).

---

## 7. Mandatory acceptance checklist (every MOD PR)

- [ ] No language semantics change (equivalence harness zero diff).
- [ ] No break of CPB-3 frozen public API (freeze test green; re-exports in place).
- [ ] No alternate AST/HIR/execution path.
- [ ] `semantic_gate` remains the sole meaning authority; only it constructs `ValidatedHir` (from MOD-03).
- [ ] LLVM remains the only production backend.
- [ ] No new mandatory runtime, allocator, crate dependency or workspace crate.
- [ ] No duplicate implementation and no temporary stubs or shims left behind.
- [ ] Bilingual diagnostics and V2 identity unchanged (NR-3 enforcement green).
- [ ] Native execution, ABI, layout and freestanding `nm -u` unchanged.
- [ ] No material performance regression without written justification.
- [ ] Full suite, `make quick`, `make integrity` PASS.
- [ ] Visibility private by default (`pub(super)` / `pub(crate)`); nothing made `pub` just to ease a move.
- [ ] Move-only commits contain no logic edits (reviewer checks with `git diff --color-moved=dimmed-zebra` / `git log --follow`).
- [ ] No feature work mixed in.

---

## 8. Stop conditions

1. Entry gate not met.
2. Equivalence harness shows any diff that is not explained by an approved normalization rule.
3. A move requires changing behaviour, a frozen API, or HIR shape.
4. A split would need a second authority, a new crate, or dynamic dispatch.
5. A reviewer cannot verify a commit as move-only.

---


---

## 9. Logicodex Modular Architecture and Maintainability Standard (LMAMS)

This section is the standard itself. It applies to code written after Stage B closure, starting with the MOD-BC track, and is not applied retroactively to Stage B PRs. MOD-12 copies it to `docs/architecture/module-architecture-standard.md` so agents can find it next to the module map.

### 9.1 File roles

| Role | Responsibility | Typical size (advisory) |
|---|---|---|
| **Entry point** (`main.rs`) | Start the program, call the CLI, return the exit status | 10–50 lines |
| **Façade / coordinator** (`lexer.rs`, `parser.rs`, `hir.rs`, `semantic_gate.rs`, `codegen.rs`, `layout.rs`, `cli.rs`) | Public interface of a subsystem, orchestration, re-exports; no bulk logic | 50–300 lines |
| **Implementation module** (`semantic_gate/ownership.rs`, `codegen/numerics.rs`, …) | One cohesive responsibility | 100–600 lines usual |

Rust layout: keep `src/<name>.rs` as the façade and place submodules in `src/<name>/`.

### 9.2 Size signals (advisory, never automatic blockers)

| Lines | Signal |
|---|---|
| 600–1,000 | Review cohesion and complexity |
| 1,000–2,000 | Justify in the PR why it stays one module |
| > 2,000 | Architecture review: look for mixed responsibilities and coupling |

Also measured: function length and branching, coupling (number of modules imported), duplicated logic, shared mutable state, dependency direction, ease of focused testing. A cohesive 1,500-line module is better than fifteen tightly coupled 100-line files.

### 9.3 Rules

1. **Cohesion, not fragmentation.** Group by responsibility (grammar area, semantic concern, lowering concern, target). One function per file is not allowed.
2. **Single semantic authority.** Meaning is decided only by `semantic_gate` (one coordinator). Internal semantic modules report to it; they are not callable from outside it. Only `semantic_gate` constructs `ValidatedHir`.
3. **One canonical HIR.** No HIR versions, alternate models or parallel execution paths.
4. **Codegen has no semantic policy.** It lowers a `ValidatedHir`; any rejection it performs is either a defensive internal error or a tracked gap.
5. **Explicit dependency direction.** `cli → (lexer, parser, hir, semantic_gate, codegen)`; `parser → lexer`; `hir → ast`; `semantic_gate → hir`; `codegen → (hir via ValidatedHir, layout)`; no reverse edges. Enforced by fitness tests.
6. **Private by default.** Use `pub(super)` / `pub(crate)`; `pub` only for the frozen public API or a documented boundary.
7. **Stable public interface.** CPB-3 frozen paths are kept through façade re-exports.
8. **Target code at the edge.** OS syscalls and failure actions live under `codegen/target/<target>`; generic lowering never contains target-specific numbers.
9. **Language data stays data.** Malay and other languages live in `dict/` (NR-3); `lexer/lexicon.rs` reads them; no other module knows a non-English spelling.
10. **No new crates, plugins, dependency-injection frameworks or dynamic dispatch** for modularity's sake. Workspace crates are a later decision (FUT-39).
11. **Refactoring discipline.** One subsystem per PR; move-only commits separate from edits; no feature work mixed in; equivalence harness zero diff.
12. **Navigation map, not authority.** `docs/architecture/module-map.md` describes modules, responsibilities, allowed dependencies, interfaces and tests. It never overrides RFCs or governance.

### 9.4 Change-placement guide (example: adding `F16` later)

| Stage | Module that owns the change |
|---|---|
| Lexer | `lexer/literals.rs` (literal), `dict/` (aliases if any) |
| Parser | `parser/type_syntax.rs` |
| HIR | `hir/model.rs`, `hir/lowering.rs` |
| Semantic gate | `semantic_gate/numerics.rs` |
| Codegen | `codegen/types.rs`, `codegen/numerics.rs` |
| Layout | `layout/target.rs` |

A cross-pipeline feature still touches several stages; LMAMS makes each touch land in the module that owns that responsibility.

### 9.5 Agent working rules under LMAMS

- Read `module-map.md` first; open only the modules that own the change.
- State in the PR body which modules were changed and why each owns the change.
- If a change does not fit any module's responsibility, stop and propose a module-map update instead of placing code where it is convenient.
- Parallel agents are assigned disjoint modules where possible.

---

## 10. Future register

| ID | Item | Trigger | Target |
|---|---|---|---|
| FUT-33 | **Superseded** by MOD-BC (this document) | — | — |
| FUT-39 | Split into multiple workspace crates (e.g. `ldx-syntax`, `ldx-hir`, `ldx-sema`, `ldx-llvm`) | Boundaries stable through Stage C; build-time evidence | D or later |
| FUT-40 | Second backend behind the `codegen` boundary (roadmap multi-backend layer) | Roadmap L4 | Later stages |
