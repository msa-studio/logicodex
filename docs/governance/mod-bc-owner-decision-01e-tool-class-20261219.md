# Owner decision — MOD-01e: tooling commit class, withdrawal of the `--bootstrap` instruction

**Decision ID:** `OD-MOD-BC-01E-TOOL-CLASS-01`
**Amends:**

- `OD-MOD-BC-07-IMPL-SPLIT-01` §2
- `OD-MOD-BC-NEXT-01D-01` §2
- `OD-MOD-BC-08A-BOUNDARIES-01` §3 and §4

**Date:** 2026-12-19
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-01e verifier commit class / bootstrap contradiction"
**Base checked:** `origin/main` = `5f3c218e42831ff26318860ea26ee43690bb8a8d`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-01e-tool-class-20261219.md`, in the MOD-01e PR, right after `OD-MOD-BC-01E-FACADE-PAIRING-01`.

---

## 1. Finding

On `main`, `verify()` in `scripts/dev/verify_move_only.py` uses `--bootstrap` only to admit **new** files listed in `bootstrap_paths`. Any other status fails, and the self-test `bootstrap modify rejected` asserts exactly that. This mode was built for the MOD-01 bootstrap, when the tools themselves were first added. It was never a gate for later changes to those tools.

My instruction to "commit under `--bootstrap`" (in the MOD-01c, MOD-01d and MOD-01e decisions) was wrong and is **withdrawn**. `verify_move_only.py` gates relocation commits (`move:`, `wire:`, `facade:`). It does not apply to a commit that changes a tool. The earlier "bootstrap pass" was an empty `HEAD..HEAD` range, and you were right to discard it.

Records check: the bodies of PRs #209 (MOD-01c) and #211 (MOD-01d) make no bootstrap claim, so no merged record needs correcting.

## 2. Decision: Option 3 — a `tool:` commit class

**Rename** `f69facf` to `tool(mod-01e): …`. This is local, unpushed history, so rewording is allowed.

**Gate for a `tool:` commit:** the tool's own evidence, not `verify_move_only.py`:

1. **The tool's own self-test** passes, and every earlier outcome is preserved. Report old and new totals (here: 112 `ok`).
2. **Real-history checks** named by the owner decision pass. For MOD-01e:
   - `--facade --range 7b679ae^..7b679ae --surface-base 2d3a431`;
   - `--wiring` on the six listed commits.
3. **Scope.** Only the tool file and its self-test change, plus the decision files. Show `git diff --stat` against the PR base.
4. **The full gate set:**
   - `mod_bc_baseline.sh verify`, twice;
   - `architecture_fitness`;
   - `cpb3_api_freeze`;
   - `make quick`;
   - `make integrity`.
5. External review.

Option 2 (widening `--bootstrap` to allow modifications) is **rejected**. It would let a tool change pass through a mode built for additions, and it adds no assurance beyond item 1 above.

## 3. Range hygiene (standing rule, plus one small addition to MOD-01e)

**Standing rule.** Every `verify_move_only.py` run quoted in a PR body shows:

- the exact command;
- `git rev-list --count <range>`, which must be at least 1;
- the result.

Your report says "Default strict verify: **PASS**" without a range. In the MOD-01e PR body, state its command and range. If it ran on a range containing only the `tool:` commit, remove that line: it does not apply, and that path would fail as "not approved".

**Addition to MOD-01e, as a second `tool:` commit:** `verify()` adds the problem `range:1: empty range (no commits)` when the range contains no commits.

- Append the problem; do not return early.
- New self-test: an empty range fails with that message.
- Stop with OWNER-QUESTION if any existing self-test changes outcome.

## 4. Standing commit classes (replaces the table in `OD-MOD-BC-08A-BOUNDARIES-01` §4)

| Prefix | Content | Gate |
|---|---|---|
| `docs:` | owner decision file, authority pointers | — |
| `chore:` | `move_paths` registration, CODEOWNERS | listed in PR body |
| `tool:` | change to MOD-BC tooling (`verify_move_only.py`, `architecture_fitness.rs`, NR-3 scanners, baseline scripts) | §2 items 1–5 |
| `move:` | relocation (M1/M2) | default mode |
| `wire:` | `mod`, non-`pub` `use`, `pub(super)` / `pub(in crate::PARENT)` | `--wiring` |
| `facade:` | re-exports and replacements (M4) | `--facade --surface-base PR_BASE` |
| `fmt:` | `cargo fmt` output | reproducible |
| `test:` | NR-3 retarget, metadata, additive negative-scan paths, bounded re-pin | standing rules |

**Additional rules:**

- A `tool:` change to a file in `harness-lock.json` also needs rule 2.3 of `OD-MOD-BC-MOD-01B-01`.
- A PR mixing `tool:` with `move:`, `wire:` or `facade:` commits is not allowed: a verifier must not change in the PR whose moves it verifies.

## 5. Remaining MOD-01e steps

1. Reword `f69facf` to `tool:`.
2. Add the empty-range `tool:` commit (§3).
3. Re-run the §2 gates on the final HEAD.
4. External review, push, PR titled `MOD-01e: …`. No merge.

**Next:** MOD-08b.

**Owner:** msa-studio — ACCEPT — 2026-12-19.
