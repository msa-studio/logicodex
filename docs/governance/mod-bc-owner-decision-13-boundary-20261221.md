# Owner decision — MOD-13 visibility, layers, size report, and sequence

**Decision ID:** `OD-MOD-BC-13-BOUNDARY-01`
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** `OWNER-QUESTION-MOD-13-BOUNDARY-20261221`
**Base checked:** `origin/main` = `fe9907c` (PR #226, on top of MOD-D3 `aeb3e09`)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-13-boundary-20261221.md`, first commit of the MOD-13 PR, together with `OD-MOD-BC-13-HEADERS-01` (§5).

---

## 1. Findings (owner side, on `fe9907c`)

1. **There are more consumers of the library than your Option A lists:**
   - the **binary crate**: `src/main.rs` and `src/cli/**` use `logicodex::driver`, `logicodex::messages` and `logicodex::os::target`;
   - the **`fuzz/` crate**, a path dependency, which uses `logicodex::{ast, ffi, hir, lexer, module_loader, parser, semantic_gate, types}`;
   - `build.rs`;
   - **doctests**.

   `examples/` holds `.ldx` sources, not Rust. `freestanding/` and `logicodex-os/` do not depend on the library.

2. **The header directive is not yet on `main`.** PR #226 committed only `OD-MOD-BC-PERF-PRACTICAL-01`. `OD-MOD-BC-13-HEADERS-01` (Part B of the combined owner records dated 2026-12-21) is part of MOD-13, and your plan omits it.

3. **LMAMS §9 references paths that no longer match the tree.** It says "MOD-12 copies it", and mentions `hir/lowering.rs` and `layout/target.rs`; the actual tree has `hir/lowering/` and `types/layout.rs`.

## 2. Answers

### Q1 — what stays public: Option A, extended, decided by the compiler

**The public set** is:

- the CPB-3 frozen surface;
- every path used by the in-repo consumers: `tests/`, `benches/`, `src/main.rs` and `src/cli/**`, the `fuzz/` crate, `build.rs`, and doctests.

**Narrowing is decided by compiling, not by grep.** A narrowing is kept only if all of these still pass:

- `cargo build --all-targets`;
- `cargo test --no-run --all-targets`;
- `cargo test --doc`;
- `cargo bench --no-run`;
- `cargo check --manifest-path fuzz/Cargo.toml`, with the toolchain from `fuzz/rust-toolchain.toml`;
- `cpb3_api_freeze`.

**Scope of narrowing:** only the subsystems MOD-BC restructured:

- `lexer`, `parser`, `hir`, `semantic_gate` and `codegen` (including `target/`), with all their children;
- `driver`;
- `types::layout` and `types::callable`;
- `abi`.

Do not change any `pub mod` line in `src/lib.rs`. All other modules are out of scope (§2 Q2).

**Narrowest that compiles.** Choose, in order:

1. private;
2. `pub(super)`;
3. `pub(in crate::X)`;
4. `pub(crate)`.

Keep `pub` only when a consumer needs it.

**No new warnings.** If narrowing an item would create a new compiler warning (for example `dead_code`), leave it `pub` and list it in the size report's "unused candidates" section for review after MOD-BC. Never add `#[allow]`.

### Q2 — dormant and special modules: Option A

These are explicit, documented exceptions, unchanged in MOD-13:

- `tier2`, `semantic` (LegacyReferenceOnly), `ffi` (including `raylib_sys.rs`, 164 FFI declarations);
- `lod`, `package`, `os`, `module_loader`, `messages`, `ast`, `span`, `types` (except `layout`/`callable`), `contract_metadata`, `codegen_contract`.

The module map lists each one with the reason: frozen, quarantine or lifecycle status, external FFI contract, or not restructured by MOD-BC.

### Q3 — layer rules: Option A, supplement

Keep the edge ratchet unchanged, and add a layer test in `tests/architecture_fitness.rs`.

- **Layers:** the L0–L4 table of the work order (MOD-04), as amended by later decisions:

  | Layer | Modules |
  |---|---|
  | L4 | `main.rs`, `cli/` |
  | L3 | `driver` |
  | L2 | `lexer`, `parser`, `hir` lowering, `semantic_gate`, `codegen` (with `codegen/target/`), `module_loader`, `ffi` bindings, `lod`, `package` |
  | L1 | `ast`, `hir` model, `types`/`layout`, `abi` |
  | L0 | `span`, `messages` |

- **Rule:** every production edge must point to the same or a lower layer.
- **Modules absent from the work-order diagram** (`os`, `tier2`, `semantic`, `contract_metadata`, `codegen_contract`) are not assigned a layer in MOD-13. The test lists them as **unlayered exceptions** and applies only the edge ratchet to them. The module map records each one. Assigning them is post-MOD-BC work.
- **The assignment table lives in the test.** `module-map.md` reproduces it and names the test as the source.

**Stop if** any current production edge violates the layers. Send an OWNER-QUESTION listing the edges. Do not remove or reroute edges in MOD-13.

### Q4 — size report: Option A

Add a dedicated `size-report` job in `.github/workflows/ci.yml`:

- `continue-on-error: true`;
- no secrets;
- not added to any required check in `gatekeeper.yml`;
- runs `scripts/dev/size_report.py`, standard library only.

**Reuse the tokenizer.** The script reuses the item and brace tokenizer from `scripts/dev/verify_move_only.py` (import it; do not write a second parser).

**What it reports**, following LMAMS §9.1 and §9.2:

- file sizes in the bands 600–1,000, 1,000–2,000 and over 2,000;
- coordinators over 300 lines;
- every function over 150 lines, including pre-existing ones such as `lower_expr_ast` (159);
- the "unused candidates" from Q1.

**Output:** Markdown to `$GITHUB_STEP_SUMMARY`. Exit code 0 on findings, non-zero only on a script error. Not part of `make integrity` (Option C rejected).

## 3. LMAMS copy

Create `docs/architecture/module-architecture-standard.md` containing:

1. a short note at the top: "Verbatim copy of §9 of `docs/governance/stage-bc-modularization-gate-and-lmams.md`. Where paths in this text differ from the tree, `module-map.md` is authoritative for locations."
2. §9 copied **verbatim**, with no edits to the copied text.

## 4. Module map

Create `docs/architecture/module-map.md`. It is a navigation document only (LMAMS 9.3 rule 12). For each MOD-BC subsystem and child it gives:

- the responsibility;
- the allowed dependencies;
- the interfaces (`pub` items kept, with the reason);
- the tests;
- the extension point.

It also contains:

- the layer table, naming its source test;
- the Q2 exception list;
- LMAMS §9.4's change-placement example mapped to the real paths.

Every module header (§5) must agree with its map entry.

## 5. Sequence (MOD-13 PR)

1. `docs:` — this decision, plus `OD-MOD-BC-13-HEADERS-01` verbatim (Part B of the combined records).
2. `docs:` — LMAMS copy (§3).
3. `edit:` — visibility narrowing, **one commit per subsystem**: `lexer`, `parser`, `hir`, `semantic_gate`, `codegen`, then `driver`, `types`/`layout`/`callable` and `abi`. Gate for each:
   - every changed line differs from its old line only in the visibility token (show the checking script's output);
   - the Q1 compile set;
   - equivalence `verify`;
   - `cpb3_api_freeze`.
4. **Header packet.** Send `MOD-13-HEADERS.md` as an OWNER-QUESTION, per `OD-MOD-BC-13-HEADERS-01` §5. Write the headers only after approval, as `docs(mod-13): add module header comments`.
5. `tool:` — `architecture_fitness`: layer rule (Q3) and header rule (`OD-MOD-BC-13-HEADERS-01` §5.3), with self-tests. This is allowed: the PR has no move, wire or facade commits.
6. `ci:` — `scripts/dev/size_report.py` and the `size-report` job (Q4). Show one PR run where the job ran and was non-blocking.
7. `docs:` — `module-map.md` (§4).
8. `docs:` — classification repin for the line shifts (standing rule, `line` only).

**Acceptance:**

- equivalence `verify` twice with zero diff;
- the Q1 compile set;
- `cpb3_api_freeze` and `architecture_fitness`;
- NR-3 suites;
- the MOD-12 source scan;
- `make quick` and `make integrity`.

**Reviews:** above 1,000 edited lines, two reviews (LMAMS / work-order rule). Then push and update the MOD-13 PR. No merge.

**Stop if:**

- a frozen or consumer-used path would lose visibility;
- a narrowing needs `#[allow]`;
- a layer violation exists today;
- a header cannot fit 30 words.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
