# Owner decision — MOD-01e: M4 replacement of a private import by its re-export

**Decision ID:** `OD-MOD-BC-01E-FACADE-REPLACE-01` (amends `OD-MOD-BC-08A-BOUNDARIES-01` §2.1 and §3)
**Date:** 2026-12-19
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-01e facade verifier exactness"
**Base checked:** `origin/main` = `5f3c218e42831ff26318860ea26ee43690bb8a8d` (MOD-08a, PR #212)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-01e-facade-replace-20261219.md`, first commit of the MOD-01e PR, together with `OD-MOD-BC-08A-BOUNDARIES-01` if that file is not yet on `main`.

---

## 1. Finding

On `main`, `src/hir.rs` has `pub use context::LoweringContext;` (line 27) and no private import of the same name. The façade commit therefore replaced the private `use context::LoweringContext;`, added by the `wire:` commit, with its re-export. Keeping both lines would be a duplicate-name error (E0252). So the removal is required, not a deviation.

The add-only wording in `OD-MOD-BC-08A-BOUNDARIES-01` §2.1 was too narrow. That is my mistake; the history does not need repair.

## 2. Decision: Option 3, an exact replacement rule

Amend M4 (`--facade`). Besides the added re-export lines, a `facade:` commit may **remove** a line from the façade only when all of the following hold:

1. **Form of the removed line:**
   - non-`pub`;
   - of the form `use CHILD::NAME;` or `use CHILD::{A, B, …};`;
   - `CHILD` is a direct child module declared in the same file;
   - no glob, no alias (`as`), no `self::`/`super::`/`crate::` prefix.
2. **Every imported name is covered.** Each name it imports from `CHILD` is either:
   - re-exported from the **same** `CHILD` by a line added in the same commit, which itself passes every existing M4 rule; or
   - kept by an added non-`pub` line of the same form from the same `CHILD`.

   This allows a private multi-name import to shrink to the names that were not re-exported.
3. **No net change in scope.** The set of names imported into the façade from each `CHILD`, private and public together, is identical before and after the commit. M4 checks this.
4. **Single file.** Removed and added lines are in the façade file only. No other line changes, no reordering beyond the replaced lines, and no other file changes.

**Still a failure:**

- removing a `pub`/`pub(crate)` line;
- removing a glob such as `use builtins::*;`;
- removing a `use crate::…` line;
- any removed name not covered as in rule 2;
- any change outside the façade.

## 3. Self-tests to add (alongside the existing 85)

| Case | Expected |
|---|---|
| `use child::X;` → `pub use child::X;` | PASS |
| `use child::{X, Y};` → `pub use child::X;` + `use child::Y;` | PASS |
| `use child::{X, Y};` → `pub use child::X;` only (Y dropped) | FAIL |
| `use child::X;` removed, `pub use other::X;` added | FAIL |
| `use child::*;` removed | FAIL |
| `use crate::a::X;` removed | FAIL |
| `use child::X as Z;` removed | FAIL |
| `pub(crate) use child::X;` removed | FAIL |
| replacement plus an unrelated removed line | FAIL |

## 4. Acceptance (MOD-01e, otherwise unchanged)

- `--self-test` passes; the PR body shows old and new counts, and every earlier self-test keeps its outcome.
- `--facade` passes on the MOD-08a façade commit (`7b679ae`, from the PR branch or a scratch reproduction).
- `--wiring` passes on the `public_callables` commit and on the MOD-07 and MOD-08a `wire:` commits.
- `verify` passes.
- `make quick`, `make integrity`.
- External review, push, PR titled `MOD-01e: …`. No merge.

**Stop if:** any existing self-test changes outcome, or the MOD-08a façade commit needs more than rules 1–4 to pass.

**Next after MOD-01e:** MOD-08b.

**Owner:** msa-studio — ACCEPT — 2026-12-19.
