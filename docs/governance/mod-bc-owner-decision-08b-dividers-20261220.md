# Owner decision — MOD-08b: `impl Monomorphizer` section dividers

**Decision ID:** `OD-MOD-BC-08B-DIVIDERS-01`
**Date:** 2026-12-20
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-08b Owner Clarification Required — Generics Split"
**Base checked:** `origin/main` = `f6d01e9` (ROADMAP-H1, PR #215; MOD-01f is PR #214)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-08b-dividers-20261220.md`, in the MOD-08b PR, before the preparation commit.

---

## 1. Finding (owner side, on `f6d01e9`)

The comment-attachment rule in `split_items` attaches a `//` or `///` line to the item that follows it only when there is no blank line in between. Each of the five dividers in `impl Monomorphizer` is followed by a blank line. So M1 reports them as non-member text, which is why the generics move failed.

I checked this directly with `impl_parts` on the live block:

| Version of the block | Members | Non-member text |
|---|---|---|
| As on `main` | 27 | the 5 dividers |
| With only the blank line after each divider removed | 27 | none |

In the second version, each divider is attached to the member that follows it.

## 2. Decision: neither A nor B — Option C, a blank-line-only preparation commit

Do not delete the dividers: they document the method groups. Remove only the **one blank line directly after each of the five dividers**. Each divider then belongs to the first method of its group and moves with it:

| Divider | Moves with | Destination |
|---|---|---|
| `declarations`, `types`, `instances` | first method of its group | `lowering/generics.rs` |
| `statements`, `expressions` | `walk_block` / `walk_exprs` | `walk.rs` |

The dividers keep labelling their groups in the destination files.

**Commit:** `chore(mod-08b): attach Monomorphizer section dividers`, placed before the generics `move:` commit. It is not a `move:` commit: the default mode would see the changed member texts.

**Gate (mechanical; show the outputs in the PR body):**

- `git diff --numstat PREV..HEAD` shows exactly `0	5	src/hir.rs`.
- `git diff --ignore-blank-lines --exit-code PREV..HEAD` exits 0.
- Every deleted line is empty, and the line before each one is one of the five `// -----` dividers.
- `cargo fmt --check` passes.
- The tree compiles.

**After this commit:** the generics move and the walker move must pass the default mode with zero mismatches, with no further exception. If any mismatch remains, stop and send an OWNER-QUESTION with the exact output.

## 3. Standing rule (MOD-09 onward)

When a section-divider comment inside an inherent `impl` is separated from the next member by blank lines, the same blank-line-only `chore:` preparation is pre-approved, under the same gate:

- deleted lines are empty only;
- each deleted line directly follows a divider comment;
- `--ignore-blank-lines` diff is empty.

No new OWNER-QUESTION is needed for it. Deleting or rewording a comment is never covered by this rule.

Add the row to the commit-class table of `OD-MOD-BC-01E-TOOL-CLASS-01` §4:

| Prefix | Content | Gate |
|---|---|---|
| `chore:` (divider prep) | delete blank lines after section dividers inside an inherent impl | §3 gate above |

## 4. MOD-08b otherwise unchanged

- Your seven commits through `731012b` stand.
- Continue in this order:
  1. preparation commit (§2);
  2. generics `move:`;
  3. walker `move:`;
  4. remaining `move:` commits;
  5. `wire:` with `--wiring --surface-base PR_BASE`;
  6. `facade:` with `--facade --surface-base PR_BASE`;
  7. `fmt:`;
  8. `test:`.
- Acceptance stays as in `OD-MOD-BC-08B-REACH-01` §3.

**Owner:** msa-studio — ACCEPT — 2026-12-20.
