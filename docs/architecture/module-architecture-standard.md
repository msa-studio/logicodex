Verbatim copy of §9 of `docs/governance/stage-bc-modularization-gate-and-lmams.md`. Where paths in this text differ from the tree, `module-map.md` is authoritative for locations.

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
