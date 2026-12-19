# Owner decision — MOD-01e: file-wide pairing and surface base for M4

**Decision ID:** `OD-MOD-BC-01E-FACADE-PAIRING-01` (amends `OD-MOD-BC-08A-BOUNDARIES-01` §3, `OD-MOD-BC-01E-FACADE-REPLACE-01` and `OD-MOD-BC-01E-FACADE-GLOB-01` §4)
**Date:** 2026-12-19
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-01e façade pairing across diff hunks and base selection"
**Base:** `origin/main` = `5f3c218e42831ff26318860ea26ee43690bb8a8d`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-01e-facade-pairing-20261219.md`, in the MOD-01e PR, right after `OD-MOD-BC-01E-FACADE-GLOB-01`.

---

## 1. Findings

**Pairing.** Rule 3 of `OD-MOD-BC-01E-FACADE-REPLACE-01` already defines the check per child over the whole file: the set of names the façade imports from each `CHILD` must be the same before and after the commit. Diff hunks are an implementation detail, and the verdict must not depend on them. The hunk-local pairing is an implementation defect, not a rule question.

**Base.** In `OD-MOD-BC-08A-BOUNDARIES-01` §3 I wrote "at the range base". For a façade commit checked alone, that is wrong: the move commit has already removed the items from the façade at `7b679ae^`. The intended reference was always the PR's starting point, i.e. the façade before the `move:` commit. That is my error.

## 2. Decision: Option 1, made exact

### P1 — File-wide pairing (M4)

Pairing of removed and added `use` lines is computed over the whole façade file, independent of diff layout.

For each `CHILD`, the verifier builds the name multiset over all removed lines and all added lines in the file. Then:

- `OD-MOD-BC-01E-FACADE-REPLACE-01` rules 1–4 and `OD-MOD-BC-01E-FACADE-GLOB-01` G1–G6 apply to those per-child sets;
- every line of the façade that is neither a removed `use` line nor an added `use` line must appear unchanged and in the same relative order. Any other change or reordering fails.

### P2 — Surface base (M4)

- Add the option `--surface-base REV`.
- The checks "this name was an item of visibility `VIS` in the façade" and "this name stayed in the façade" use the façade file at `REV`.
- All other checks use the checked range as today:
  - which lines changed;
  - G2 glob surface at the commit head;
  - the final import sets.
- Without `--surface-base`, `REV` defaults to the range base, so all existing self-tests keep their behaviour.

**Conditions, checked by the verifier:**

1. **Ancestry.** `REV` must be an ancestor of the range base (`git merge-base --is-ancestor`). Otherwise the check fails.
2. **Item really moved to `CHILD`.** For every re-exported name:
   - at `REV` it is a top-level item of visibility `VIS` in the façade;
   - at the range head it is a top-level item of the same name and the same visibility in `CHILD`, and no longer defined in the façade;
   - at `REV` it was not defined in `CHILD`, or `CHILD`'s file did not exist.
3. **Unchanged rules.** No glob, alias, duplicate, or `self::`/`super::`/`crate::` path in added re-exports.

**Usage:** a `facade:` commit is checked with `--range C^..C --surface-base PR_BASE`, where `PR_BASE` is the `origin/main` commit the PR branch started from. The PR body states `PR_BASE`.

Option 2 (a scratch reconstruction to make hunks adjacent) is rejected. The verifier must judge real history, and its verdict must not depend on how the diff is laid out.

## 3. Self-tests (additional)

| Case | Expected |
|---|---|
| Re-export added at the top, matching private import removed far below with unchanged lines between | PASS |
| Same layout, but the removed import is from a different child than the re-export | FAIL |
| Cross-hunk replacement that also reorders an unrelated line | FAIL |
| `--surface-base` not an ancestor of the range base | FAIL |
| Re-exported name not an item of the façade at `--surface-base` | FAIL |
| Re-exported name not an item of `CHILD` at range head | FAIL |
| Re-export visibility differs from the item's visibility at `--surface-base` | FAIL |
| Name already in `CHILD` at `--surface-base` (not moved by this PR) | FAIL |
| Two-commit history (move, then façade) checked with `--surface-base` = first parent of the move | PASS |

Every earlier outcome stays unchanged. Report the new total.

## 4. Real-history check

```text
verify_move_only.py --facade --range 7b679ae^..7b679ae --surface-base 2d3a431
```

It must PASS, covering:

- the `model` glob, under G1–G6;
- `context` and `symbols`, under replacement rules 1–4 with P1;
- the re-exports, under P2.

**Stop if** it fails after P1 and P2 are implemented. Send an OWNER-QUESTION with the exact output.

## 5. Acceptance (otherwise unchanged)

- Self-test passes.
- `--wiring` passes on the MOD-07 and MOD-08a `wire:` commits and on the `public_callables` commit.
- §4 passes.
- `verify` passes.
- `architecture_fitness` and `cpb3_api_freeze` pass.
- `make quick`, `make integrity`.
- External review, push, PR titled `MOD-01e: …`. No merge.

**Next:** MOD-08b. Its `facade:` commits use `--surface-base` with that PR's base.

**Owner:** msa-studio — ACCEPT — 2026-12-19.
