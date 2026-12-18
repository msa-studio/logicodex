# Owner decision — MOD-07 test classification, ratchet and corpus re-pin

**Decision ID:** `OD-MOD-BC-07-TESTS-INLINE-01` (amends `OD-MOD-BC-07-IMPL-SPLIT-01` §3)
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-07 baseline corpus and architecture ratchet boundary"
**Base checked:** `origin/main` = `7312aa638557ada4f23e45fba3d8806f56f742f0` (MOD-01c, PR #209)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-07-tests-inline-20261218.md`, first commit of the MOD-07 PR, after the `OD-MOD-BC-07-IMPL-SPLIT-01` file.

---

## 1. Findings

### Blocker 1 is the test-edge set, not the production set

Reproduction, owner side:

1. Copy `src/`, `research/` and `tests/` of `7312aa6`.
2. Make one change: extract the inline `#[cfg(test)] mod tests { … }` of `src/parser.rs` to `src/parser/tests.rs`, leaving `#[cfg(test)] mod tests;` in the parent.
3. Run `live_production_edges_match_allowed_baseline`.

Result: it fails with exactly `STALE-ENTRY parser->lexer (removal needs update mode)`, at `tests/architecture_fitness.rs:520`. That line is the **`test_edges`** assertion. The control run with no change passes.

Cause: the extractor marks only in-file `#[cfg(test)]` regions as test code. A file declared through `#[cfg(test)] mod tests;` is classified as production. The test edge `parser->lexer`, from `use crate::lexer::{Lexer, Lexicon, Token, TokenKind};` in the tests, then disappears. Its references fold into the production edge `parser->lexer`, which already exists.

The production `parser->lexer` edge never disappeared: the façade's `Parser { tokens: Vec<Token> }` still needs `crate::lexer`. Your proposed repair (direct `use crate::lexer::…` in child modules) adds nothing to the test-edge set and would not fix the failure. **Rejected.** Do not use update mode, and do not touch `allowed-edges.json`: the test dependency still exists, so recording its removal would be false evidence.

### Blocker 2 has the same root cause

The NR-3 scanner (`tests/nr3_enforcement.rs`) runs on `production_code()`, which strips inline `#[cfg(test)]` items, and scans `src/parser/tests.rs` as production. That is why `src/parser/tests.rs:papar` and `src/parser/tests.rs:perkakasan` appeared. They come from test-source strings such as `PAPAR x` and `ZON_PERKAKASAN`. Adding them would widen the production allowlist with test text. **Rejected.**

The entry `src/parser.rs:papar` → `src/parser/cursor.rs:papar` is a genuine path retarget. Its source is line 1930 on base, in `allows_beginner_line_terminator`. That change stands.

### Owner note

`OD-MOD-BC-07-IMPL-SPLIT-01` did not check how test-module extraction interacts with these two scanners, nor that `tests/fixtures/nr3_allowlist.txt` is a corpus member. This decision corrects both.

## 2. Decision

1. **Keep the parser unit tests inline.** The `#[cfg(test)] mod tests { … }` block stays at the end of `src/parser.rs`, unchanged (91 lines). Drop `src/parser/tests.rs` from the plan and from `move_paths`. Expected façade size: about 165 lines, under the 300-line limit.
2. **Rebuild your local branch from `origin/main`.** The branch is unpushed, so this is not a history rewrite.
   - Commits: `chore` (allowlist) → `move` (M1 only, no M2) → `wire` → `fmt` (only if needed) → `test` (NR-3 retarget) → `test` (bounded re-pin, item 4) → CODEOWNERS.
   - Reuse your existing work, but every commit must re-pass its own gate.
3. **Ratchet:** `allowed-edges.json` stays unchanged, and `architecture_fitness` passes **without** update mode.
4. **NR-3 fixture and corpus re-pin:**
   - **Fixture:** the only change allowed in `tests/fixtures/nr3_allowlist.txt` is replacing the line `src/parser.rs:papar` with `src/parser/cursor.rs:papar`. Use whichever file holds `allows_beginner_line_terminator` after the split. Comments stay unchanged.
   - **Re-pin method:** re-pin with the bounded procedure of `OD-MOD-BC-LV1-CORPUS-REPIN-01` §3, exactly as in `OD-MOD-BC-03-ALLOWLIST-REPIN-01`. Never run `record`.
   - **Captures:** two scratch captures; `records.jsonl` must be identical to the baseline.
   - **Allowed `corpus.json` difference:** only the `tests/fixtures/nr3_allowlist.txt` entry, its hash and size. The old hash is `642aa43e…`.
   - **Allowed `env.json` difference:** only `corpus_manifest_sha256`.
   - **`digest.json`:** regenerate with the `digest_json` function.
   - **Untouched:** `perf.json` and `records.jsonl`.
   - **Afterwards:** `verify` must PASS twice in a row.
   - **PR body:** show old and new hash and size, and the `corpus.json` diff.
5. **Options:**
   - Option A as written is rejected: its step 1 is wrong, and it permits the `tests.rs` entries.
   - Option B is rejected: no NR-3 predicate change inside MOD-07.
   - Option C is not needed: the tool fix in §3 does not block MOD-07.

**Stop if:**

- any other fixture or corpus entry changes;
- any record differs;
- the ratchet needs update mode;
- `parser_nesting_limit` or any parser test changes outcome.

## 3. MOD-01d — scheduled, not blocking MOD-07

**Goal:** both tools treat a file reached through `#[cfg(test)] mod NAME;` (and its descendant files) as test code.

- `tests/architecture_fitness.rs`: references in such files go to the test side.
- `tests/nr3_enforcement.rs`, and `tests/nr3_language_catalog.rs` if it scans these files: exclude such files the same way inline `#[cfg(test)]` items are excluded.

**Self-tests:**

| Case | Expected classification |
|---|---|
| `#[cfg(test)] mod t;` | its file is test |
| `#[cfg(not(test))] mod t;` | production |
| plain `mod t;` | production |
| nested `#[cfg(test)] mod u;` inside a test file | test |
| `#[cfg(all(test, …))]` | test |

**Neutral on `main`:** the only file affected today is `src/lexer/tests.rs` (MOD-06). It has no `crate::` references and no allowlist entries. So edges, allowlist, corpus and records must stay unchanged, and the PR shows this.

**Timing:** MOD-01d must merge before any PR that moves an inline test module into its own file (MOD-08b at the latest). Until then, test modules stay inline. This also amends `OD-MOD-BC-07-IMPL-SPLIT-01` §4: the M2 extraction step is suspended for test modules until MOD-01d merges. The parser tests may be extracted afterwards in MOD-13.

## 4. Acceptance (MOD-07, unchanged otherwise)

- `verify_move_only.py`: default mode on `move:`, `--wiring` on `wire:`.
- `verify` PASS twice after the re-pin.
- `architecture_fitness` green without update mode.
- `parser_nesting_limit`, `lexer_parser_test`, `v2_dictionary_identity`, the NR-3 suites, `cpb3_api_freeze`, `diag_identity_freeze` and `cargo test --lib parser` all pass.
- `make quick` and `make integrity`.
- External review, push, PR. No merge. `size-exception` under D-MOD-2.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
