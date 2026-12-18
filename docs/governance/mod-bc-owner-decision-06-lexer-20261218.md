# Owner decision — MOD-06 lexer split

**Decision ID:** `OD-MOD-BC-06-LEXER-01`
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-06 lexer split"
**Base checked:** `origin/main` = `9eec080def9bcd00cec9ced6f6750c9530d006ee` (MOD-05, PR #207)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-06-lexer-20261218.md`, first commit of the MOD-06 PR.

---

## 0. Pre-checks done on `9eec080`

- **Corpus:** none of `src/lexer.rs`, `tests/nr3_language_catalog.rs`, `tests/nr3_enforcement.rs`, `tests/v2_dictionary_identity.rs`, `dict/core_map.json` is in `corpus.json`. `records.jsonl` must stay byte-identical.
- **Ratchet:** the split creates submodules of `lexer` only. No new top-level edge is expected; `allowed-edges.json` must not change.
- **Lifecycle:** `src/lexer.rs` has no suppression attribute and no inventory row.
- **Other path readers:** `.github/CODEOWNERS` (`/src/lexer.rs`), `nr2-message-classification.json` (scope and sites), the two NR-3 tests. Archive scripts that name `src/lexer.rs` are left alone.

## 1. Answers

### Q1 — NR-3 path retargeting: **ACCEPT**, bounded

- `tests/nr3_language_catalog.rs` `PR19_FILES` and the classification `scope_files`: keep `src/lexer.rs` (the façade still exists) and **add** every new `src/lexer/*.rs` file. The scanned set may only grow.
- The Malay alias-row exemption (`tests/nr3_language_catalog.rs` line ~463, `tests/nr3_enforcement.rs` line ~2904) moves from `src/lexer.rs` to the file that holds `default_aliases()` after the split (`src/lexer/lexicon.rs`), and applies **only** there.
- `is_alias_table_row`, all assertions, counts and messages stay byte-identical.
- Classification `file`/`line` updates follow the standing rule `OD-MOD-BC-CLASSIFICATION-METADATA-01`.

### Q2 — edit-class steps: **ACCEPT**, with mechanical evidence

The three steps (split of `impl Lexer`, extraction of `mod tests`, façade wiring) go in separate `edit:` commits. Do not change `verify_move_only.py`.

Evidence for each, in the PR body:

- `git diff --color-moved=dimmed-zebra --color-moved-ws=allow-indentation-change` summary for the commit;
- a one-off script (not committed) that extracts every function body in `src/lexer.rs` at the base and in `src/lexer/**` at the head and prints, per function, SHA-256 of the body text with leading indentation removed. Every function must match; list the only allowed differences (visibility keywords from Q4, `mod`/`use` lines).

### Q3 — temporarily non-compiling `move:` commit: **ACCEPT**, with conditions

PRs on this repository are squash-merged, so an intermediate commit never lands on `main`. Conditions:

- `verify_move_only.py` passes on the `move:` commit;
- the **next** commit (`edit:` wiring) compiles; no two consecutive commits are non-compiling;
- the PR HEAD compiles and passes every gate;
- the PR body names the non-compiling commit and why.

### Q4 — `literals.rs` contents: **ACCEPT**

`integer`, `float_suffix_len`, `integer_suffix_len`, `string_literal` move as an `impl<'a> Lexer<'a>` block in `src/lexer/literals.rs`, bodies and signatures unchanged, not free functions.

Visibility: they are private methods of `impl Lexer` today, so callable anywhere inside the `lexer` module. After the move, mark them `pub(super)` — the same effective reach (module `lexer` and its children), not wider. The same rule applies to any other item that must cross between `lexer` submodules: `pub(super)` or `pub(in crate::lexer)`, never `pub(crate)` or `pub` unless it is already that today. List every such change in the PR body.

### Q5 — `include_str!` path and D-MOD-5 comment: **ACCEPT**

- In `src/lexer/lexicon.rs`, `include_str!("../dict/core_map.json")` becomes `include_str!("../../dict/core_map.json")`. The embedded bytes must be identical; `tests/v2_dictionary_identity.rs` (DIC-1) proves it.
- Add above `default_aliases()`: `// D-MOD-5 (OD-MOD-BC-A-MOD-1): kept unchanged during MOD-BC. Moving these aliases into dict/ is a post-MOD-BC behaviour change (it affects --dict overrides) and needs its own owner decision.`

### Q6 — V2 identity: **canonical test is `tests/v2_dictionary_identity.rs`**

It is the PR-09 harness (DIC-1 embedded dictionary, V2-1 Malay/English identity over `examples/` and `tests/fixtures/v2/`). Add it to your validation list; keep the rest of your list.

## 2. Also in MOD-06

- `.github/CODEOWNERS`: add `/src/lexer/ @mymsa` next to `/src/lexer.rs`.
- `src/lexer.rs` façade: module declarations and `pub use` of every item that is public at `logicodex::lexer::…` today. Every test-visible path keeps resolving (`cpb3_api_freeze` green).
- Inline tests (lines 1106 onwards) move to `src/lexer/tests.rs` unchanged; only the module wrapper changes.

## 3. Commit sequence

1. This decision file.
2. `chore(mod-06): register lexer split paths in move allowlist`.
3. `move(mod-06): relocate lexer items` (may not compile; Q3).
4. `edit(mod-06): facade wiring and visibility` (compiles).
5. `edit(mod-06): split impl Lexer literal methods`.
6. `edit(mod-06): extract lexer unit tests`.
7. `edit(mod-06): lexicon include path and D-MOD-5 note`.
8. `test(mod-06): retarget NR-3 lexer paths` + classification metadata + CODEOWNERS.

Acceptance: `verify` PASS, `records.jsonl` byte-identical; ratchet unchanged; `v2_dictionary_identity`, `lexer_parser_test`, NR-3 suites, `nr2_m1_*`, `cpb3_api_freeze`, `architecture_fitness`, `diag_identity_freeze`, `cargo test --lib lexer`; `make quick`; `make integrity`; `src/lexer.rs` façade 300 lines or fewer; fresh external review; push; PR; no merge. `size-exception` under D-MOD-2.

## 4. Stop if

- Any function body differs other than as Q2 allows.
- Any item needs visibility wider than today.
- The ratchet shows a new edge, or `verify` shows any record difference.
- The embedded dictionary bytes change.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
