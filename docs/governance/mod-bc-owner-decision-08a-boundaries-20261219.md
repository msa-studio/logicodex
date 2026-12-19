# Owner decision — MOD-08a commit boundaries, façade re-exports and verifier defect

**Decision ID:** `OD-MOD-BC-08A-BOUNDARIES-01`
**Date:** 2026-12-19
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-08a commit-boundary deviations"
**Base checked:** `origin/main` = `2d3a431abda8b6ebff7c387e95e4094741e0a4a5` (MOD-01d, PR #211)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-08a-boundaries-20261219.md`, first commit of the MOD-08a PR. Rebase the seven commits on top of it; this is local, unpushed history.

---

## 1. Findings (owner side, on `2d3a431`)

### Verifier defect, confirmed

In `scripts/dev/verify_move_only.py` line 433, `vis_inserted` requires `not old[p:].startswith("pub")`, with no word boundary. Any line whose next token starts with `pub` is treated as already public, so the visibility insertion is rejected.

Reproduced with `vis_forms('src/hir/symbols.rs')`:

| Line | Result | Correct? |
|---|---|---|
| `public_callables: …,` | rejected | no |
| `pubkey: u8,` | rejected | no |
| `tables: Vec<X>,` | accepted | yes |

This is a false **rejection**, the safe direction. Your `chore:` commit 790ed99 was the right workaround.

### Second gap, not yet exercised

`vis_inserted` accepts the insertion at any column. For example, `foo(a);` → `foo(pub(super) a);` passes `--wiring`. Such code does not compile, so it cannot reach `main` today. It is still a hole for MOD-01e (§3) to close.

### Façade re-exports

The MOD-08a card requires `hir.rs` to re-export every test-visible path, but `OD-MOD-BC-07-IMPL-SPLIT-01` M3 forbids `pub use` in `wire:` commits. My earlier pattern (§4 of that decision) did not provide for re-exports, because the parser kept its public types in the façade. That gap was mine. Your separate `facade:` commit was the right handling.

### NR-3-style negative scans

`tests/core_array_stage1.rs:242`, `tests/m13_owned_text.rs:198` and `tests/text_stage2.rs:429` assert that Malay names are absent from listed source files. After the move, `src/hir.rs` alone no longer covers the HIR code, so these lists must grow.

## 2. Decision: **Option A**, with conditions — the seven commits are accepted

### 2.1 `facade:` commit (`ca530a8`)

Accepted. From now on it is a standard commit class with these limits:

- It changes only the façade file, i.e. the parent `.rs` of the moved items.
- It only adds lines of the form `VIS use CHILD::{A, B, …};`, where `CHILD` is a direct child module declared in that file.
- `VIS` is exactly the item's visibility at base: `pub` → `pub use`, `pub(crate)` → `pub(crate) use`.
- No globs (`*`), no `as` aliases, no `self::`/`super::`/`crate::` paths.
- Every re-exported name was an item of that visibility in the façade at base, and was moved into `CHILD` by this PR's `move:` commit.
- No name is re-exported twice, and no name that stayed in the façade is re-exported.

**Evidence in the PR body.** A one-off script (not committed) lists every `pub` and `pub(crate)` item of `src/hir.rs` at base. For each item it shows either "still defined in `src/hir.rs`" or the single re-export line that covers it. Every item must be covered, and nothing extra may be re-exported. `cpb3_api_freeze` must pass.

### 2.2 Visibility for inline HIR tests

- `af13197` (`pub(super)` `SymbolTable` fields): accepted as a `wire:` commit. It must pass `--wiring`. `pub(super)` from `hir::symbols` gives the same reach as private-in-`hir` gave at base, i.e. `hir` and its descendants, including `hir::tests`.
- `790ed99` (`pub(super) public_callables`): accepted as an exception for **exactly one line**. Evidence in the PR body:
  - the full `git show 790ed99` diff;
  - a run of a locally patched, uncommitted copy of the verifier (line 433 using `re.match(r"pub\b", old[p:])`) with `--wiring` on that commit, giving **PASS**;
  - a statement that the official verifier's only failure on that commit is the defect above.
- Rewording 790ed99 from `chore:` to `wire:` is allowed but not required.

### 2.3 `test:` commit (`1b79954`)

The negative scans in the three test files above may change only **by adding paths**:

- keep `src/hir.rs`;
- add `src/hir/model.rs`, `src/hir/symbols.rs`, `src/hir/builtins.rs` and `src/hir/context.rs`;
- assertions, the word lists and the other files stay byte-identical.

This is now a standing rule: a negative source scan may only grow, and every file that receives moved content must join it. The NR-3 retarget and classification metadata follow `OD-MOD-BC-CLASSIFICATION-METADATA-01`; any `anchor.function` change means stop.

**Stop if** any of the three test files changes anything other than path entries.

### 2.4 Everything else stands

Your reported gates stand: move PASS, wiring PASS, `architecture_fitness`, `cpb3_api_freeze`, `make quick`, `make integrity`, `verify` twice, no corpus member changed.

Remaining steps:

1. Rebase onto this decision file.
2. Re-run the gates on the rebased HEAD.
3. External review.
4. Push.
5. PR titled `MOD-08a: …`.

No merge. `size-exception` under D-MOD-2.

## 3. MOD-01e — verifier repair, before MOD-08b (does not block MOD-08a)

**Files:** `scripts/dev/verify_move_only.py`, including its self-test, and this decision's reference in the PR body. Commit under `--bootstrap`.

1. **Word boundary.** Change the already-public guard to `re.match(r"pub\b", old[p:])`.
2. **Anchor.** A visibility insertion is accepted only at the start of the logical line, after leading whitespace and any outer attributes (`#[…]`) on the same logical line.
3. **New mode `--facade` (M4)** for `facade:` commits, checking §2.1 mechanically against the commit's base:
   - only the façade file changes;
   - only `VIS use CHILD::{…};` lines are added, with `CHILD` a `mod CHILD;` of that file;
   - every name was an item of visibility `VIS` in that file at the range base and is no longer defined there;
   - no globs, aliases or duplicates.

**Self-tests:**

| Case | Expected |
|---|---|
| `public_x:` / `pubkey:` field insertion | PASS |
| `pub fn` → `pub(super) pub fn` | FAIL |
| mid-line `foo(pub(super) a)` | FAIL |
| insertion after `#[allow(x)]` on the same line | PASS |
| `--facade`: correct re-export | PASS |
| `--facade`: glob | FAIL |
| `--facade`: alias | FAIL |
| `--facade`: wrong visibility (`pub use` for a base `pub(crate)` item) | FAIL |
| `--facade`: name never in the façade | FAIL |
| `--facade`: name still defined in the façade | FAIL |
| `--facade`: duplicate | FAIL |
| `--facade`: non-façade file | FAIL |

All existing self-tests keep their outcome.

**Acceptance (real history):**

- `--wiring` passes on MOD-08a's `790ed99` equivalent, once MOD-08a is on `main` (the squashed commit can be checked from the PR branch if it is still available; otherwise use a scratch reproduction).
- `--facade` passes on the MOD-08a façade commit.
- `verify` passes.
- `make quick`, `make integrity`.
- Review, push, PR `MOD-01e: …`. No merge.

**Stop if** the anchor rule rejects any visibility insertion already accepted in MOD-07 or MOD-08a.

## 4. Standing commit classes from MOD-08b onward (replaces `OD-MOD-BC-07-IMPL-SPLIT-01` §4)

| Prefix | Content | Gate |
|---|---|---|
| `docs:` | owner decision file | — |
| `chore:` | `move_paths` registration, CODEOWNERS | listed in PR body |
| `move:` | relocation (M1/M2) | default mode |
| `wire:` | `mod`, non-`pub` `use`, `pub(super)` / `pub(in crate::PARENT)` | `--wiring` |
| `facade:` | re-exports per §2.1 | `--facade` (after MOD-01e) |
| `fmt:` | `cargo fmt` output | reproducible |
| `test:` | NR-3 retarget, metadata, additive negative-scan paths, bounded re-pin | standing rules |

A split PR qualifies for `size-exception` when every commit passes its gate. Any other change: OWNER-QUESTION.

**Order:** MOD-08a (this PR) → MOD-01e → MOD-08b → work order order.

**Owner:** msa-studio — ACCEPT — 2026-12-19.
