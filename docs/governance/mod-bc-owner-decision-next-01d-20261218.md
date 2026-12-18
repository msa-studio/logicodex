# Owner decision — next MOD-BC card after PR #210: MOD-01d, then MOD-08a

**Decision ID:** `OD-MOD-BC-NEXT-01D-01`
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — next MOD-BC task after merged PR #210"
**Base checked:** `origin/main` = `dc9654d52d5df5c75dd5433b254bea8a74ed1bbb` (PR #210)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-next-01d-20261218.md`, first commit of the MOD-01d PR.

---

## 1. Answer: Option B — next card is **MOD-01d**, then **MOD-08a**

**Authoritative sequence.** The source of truth is `docs/governance/mod-bc-work-order-a-mod-1.md` §4 (owner decision `OD-MOD-BC-A-MOD-1`), plus the cards inserted by later owner decisions:

| Inserted card | Placement | Inserted by |
|---|---|---|
| MOD-00b | after MOD-00 | — |
| MOD-01b | after MOD-01 | `OD-MOD-BC-MOD-01B-01` |
| MOD-01c | before MOD-07 | `OD-MOD-BC-07-IMPL-SPLIT-01` |
| MOD-01d | before any PR that extracts an inline test module | `OD-MOD-BC-07-TESTS-INLINE-01` §3 |

**The older candidate list is not authoritative.** §6 of `docs/governance/stage-bc-modularization-gate-and-lmams.md` ("Candidate PRs (MOD-00 … MOD-13)") was superseded by the work order, and its labels differ from the work order's. Do not use its numbering. Your stop was correct: `current-authority.md` does not point to the work order. §3 of this decision fixes that.

**Order from here:**

1. **MOD-01d** (this decision, §2).
2. **MOD-08a** — work order §4 row 12, card "MOD-08a — HIR model and symbols".
3. Then work order table order: MOD-08b, MOD-09, MOD-10, MOD-11, MOD-12, MOD-D1, MOD-D2, MOD-D3, MOD-13, MOD-14. Each card needs no new next-task question. Stop only on a genuine ambiguity in its card.

**Why MOD-01d comes first:**

- MOD-08b (`hir/tests.rs`) and MOD-09 (`semantic_gate/tests/`) both extract inline test modules into files.
- MOD-01d is small and neutral on `main`.
- Doing it now removes that dependency before the HIR chain starts.

**PR #210 post-merge check — compliant:**

- `src/parser.rs` is 162 lines, with the tests inline.
- No `src/parser/tests.rs` exists.
- `allowed-edges.json` is unchanged.
- The only fixture change is `src/parser.rs:papar` → `src/parser/cursor.rs:papar`.
- The bounded re-pin touched `corpus.json`, `env.json` and `digest.json` only; `records.jsonl` is untouched.
- Both MOD-07 decision files are on `main`.

One process note: the PR title lacked the card ID. From now on, every MOD-BC PR title starts with its card ID (for example `MOD-08a: …`).

## 2. MOD-01d — test-only file classification

### Rule

A source file is **test-only** when either:

- its module declaration in the parent file is `mod NAME;` (any visibility) directly preceded by the attribute `#[cfg(test)]` — exact match after whitespace normalization, the same fail-closed predicate as `nr3_scan::production_code_source`; or
- it is a descendant file of a test-only file.

**Resolving the child file.** Parent `src/x.rs` resolves to `src/x/NAME.rs` or `src/x/NAME/mod.rs`. A parent named `lib.rs`, `main.rs` or `mod.rs` resolves in its own directory. A `#[path]` attribute on such a declaration is an extraction error (fail-closed). The tool never guesses a path.

**Out of scope:** `#[cfg(all(test, …))]`, `#[cfg(any(…))]` and other compound predicates. They stay production (fail-closed). This corrects the self-test row in `OD-MOD-BC-07-TESTS-INLINE-01` §3 that listed `all(test, …)` as test. No such declaration exists on `main`. In-file `#[cfg(...)]` region handling in both tools stays as it is.

### Files and changes

- **`tests/architecture_fitness.rs`** (bootstrap path; commit under `--bootstrap`):
  - `extract_tree` computes the set of test-only files first.
  - Every reference in a test-only file goes to `out.test`.
- **`tests/nr3_enforcement.rs`**, module `nr3_scan`:
  - add one shared helper that returns the set of test-only files under `src/`, using the rule above;
  - in both `production_code(rel)` wrappers (`tests/nr3_enforcement.rs`, and `tests/nr3_language_catalog.rs`, which shares `nr3_scan`), return an empty string for a test-only file. Every NR-3 production scan then treats such a file exactly like an inline `#[cfg(test)]` item.
- Nothing else in either file changes.

### Self-tests (temporary-directory trees, through the real entry points)

| Case | Expected classification |
|---|---|
| `#[cfg(test)] mod t;` | `t.rs` is test |
| `#[cfg(test)] pub(crate) mod t;` | test |
| `#[cfg(not(test))] mod t;` | production |
| `#[cfg(all(test, unix))] mod t;` | production (fail-closed) |
| plain `mod t;` | production |
| `#[cfg(test)] mod t { … }` inline | unchanged existing behaviour |
| nested `mod u;` inside a test-only file | test |
| `t/mod.rs` layout | test |
| `#[path = "x.rs"]` on a `#[cfg(test)] mod t;` | extraction error |
| `#[cfg(test)]` separated from `mod t;` by another item | production |

### Neutrality on `main` (show in the PR body)

On `dc9654d` the only test-only file is `src/lexer/tests.rs`. It has no `crate::`/`logicodex::` references and no NR-3 hits. The PR must show:

- the edge report printed by `live_production_edges_match_allowed_baseline` is byte-identical before and after;
- the NR-3 hit sets are identical before and after;
- `allowed-edges.json`, `tests/fixtures/nr3_allowlist.txt`, `nr2-message-classification.json` and every baseline member are unchanged;
- `mod_bc_baseline.sh verify` passes.

### Commits

1. This decision file.
2. `test(mod-01d): classify cfg(test) file modules as test code in architecture fitness` (`--bootstrap`).
3. `test(mod-01d): exclude cfg(test) file modules from NR-3 production scans`.
4. `docs(mod-01d): point current authority to the MOD-BC work order` (§3).

### Acceptance

- `architecture_fitness` passes (all tests, including the new ones).
- The NR-3 suites pass.
- `verify_move_only.py --self-test` passes.
- `verify` passes.
- `make quick`, `make integrity`.
- External review, push, PR. No merge.

### Stop if

- any edge, hit, allowlist entry or baseline member changes;
- the rule needs a predicate wider than exact `#[cfg(test)]`;
- any existing self-test changes outcome.

## 3. Authority pointer (commit 4 of MOD-01d, docs only)

**`docs/architecture/current-authority.md`** — add after the LEX-BC placement note:

> **MOD-BC sequence (2026-12-18):** the authoritative card list and order is `docs/governance/mod-bc-work-order-a-mod-1.md` §4, plus cards inserted by owner decisions (MOD-00b, MOD-01b, MOD-01c, MOD-01d). The next card is named in the latest MOD-BC owner decision (`OD-MOD-BC-NEXT-01D-01`: MOD-01d, then MOD-08a, then work order order).

**`docs/governance/stage-bc-modularization-gate-and-lmams.md`** — add one line directly under the heading of §6:

> **Superseded (2026-12-18, `OD-MOD-BC-NEXT-01D-01`):** this candidate list is historical. The authoritative cards and numbering are in `docs/governance/mod-bc-work-order-a-mod-1.md` §4.

No other text in either file changes.

## 4. Forward notes for MOD-08a

- **Scope:** the card moves data types, symbols, builtins and context only. The large `impl<'a> LoweringContext<'a>` and `impl Monomorphizer` blocks belong to MOD-08b. Do not split them in MOD-08a.
- **Tests:** the inline `hir.rs` tests stay inline in MOD-08a. Extraction to `hir/tests.rs` is in the MOD-08b card, after MOD-01d has merged.
- **Pattern:** use the `OD-MOD-BC-07-IMPL-SPLIT-01` pattern (`move:` default mode, `wire:` `--wiring`, `fmt:` reproducible). Use the corpus re-pin procedure only if a changed path is a corpus member; check `corpus.json` for every changed path before the first commit and list the result in the PR body.
- **Ratchet:** any NEW-EDGE or STALE-ENTRY means stop.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
