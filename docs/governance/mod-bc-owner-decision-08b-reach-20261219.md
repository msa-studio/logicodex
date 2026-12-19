# Owner decision — MOD-08b: ancestor reach in `--wiring` (MOD-01f first)

**Decision ID:** `OD-MOD-BC-08B-REACH-01`
**Date:** 2026-12-19
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-08b: `--wiring` cannot express the base reach of items moved into `hir/lowering/`"
**Base checked:** `origin/main` = `0413ffd2f303ccc0105e1fa14c9c5a96fa576673` (MOD-01e, PR #213)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-08b-reach-20261219.md`, first commit of the MOD-01f PR. The MOD-08b PR body cites it.

---

## 1. Findings (owner side, on `0413ffd`)

**Your reproduction is confirmed.** `vis_forms('src/hir/lowering/expressions.rs')` gives only `pub(super)` and `pub(in crate::hir::lowering)`. So `pub(in crate::hir) fn lower_expr_ast` is rejected. The private items of `src/hir.rs` have base reach `crate::hir` (for example `lower_expr_ast` at line 2335, `struct Monomorphizer` at 2556, `reserved_prefix_diagnostic` at 2714, `catalog_diagnostic` at 2724, and `impl Monomorphizer` at 2748).

**A second gap your question did not raise: module paths.**

- For a method call (`self.walk_expr(…)`), the method's own visibility is enough.
- A free function or a type used from `hir` or `hir::walk` must be **named by path**, for example `lowering::expressions::lower_expr_ast` or `lowering::generics::Monomorphizer` (in `impl Monomorphizer` inside `walk.rs`).
- A private `mod expressions;` in `lowering/mod.rs` is visible only inside `lowering`. So even `pub(in crate::hir)` on the item would not compile, unless the module declaration itself carries `pub(super)` or `pub(in crate::hir)`.
- `--wiring` accepts only a bare `mod NAME;` as a new line today.

**The problem recurs later.** MOD-12 (`codegen/target/*.rs`, reached from `codegen`) has the same shape. So Options 2 and 3 would fix only this card and distort its layout. **Rejected.**

## 2. Decision: Option 1, made exact, as `tool:` PR **MOD-01f** before MOD-08b

**File:** `scripts/dev/verify_move_only.py` only (plus this decision file). Commit class `tool:`, gated per `OD-MOD-BC-01E-TOOL-CLASS-01` §2.

**Scope of the new rules:** both are active **only** with `--wiring --surface-base REV`. Without `--surface-base`, M3 behaves exactly as today.

### R1 — Ancestor reach for an item moved from an ancestor file

A line that differs from its old line only by the insertion of `pub(in crate::P) ` at the item anchor (MOD-01e anchoring rules) is accepted when all of the following hold:

1. **`P` is a proper ancestor** of the module of the edited file `F`.
2. **Identity of the declaration in `F` at the range head:**
   - a top-level item of `F`: kind and name;
   - or a member of a top-level inherent impl of `F`: header key, member kind and name;
   - or a named field of a top-level struct of `F`: struct name and field name.
3. **The same identity existed, private, in P's file at `REV`:**
   - top level, a member of a top-level inherent impl with the same header key, or a field of a top-level struct of the same name;
   - with no visibility keyword;
   - exactly once.

   Items inside an inline module (including `#[cfg(test)] mod tests { … }`) do not count.
4. **The identity did not exist in `F` at `REV`**, or `F` did not exist.
5. **The inserted visibility is exactly `pub(in crate::P)`.** `pub(super)` remains accepted as today when `super` is the file's parent.

The resulting reach equals the base reach: `crate::P` and its descendants. Anything else fails closed:

- an ambiguous or missing match;
- a tuple field;
- an item that was `pub`, `pub(crate)` or `pub(super)` at `REV`;
- `P` = `crate`;
- a non-ancestor `P`.

### R2 — Visibility on a new module declaration

A new line `VIS mod NAME;` in a file declaring module `M` is accepted when:

1. **`NAME`'s file is new:** neither `NAME.rs` nor `NAME/mod.rs` under M's directory existed at `REV`.
2. **`VIS` is `pub(super)`** (from `M`), **or `pub(in crate::A)`**, where `A` is `M` itself or a proper ancestor of `M`, and `A` is not `crate`.

R2 cannot widen any item's reach. An item is reachable only within the narrower of its own visibility and its module path, and R1 bounds item visibility to base reach.

`pub`, `pub(crate)`, `#[path]` and `pub use` stay rejected, as today.

### Self-tests

| Case | Expected |
|---|---|
| `src/hir/lowering/x.rs`: `pub(in crate::hir) fn f` where `fn f` was private top-level in `src/hir.rs` at `REV` | PASS |
| same, for a member of `impl Mono` moved into `impl Mono` in `lowering/x.rs` | PASS |
| same, for a private field of `struct Mono` | PASS |
| `pub(in crate::hir)` on an item that was `pub(super)` at `REV` | FAIL |
| `pub(in crate::hir)` on an item that was in `#[cfg(test)] mod tests` at `REV` | FAIL |
| `pub(in crate::hir)` on an item absent from `src/hir.rs` at `REV` | FAIL |
| two private items with the same identity at `REV` (ambiguous) | FAIL |
| `pub(in crate::other)` | FAIL |
| `pub(in crate)` | FAIL |
| `pub(crate)` | FAIL |
| R1 insertion without `--surface-base` | FAIL (unchanged behaviour) |
| `pub(super) mod x;` in `lowering/mod.rs`, `x.rs` new | PASS |
| `pub(in crate::hir) mod x;` in `lowering/mod.rs`, `x.rs` new | PASS |
| `pub(super) mod x;` where `x.rs` existed at `REV` | FAIL |
| `pub(crate) mod x;` | FAIL |
| `pub mod x;` | FAIL |

Every earlier self-test keeps its outcome. Report the new total.

### Real-history and dry-run acceptance

1. `--wiring` still passes on the MOD-07 and MOD-08a `wire:` commits, with and without `--surface-base`.
2. **Scratch dry run on `0413ffd`, not pushed:**
   - move `lower_expr_ast`, `struct Monomorphizer` with its `impl` members and the two shared diagnostics into `hir/lowering/` and `hir/walk.rs` as in your plan;
   - the `move:` commit passes the default mode;
   - a `wire:` commit using R1 and R2 passes `--wiring --surface-base 0413ffd`;
   - the tree compiles.
3. **Negative dry run:** the same branch with `pub(crate)` on one function fails.
4. Gates: `verify` (baseline), `architecture_fitness`, `cpb3_api_freeze`, `make quick`, `make integrity`.
5. External review, push, PR titled `MOD-01f: …`. No merge.

**Stop if:**

- any earlier self-test changes outcome;
- the dry run needs anything beyond R1 and R2 (for example a re-export of a private item, or `pub(crate)`).

## 3. MOD-08b after MOD-01f merges

- **Layout:** keep the card's layout: `hir/lowering/` by concern, `hir/walk.rs` and `hir/tests.rs`.
- **Inline tests:** they move to `hir/tests.rs` by M2 and stay byte-identical. This is permitted since MOD-01d.
- **Wiring:** every `wire:` commit runs with `--wiring --surface-base PR_BASE`.
- **Façade:** every `facade:` commit runs with `--facade --surface-base PR_BASE`. Re-exports follow §2.1 of `OD-MOD-BC-08A-BOUNDARIES-01` (only items that were `pub` or `pub(crate)` at base).
- **Size:** `src/hir.rs` façade at most 300 lines.
- **Commit classes and gates:** as in `OD-MOD-BC-01E-TOOL-CLASS-01` §4.
- **Corpus:** check every changed path against `corpus.json` before the first commit, and list the result in the PR body.
- **Negative source scans** (`core_array_stage1`, `m13_owned_text`, `text_stage2`): additive paths only, including every new `hir/**` file that receives moved code.

**Sequence:** MOD-01f → ROADMAP-H1 (docs only, `OD-STAGE-H-ENTERPRISE-01`) → MOD-08b.

**Owner:** msa-studio — ACCEPT — 2026-12-19.
