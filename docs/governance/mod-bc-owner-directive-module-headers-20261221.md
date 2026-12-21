# Owner directive — module header comments for every MOD-BC file

**Decision ID:** `OD-MOD-BC-13-HEADERS-01` (adds a deliverable to MOD-13)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **DIRECTED**
**Addressed to:** implementation agent (Awang)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-directive-module-headers-20261221.md`, first commit of the MOD-13 PR. Do not commit it in MOD-12. It does not change MOD-12, MOD-D1, MOD-D2 or MOD-D3.

---

## 1. Owner intent

> Ensure every existing function is not compromised, and is structured for future optimization and improvement. Every file involved in the modular phase carries a brief header comment, under 30 words, that guides and regulates future agents.

### How this is met

- **"Not compromised"** is proved, not asserted. Every MOD-BC PR must show zero-diff equivalence, identical IR and `nm -u`, the QEMU run, and green integrity. These gates stay mandatory. No MOD-BC PR may change behaviour or performance.
- **"Optimized with future improvement capable"** means the structure makes optimization safe later. Optimization itself is **not** done inside MOD-BC: any optimization changes IR or timing, and that would destroy the zero-diff proof that nothing was compromised. It starts after MOD-14, under its own decisions. The headers below name each file's extension point. The MOD-13 card already adds a CI report of oversized files and of functions over 150 lines, which is the list of optimization candidates.

## 2. Scope: which files get a header

**Every source file created or split by MOD-BC.** On `main` at `b02f55f`, these are:

- **The 60 files added since MOD-00 (`d5e54dd`):**
  - `src/abi.rs`, `src/cli/mod.rs`, `src/driver.rs`, `src/driver/render.rs`, `src/types/callable.rs`, `src/types/layout.rs`;
  - `src/lexer/*`, `src/parser/*`, `src/hir/*`, `src/hir/lowering/*`, `src/semantic_gate/*`, `src/codegen/*`.
- **The coordinators:** `src/lexer.rs`, `src/parser.rs`, `src/hir.rs`, `src/semantic_gate.rs`, `src/codegen.rs`.
- **The MOD-12 files:** `src/codegen/target/{mod,linux_x86_64,freestanding,wasm}.rs`.
- **Any file added by MOD-D1, MOD-D2 or MOD-D3.**

The final list is generated, not typed by hand: start from `git diff --name-status d5e54dd <MOD-13 base> -- src` (added files), add the five coordinators, and publish the list in the packet (§5).

## 3. Header rules

1. **Form.** One to three `//!` inner doc lines. Place them after any existing license `// ====` block and before every `use` or item. In `src/hir.rs`, they sit together with the existing `#![allow(dead_code)]`; both are inner attributes.
2. **Length.** At most **30 words**, counting whitespace-separated words across all `//!` lines and excluding the `//!` markers.
3. **Content, in this order:**
   - **Role:** what the file owns.
   - **Boundary:** what must not go here, or who may use it. For example: sealed child, never imported from outside the parent; `semantic_gate` is the sole Meaning Authority; target specifics only under `codegen/target/`.
   - **Change rule or extension point:** where new work goes.
4. **Language.** English, plain ASCII. No version names (the hygiene gate applies), no Malay user-facing message text, no issue or PR numbers.
5. **Scan safety.** Outside `src/codegen/target/**`, a header must not contain any token of the MOD-12 source-scan test (`LINUX_`, `"syscall"`, register constraints, `"x86_64"`, `sigprocmask`, `exit_group`, `SIGPIPE`, `LinuxX86_64`).
6. **Comment only.** No other line changes in the commit that adds headers. Existing comments and banners stay as they are; MOD-13 cleanup items are handled separately.

## 4. Examples (the tone to follow; word counts in brackets)

| File | Header |
|---|---|
| `src/codegen.rs` | `//! Codegen coordinator: public compile API and re-exports only. Logic lives in child modules; never import children from outside codegen. Changes here need an owner decision.` (25) |
| `src/semantic_gate.rs` | `//! Semantic gate coordinator: the sole Meaning Authority. Validation entry points live here; concern checks live in sealed children. Never duplicate semantic decisions in codegen or HIR.` (26) |
| `src/codegen/target/mod.rs` | `//! TargetPolicy: selects target behaviour by enum match, no trait objects. Add a new target as a variant plus one file here; nothing outside target/ changes.` (25) |
| `src/codegen/target/linux_x86_64.rs` | `//! Linux x86-64 target policy: syscall numbers and inline-asm emitters. Only codegen file holding these specifics; numbers stay pinned to os::syscall by the cross-check test.` (24) |
| `src/hir/walk.rs` | `//! Monomorphization walk: monomorphize() entry and Monomorphizer traversal. Instantiation rules live in lowering/generics.rs; keep this traversal free of type decisions.` (19) |
| `src/codegen/tests.rs` | `//! Codegen unit tests, compiled under cfg(test) only. Reach internals through use super::*; add new cases instead of rewriting existing assertions.` (20) |

## 5. Process in MOD-13

1. **Header packet first.** Before editing, send `MOD-13-HEADERS.md` as an OWNER-QUESTION: a table of every file (§2) with the proposed header and its word count. The owner approves the text. Write each header from the file's actual contents and its MOD-BC decision, not from its name.
2. **`docs(mod-13): add module header comments`** — one commit, comment lines only.

   Gate:
   - `git diff --numstat` shows only additions;
   - every added line starts with `//!`;
   - equivalence `verify` passes with records unchanged;
   - `cargo test --doc` passes, because `//!` lines are doc text;
   - the MOD-12 source-scan test passes.
3. **`tool(mod-13): enforce module headers`**, in `tests/architecture_fitness.rs`. Every file in the generated list (§2) must start, after the license block and blank lines, with one to three `//!` lines totalling at most 30 words. A new `.rs` file under `src/{lexer,parser,hir,semantic_gate,codegen,driver,cli}/` fails the test until it has a header. This is what regulates future agents.

   Self-tests:

   | Case | Expected |
   |---|---|
   | missing header | FAIL |
   | 31 words | FAIL |
   | header placed after `use` | FAIL |
   | valid header | PASS |

   This commit is a `tool:` change in a PR with no `move:`, `wire:` or `facade:` commits, so it is allowed.
4. **Classification metadata.** Header lines shift line numbers. Repin under the standing rule (`line` only).

**Stop if:**

- a header cannot state the file's role in 30 words, which means the file mixes concerns; report it as a finding;
- any non-comment line would change.

**Owner:** msa-studio — DIRECTED — 2026-12-21.
