# Owner approval — MOD-13 module header packet

**Decision ID:** `OD-MOD-BC-13-HEADERS-APPROVAL-01` (approves `MOD-13-HEADERS.md`, candidate HEAD `e186e84`, under `OD-MOD-BC-13-HEADERS-01` §5)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **APPROVED WITH 4 CORRECTIONS**
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `fe9907c`

**Commit as:**

- this file → `docs/governance/mod-bc-owner-approval-13-headers-20261221.md`;
- the packet verbatim → `docs/governance/mod-bc-13-headers-packet-20261221.md`.

Both go in one `docs:` commit, immediately before `docs(mod-13): add module header comments`.

---

## 1. Owner-side verification of the packet

**Mechanical checks, all 68 rows:**

- the word counts match the stated numbers, and every header is at most 30 words;
- no MOD-12 scan token appears in a header outside `src/codegen/target/**`;
- the version-reference hygiene gate flags nothing.

**Facts checked against `fe9907c`:**

- `src/lexer.rs` re-exports exactly `LexError`, `Lexicon`, `Lexer`, `Token` and `TokenKind`;
- `enum Commands` exists in `src/cli/mod.rs`;
- `ffi` re-exports `types::callable::CallableSignature`;
- the `LexError` messages all go through `messages::render_pair`.

**Four headers are inaccurate or incomplete.** They are corrected in §2.

## 2. Corrections (use this text exactly)

| Path | Problem | Approved header | Words |
|---|---|---|---|
| `src/semantic_gate/context.rs` | "Only gate coordinator code may rely on it" is false. `SemanticContext` is a public re-export, used by `src/driver.rs` and six integration tests. | `//! SemanticContext: gate state and module check entry points dispatching to concern children. Public only through the coordinator re-export; add new checks by wiring a child here.` | 26 |
| `src/codegen/target/linux_x86_64.rs` | Lists only "failure body emission". The file also holds `emit_syscall_helper_body` and `emit_print_write`. | `//! Linux x86_64 hosted policy: syscall numbers and inline-asm emitters for I/O syscalls, print write, failure body and SIGPIPE blocking. Sole home for these platform specifics.` | 25 |
| `src/codegen.rs` | No boundary statement (directive §3 rule 3). It should carry LMAMS rule 4 and the sealed-children rule. | `//! Codegen coordinator: lowers ValidatedHir to LLVM IR and objects via the public compile entry points. No semantic policy; sealed children extend LlvmCompiler by concern.` | 24 |
| `src/codegen/target/mod.rs` | "add new targets as submodules" omits the enum variant. A new target needs a `TargetPolicy` variant **and** a file. | `//! Target policy dispatch: selects behaviour per compilation target by enum match. All platform specifics live under target/; add a new target as a variant plus one file.` | 27 |

**The other 64 rows are approved as proposed,** including the two that keep an existing `//!` line and add one (`src/abi.rs`, `src/types/callable.rs`), and the one that keeps its existing header unchanged (`src/codegen/target/wasm.rs`).

## 3. Answer: `src/types/layout.rs` is included

It appears in `d5e54dd..fe9907c` as `R100 src/layout.rs → src/types/layout.rs` (the MOD-04 move), not as `A`. Directive §2 names it, so it is in scope.

From now on, generate the list from both `A` **and** `R` entries in `git diff --name-status -M`. On this range, `R` adds no other file.

Placement: after `#![allow(dead_code)]` and before the banner, as you proposed.

## 4. Commit gate (unchanged from the directive)

`docs(mod-13): add module header comments`:

- additions only, and every added line starts with `//!`;
- `cargo test --doc` passes;
- the MOD-12 source scan passes;
- equivalence `verify` passes with records unchanged;
- the classification repin covers the line shifts (standing rule, `line` only).

The header fitness test (`OD-MOD-BC-13-BOUNDARY-01` §5 step 5) must then pass against all 68 files.

**Owner:** msa-studio — APPROVED WITH 4 CORRECTIONS — 2026-12-21.
