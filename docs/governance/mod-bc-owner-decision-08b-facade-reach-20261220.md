# Owner decision — MOD-08b: façade reach for `monomorphize` and `lower_expr_ast` (MOD-01g first)

**Decision ID:** `OD-MOD-BC-08B-FACADE-REACH-01`
**Date:** 2026-12-20
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-08b Owner Question — Facade Re-export Reachability"
**Base checked:** `origin/main` = `f6d01e9502596ea602522fe45e5cb21972759701` (the MOD-08b PR base)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-08b-facade-reach-20261220.md`, first commit of the MOD-01g PR. The MOD-08b PR body cites it.

---

## 1. Findings (owner side, on `f6d01e9`)

**The two names have different base visibility, so they need different treatment.**

- **`monomorphize`** (`src/hir.rs:2588`) is `pub`, and `hir` is `pub mod hir` in `lib.rs`. So `logicodex::hir::monomorphize` is public API and must remain reachable `pub` at that path, per §2.1 of `OD-MOD-BC-08A-BOUNDARIES-01`. It is the only top-level `pub` item of `src/hir.rs` at base apart from the existing re-exports. Its only internal caller is `hir.rs:227`.
- **`lower_expr_ast`** (`src/hir.rs:2335`) is private. A façade re-export of it is not allowed at any visibility, so Option B and the façade half of Option A are rejected for it. Its base reach is `crate::hir`, and the tests reach it through `use super::*;`.

**Option A as written does not work.** Even with `pub(super) use … ;` lines in `lowering/mod.rs`, the façade check requires each re-exported name to be an item of the direct child at head. A `use` line in `lowering/mod.rs` is not an item, so the façade commit would still fail. Option A would need two tool changes, not one.

**A remaining gap:** `lower_expr_ast` can be brought into `hir`'s scope by a private `use` in `src/hir.rs`. The extracted tests then find it unchanged through `use super::*;`. However:

- outside test builds that import is unused, which would add a new compiler warning;
- the correct form, `#[cfg(test)] use …;`, is not accepted by `--wiring` today. `wiring_line_ok` accepts `#[cfg(test)]` only before `mod`.

## 2. Decision

### 2.1 `monomorphize` → `src/hir/walk.rs`, with no tool change (Option C in a minimal form)

Move the free function `monomorphize` from `src/hir/lowering/generics.rs` to `src/hir/walk.rs` in one `move:` commit:

- default mode, zero mismatches;
- this may start a non-compiling run under `OD-MOD-BC-08B-DIVIDERS-02` §3.

`walk.rs` is a direct child of `hir` and holds the monomorphization walk that `monomorphize` drives, so the placement is cohesive.

Then the façade commit adds `pub use walk::monomorphize;`. This passes the existing M4 rules under `--facade --surface-base PR_BASE`:

- the name was `pub` in the façade at the surface base;
- it is a `pub` item of `walk` at head;
- it was not in `walk` at the surface base.

The caller in `lowering` reaches it through a non-`pub` `use` of `crate::hir::walk::monomorphize`. `walk` is visible to every descendant of `hir`.

### 2.2 `lower_expr_ast` stays in `lowering/expressions.rs`, reached privately

| Change | File | Rule used |
|---|---|---|
| `pub(in crate::hir) fn lower_expr_ast` | `src/hir/lowering/expressions.rs` | R1 |
| `pub(super) mod expressions;` | `src/hir/lowering/mod.rs` | R2 |
| `#[cfg(test)] use lowering::expressions::lower_expr_ast;` | `src/hir.rs` | W1 (§3), after MOD-01g |

The extracted tests stay byte-identical. No re-export, and no new warning.

### 2.3 Rejected options

- **Option A:** two tool changes, and it adds re-export chains that are not needed.
- **Option B:** it would re-export a private item.
- **Option C as written:** it is a full layout change.

### 2.4 The failed commit `9eab8ea`

Drop it. Reset the branch to `e6f8c04`; the branch is local and unpushed. Neither `pub(super) use` line in `lowering/mod.rs` is used.

## 3. MOD-01g — W1 only (`tool:` PR, before MOD-08b continues)

**File:** `scripts/dev/verify_move_only.py` only, plus this decision file. Gate per `OD-MOD-BC-01E-TOOL-CLASS-01` §2.

**W1.** Two changes, nothing else:

1. `logical_lines` joins a stand-alone `#[cfg(test)]` line with the `use` logical line that follows it, whether that `use` is single-line or multi-line, in the same way it already joins `#[cfg(test)]` with `mod NAME;`.
2. `wiring_line_ok` accepts a non-`pub` `use` logical line optionally prefixed by `#[cfg(test)] `.

**Self-tests:**

| Case | Expected |
|---|---|
| `#[cfg(test)] use a::b;` added | PASS |
| `#[cfg(test)] use a::{b, c};` added | PASS |
| `#[cfg(test)]` on its own line above a multi-line `use a::{\n b,\n c,\n};` | PASS |
| attribute on its own physical line above `use a::b;` (rustfmt layout) | PASS |
| `#[cfg(test)] pub use a::b;` | FAIL |
| `#[cfg(test)] pub(super) use a::b;` | FAIL |
| `#[cfg(not(test))] use a::b;` | FAIL |
| `#[cfg(all(test, unix))] use a::b;` | FAIL |
| `#[allow(unused_imports)] use a::b;` | FAIL |

Every earlier self-test keeps its outcome. Report the new total.

**Real-history checks:** `--wiring` still passes on the MOD-07, MOD-08a and MOD-08b `e6f8c04` wire commits, with and without `--surface-base` where applicable.

**Gates:** baseline `verify`, `architecture_fitness`, `cpb3_api_freeze`, `make quick`, `make integrity`. External review, push, PR titled `MOD-01g: …`. No merge.

**Stop if** the rustfmt layout case needs anything beyond W1 items 1 and 2.

## 4. MOD-08b after MOD-01g merges

1. **Rebase** the branch (reset to `e6f8c04` first) onto the new `origin/main`. `PR_BASE` becomes that commit. MOD-01g does not touch `src/`, so the surface is unchanged. Re-run the default mode on every `move:` commit and `--wiring` on `e6f8c04`'s rebased equivalent.
2. `move:` — `monomorphize` from `lowering/generics.rs` to `walk.rs` (§2.1).
3. `wire:` — the three lines in §2.2, plus the `monomorphize` caller import. Run with `--wiring --surface-base PR_BASE`. The tree compiles here, and `cargo test --lib hir --no-run` passes.
4. `facade:` — `pub use walk::monomorphize;`, checked with `--facade --surface-base PR_BASE`.
5. `fmt:` only if needed, then `test:`.

**Coverage evidence in the PR body:** using the §2.1 script from `OD-MOD-BC-08A-BOUNDARIES-01`, show that every `pub`/`pub(crate)` item of `src/hir.rs` at `PR_BASE` is either still defined there or re-exported exactly once. The only new re-export expected is `monomorphize`.

**Acceptance** is otherwise as in `OD-MOD-BC-08B-REACH-01` §3, checked at PR HEAD.

**Sequence:** MOD-01g → MOD-08b (resume) → MOD-09.

**Owner:** msa-studio — ACCEPT — 2026-12-20.
