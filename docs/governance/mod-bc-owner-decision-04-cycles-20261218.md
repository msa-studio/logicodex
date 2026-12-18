# Owner decision — MOD-04: layers and cycle break

**Decision ID:** `OD-MOD-BC-04-CYCLES-01`
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-04 layers and cycle break"
**Base checked:** `origin/main` = `f4bc9dff3e86c790f427543bfcfe74f4bdab9088` (PR #205)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-04-cycles-20261218.md`, in the MOD-04 PR.

---

## 1. What creates each cycle (checked on `f4bc9df`)

| Pair | Edge that must go | Exact references |
|---|---|---|
| `hir ↔ ffi` | `hir → ffi` | `crate::ffi::CallingConvention` (+ variants), `crate::ffi::SafetyContext` |
| `types ↔ ffi` | `types → ffi` | `crate::ffi::CallableSignature`, only in `TypeRegistry::lookup_callable` (a placeholder that returns `None`) |
| `types ↔ layout` | `types → layout` | `crate::layout::EnumLayout` in `TypeRegistry` (`enum_layouts`, `register_enum_layout`, `get_enum_layout`; no caller outside `types.rs`) |
| `messages ↔ lexer` | `messages → lexer` | `cause.is::<crate::lexer::LexError>()` in `messages::is_catalog_failure` |
| `messages ↔ parser` | `messages → parser` | `cause.is::<crate::parser::ParseError>()` in the same function |

The reverse edges (`ffi → hir`, `ffi → types`, `layout → types`, `lexer → messages`, `parser → messages`) are legitimate one-way dependencies and stay.

Simulated on the committed `allowed-edges.json` with exactly the changes in section 2: **0 reciprocal pairs, 0 SCCs**. Card items 4 and 5 are not needed for that result (section 3).

## 2. Answers

### Q1 — `types ↔ layout`: **Q1-B, `layout` becomes a submodule of `types`**

The target architecture (work order Part I.4) already puts "types, layout" in one box, and `layout` depends on `types` internals (`checked_array_size`, `checked_align_to`, `OWNED_TEXT_ALIGN`, `LayoutError`, `TypeRegistry`). Q1-A would change `TypeRegistry`'s public methods; Q1-B is a pure move.

1. `git mv src/layout.rs src/types/layout.rs`; `src/types.rs` gains `pub mod layout;`. The file keeps its `#![allow(dead_code)]` inner attribute unchanged.
2. `src/lib.rs`: replace `pub mod layout;` with `pub use types::layout;`, so every `logicodex::layout::…` path still resolves.
3. Inside the crate, rewrite `crate::layout::` to `crate::types::layout::` (edit commit, paths only), so the ratchet sees no `layout` node. Inside `types/layout.rs`, `crate::types::…` may stay or become `super::…`.

### Q2 — ABI types: **Q2-C, a private `abi` module plus `CallableSignature` in `types`**

`CallableSignature` contains `TypeId`, and `types` uses `CallableSignature`. Putting it in `abi` would only create `abi ↔ types`.

- New `src/abi.rs`, declared `pub(crate) mod abi;` in `lib.rs`, holding exactly `CallingConvention`, `CallableSafety`, `SafetyContext` (moved unchanged; no dependencies).
- `CallableSignature` moves unchanged to new `src/types/callable.rs`, declared `pub(crate) mod callable;` in `types.rs`.
- `src/ffi.rs` keeps public paths with `pub use crate::abi::{CallingConvention, CallableSafety, SafetyContext};` and `pub use crate::types::callable::CallableSignature;`.
- `hir` and `types` import from `crate::abi`; every other module keeps its `crate::ffi::…` paths.
- `CapabilityPolicy` stays in `ffi` (it plays no part in any cycle). No public `logicodex::abi` path is added.

### Q3 — catalog-failure check: **Q3-C, owner-specific**

`messages::is_catalog_failure` is not frozen, but it is test-visible (`tests/nr3_language_catalog.rs` lines 306 and 319, both with `CatalogError` or a plain `anyhow` error, never `LexError`/`ParseError`). Its only production caller is `src/cli/mod.rs` line 166.

- `messages::is_catalog_failure` keeps its name and signature and checks only messages-owned types (`CatalogError`, `RenderedDiagnostics`). Update its doc comment to say so.
- New `driver::is_catalog_failure(error: &anyhow::Error) -> bool` = `messages::is_catalog_failure(error)` **or** any cause is `LexError` or `ParseError`. This is the old behaviour exactly.
- `src/cli/mod.rs` calls `driver::is_catalog_failure`.
- The two tests stay unchanged and still pass. Record the narrowed library meaning of `messages::is_catalog_failure` in `CHANGELOG.md` under an "Internal API" line.
- Accept: every CLI error and exit code byte-identical (`verify` PASS).

### Q4 — `naming`: **not in MOD-04**

`hir → module_loader` is one-way; moving `mangle_symbol` / `is_reserved_symbol` breaks no cycle. Card item 5 moves to MOD-08a, where the HIR model split decides it.

## 3. Card items dropped from MOD-04

- **Item 4 (span stops rendering through messages):** dropped. `span → messages` is one-way, both are layer L0, and once `messages` no longer depends on `lexer`/`parser` the SCC is gone. The frozen `Diagnostic` rendering stays as it is.
- **Item 5 (`naming`):** moved to MOD-08a (Q4).
- **`CapabilityPolicy` move (item 1):** dropped (Q2).

## 4. Ratchet, tests and records

**`research/mod_bc/allowed-edges.json`** — allowed changes only:

- remove `hir → ffi`, `types → ffi`, `types → layout`, `messages → lexer`, `messages → parser`;
- remove node `layout`; edges into it become edges into `types` (all of `codegen_contract`, `driver`, `ffi`, `hir` already reach `types`); its outgoing edges become `types`'s (`types → span` only if not already present);
- add node `abi` with **no** outgoing edges; add only `hir → abi`, `types → abi`, `ffi → abi`;
- add `driver → lexer`/`driver → parser` only if not already present (they are);
- append to `history`: `{"phase": "MOD-04", "reason": "five reciprocal pairs removed; layout merged into types; abi leaf added (OD-MOD-BC-04-CYCLES-01)"}`.
- The MOD-04 change of `baseline_reconciles_with_mod_00_inventory` from "equal" to "subset" (owner response of 2026-12-16, section 7) applies now: its own commit, first.

**Tests — path re-points only** (bounds of `OD-MOD-BC-02B-REPOINTS-01` section 3): `tests/llvm23_target_contract.rs` (`include_str!("../src/layout.rs")`), `tests/nr3_language_catalog.rs` (`PR19_FILES` entry `src/layout.rs`), the comment in `tests/layout_checked_arithmetic_inventory.rs`. No assertion changes.

**Other records:**

- `docs/architecture/code-lifecycle-inventory.md`: row `src/layout.rs: crate-level dead_code` → `src/types/layout.rs: crate-level dead_code`. Counts unchanged.
- `docs/governance/nr2-message-classification.json`: file paths for the `src/layout.rs` sites, under the standing rule of `OD-MOD-BC-CLASSIFICATION-METADATA-01`.
- `.github/CODEOWNERS`: add `/src/types/ @mymsa` and `/src/abi.rs @mymsa` next to `/src/types.rs`.
- Corpus check done: none of these files is in `corpus.json` (the corpus holds only `examples/`, `lib/`, `stdlib/`, `tests/fixtures/…`). `records.jsonl` must stay byte-identical.

## 5. Commits

1. `test(mod-04): ratchet reconciliation is monotone (subset)`.
2. `move(mod-04): layout into types` — `git mv` + module declarations; `verify_move_only.py` PASS.
3. `move(mod-04): abi leaf and callable signature` — moved definitions unchanged; re-exports.
4. `edit(mod-04): import paths and catalog-failure split` — `crate::layout` → `crate::types::layout`, `hir`/`types` → `crate::abi`, `driver::is_catalog_failure`, CLI call.
5. `test(mod-04): re-point layout source paths`.
6. `chore(mod-04): ratchet, classification, lifecycle, CODEOWNERS, CHANGELOG`.
7. This decision file, verbatim.

Acceptance: ratchet shows 0 reciprocal pairs and 0 SCCs; `cpb3_api_freeze` and every test-visible path green; `verify` PASS, `records.jsonl` byte-identical; `make quick`; `make integrity`; fresh external review; push; PR; no merge. `size-exception` under D-MOD-2 if needed.

## 6. Stop if

- Any frozen signature, diagnostic text or exit code changes.
- A new edge is needed beyond section 4.
- `abi` needs a dependency.
- Any cycle remains after commit 4.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
