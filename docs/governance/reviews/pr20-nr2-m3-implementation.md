# PR-20 Implementation Review: NR-2 M3 (fresh candidate)

- Branch: `feat/stage-b-pr20-nr2-m3-fresh-20261203`
- Baseline: `670983d` (`origin/main`, #169 "migrate NR-2 M2 to NR-3 message catalog")
- Head reviewed: `0576621` (`fix: harden tier2 GateRef::parse evidence and remove Ketuk headings (PR-20, A20-1)`)
- Authority: `docs/governance/stage-b-pr20-amendment-a20-1.md` (A20-1)
- This record is the only file changed after `0576621`. It does not authorize push, merge, release, or Stage B closure.

## Commits (baseline..head)

| SHA | Subject |
|---|---|
| `14d12e6` | docs: record PR-20 amendment A20-1 and Malay review |
| `ac3fdad` | chore: apply owner Malay review W-19-1 (A20-1) |
| `d7f0a1e` | refactor: remove Malay and mixed-language text from NR-2 M3 sources |
| `b5dd583` | test: add NR-3 M3 classification and enforcement (PR-20, A20-1) |
| `37359f1` | fix: pre-review scope repair for PR-20 (A20-1) |
| `be668cf` | docs: record PR-20 fresh implementation review |
| `356ac64` | fix: separate file reachability from user visibility in M3 classification (PR-20, A20-1) |
| `0576621` | fix: harden tier2 GateRef::parse evidence and remove Ketuk headings (PR-20, A20-1) |

## A20-1 scope

- A20-1.2: owner Malay review W-19-1 applied (37 rows; 36 unchanged, 1 corrected).
- A20-1.3: M3 files (`src/net/*`, `src/tier2/*`, `src/semantic.rs`, `src/semantic/type_checker.rs`) classified. Malay and mixed-language text removed from Rust source.
- A20-1.5: `tests/nr3_enforcement.rs` plus fixtures. Every checker has a synthetic negative test.
- A20-1.4: `Diagnostic` field privacy is deferred to PR-21. `src/span.rs` is untouched.
- A20-1.3 EN-CONTENT follow-ups (A20-1 section 3.3) stay in PR-21.

## Changed files

`git diff --shortstat 670983d 0576621`: **28 files changed, 4124 insertions(+), 655 deletions(-)** (4779 changed lines). This count includes the previous version of this record; the record commit after `0576621` changes only this file.

| Group | Files | Insertions | Deletions |
|---|---|---|---|
| Rust source (`src/net/*` 10, `src/tier2/*` 6, `src/semantic.rs`, `src/semantic/type_checker.rs`) | 18 | 589 | 606 |
| Tests and fixtures (`tests/nr3_enforcement.rs`, `tests/nr3_language_catalog.rs`, `tests/fixtures/nr3_allowlist.txt`, `tests/fixtures/nr3_m3/malay_words_extra.txt`) | 4 | 1522 | 7 |
| Governance docs (`stage-b-pr20-amendment-a20-1.md`, `reviews/malay-review-w19-1.md`, `reviews/pr20-nr2-m3-implementation.md`, `nr2-message-classification.json`) | 4 | 2010 | 1 |
| Dictionary (`dict/lang/ms.json`, `dict/lang/ms.review.json`) | 2 | 3 | 41 |

All 28 paths fall inside the A20-1.6 file scope.

## Size-exception rationale

The PR is above 500 changed lines and needs `size-exception`. The scope is cohesive and not architectural:

- The bulk is mechanical NR-3 M3 enforcement: a 1684-line classification record (203 site entries with per-file evidence), a 1418-line enforcement test, fixtures, and the A20-1 record.
- Source changes are one source cleanup: removing Malay and mixed-language text from 18 files, replaced by English developer text or removed comments. No control flow, public API, or `Diagnostic` shape changes.
- Splitting the cleanup from enforcement would leave either an unenforced rule or a failing test.
- A20-1.7 requires two review records above 1,000 changed lines. This document is the implementation review record. The independent review passes for this fresh candidate are not recorded here and remain owed before merge.

## Protected-path proof

`git diff --name-only 670983d 0576621 -- <paths>` returned no files for each of:

- `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`
- `docs/architecture/` (including `current-authority.md` and `master-roadmap.md`)
- `.github/`, `scripts/`
- `src/span.rs`, `src/messages.rs`, `src/codegen.rs`, `src/hir.rs`, `src/lexer.rs`, `src/parser.rs`, `src/main.rs`, `src/layout.rs`, `src/ffi.rs`, `src/semantic/registry.rs`
- `dict/messages.json`, `dict/lang/en.json`
- `docs/governance/stage-b-known-lowering-gaps.json` (no class-R site)

HIR and `semantic_gate` Meaning Authority are unchanged. `src/semantic.rs` (`LegacyReferenceOnly`) was edited only for comment text.

## Classification totals (M3)

`docs/governance/nr2-message-classification.json`, `m3.counts`:

- total **203**, class I **203**, U **0**, R **0**
- 20 scope files, each with `file_reachable`, `user_visible` and non-empty evidence notes
- `user_visible: false` for all 20 files (required for class I); `file_reachable: false` for 19 files, `true` for `src/tier2/gate.rs` only
- No catalog key and no known-lowering-gap entry added

## W-19-1 Malay review

- `dict/lang/ms.review.json`: `status: REVIEWED`, `pending: []`.
- Record: `docs/governance/reviews/malay-review-w19-1.md` (37 rows, 36 approved unchanged, 1 corrected: `cli.profile_service_not_implemented`).

## Reachability vs user-visibility (`src/tier2/gate.rs`)

Each M3 file record carries two facts: `file_reachable` (code in the file can execute on a CLI command path) and `user_visible` (a message site in the file can reach a user). `user_visible` implies `file_reachable`. `src/tier2/gate.rs` is `file_reachable=true`, `user_visible=false`; every other M3 file is `false`/`false`. Class I requires `user_visible=false`; a U/R site would require `true`.

Evidence checks: `tier2_entry_points` (only `gate.rs` has code on the CLI path) and `tier2_parse_error_discarded` (`gate.rs` text is not user-visible). `reachability_problems` enforces the consistency of both fields with the evidence.

## Repair: `GateRef::parse` call-site proof and Ketuk headings (commit `0576621`)

Findings from the latest external review, and the repair:

1. **Malay `Ketuk 1/2/3` in `src/semantic.rs`.** All 11 comment occurrences (3 section headings, 8 inline) now read as English (`Core Memory Model`, `Result Abstraction`, `File Handle ABI`, and the existing descriptive text). `ketuk` is added to `tests/fixtures/nr3_m3/malay_words_extra.txt`, so the M3 comment scan fails if it returns. `src/parser.rs` also contains `Ketuk` in comments; it is outside the A20-1.6 file scope and was not touched.
2. **Public `GateRef::parse` / `GateParseError` evidence.** The old check searched a 1500-character window after the call for any `Err(_)`, which an unrelated nearby `Err(_)` could satisfy, and only looked at `src/main.rs`. It is replaced in `tests/nr3_enforcement.rs`:
   - Inventory: every `.rs` file in the repository outside `target/` (and the test file itself) is scanned with comments stripped and whitespace squashed. Expected call sites are exactly `src/main.rs` (1) and `tests/capability_fabric.rs` (4). Any other direct call, `<GateRef>::parse`, `parse::<GateRef>`, `GateRef::{..}` import, `gate::*`/`tier2::*` glob, `GateRef`/`GateParseError`/`gate`/`tier2` rename (`as`), `type = GateRef` alias, `Self::parse(` call, or a `GateParseError` mention outside `gate.rs`/`mod.rs` fails.
   - `src/main.rs` (`catalog_rendered_error_discarded`): `check_validate_capabilities` brace-matches `validate_capabilities` and requires `GateRef` to appear once, as the sole scrutinee of a `match` followed directly by its block; exactly two arms, `Ok(<binding>)` and `Err(_)`; the `Err(_)` body is `errors.push(messages::render_pair("cli.capability_malformed", ..))`, and that key exists in `dict/messages.json`. Binding the error is rejected, so the library error text cannot be formatted.
   - `tests/capability_fabric.rs` (`test_target`): the file is a top-level integration-test target, no other source file names it, and each call sits in a `#[test]` function. Integration tests are not compiled into the `logicodex` binary and are not a CLI path. Their `unwrap()` calls would print the error only on a failing test run.
3. **Owner-level boundary (not an A20-1 blocker, stated openly).** `GateParseError` is public library API (`pub mod tier2` in `src/lib.rs`). A20-1 defines class U by `logicodex` CLI command paths, so a library consumer printing the error is outside this classification, and no in-repository call site shows it to a user. If the owner treats public library `Display` text as user-visible, that needs an A20-1 amendment, not a code guess. No runtime behavior was changed to resolve this.
4. **Mutation check (manual, not committed).** Changing `Err(_)` to `Err(_e)` in `src/main.rs` made `m3_class_i_files_are_proven_not_user_visible` fail with `error arm is Err(_e), expected Err(_)`; the change was reverted.

Tests added: `gate_parse_call_sites_are_enumerated_and_structurally_proven` and `gate_parse_checkers_reject_aliases_extra_sites_and_unrelated_err_windows` (negative cases: bound error, non-catalog arm, extra/wildcard arm, `?` propagation, alias, unrelated nearby `Err(_)`, second `GateRef` mention, missing catalog key, call outside the function, 11 inventory aliases/extra-site shapes, wrong test-target shapes).

Unchanged: Rust runtime code, `src/main.rs`, `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `docs/architecture/`, class totals (203 I, 0 U, 0 R).

## Known limitation

Class-I status rests on evidence-backed non-visibility (file unreachable, or reachable with message text proven discarded), not on a type-level guarantee. Each file's `evidence` checks are re-run mechanically by `m3_class_i_files_are_proven_not_user_visible`. A future CLI path that reaches or prints from an M3 file without tripping those checks would show unclassified English text. This is an accepted PR-20 limitation. PR-21 structured diagnostic fields should reduce it.

## Validation (head `0576621`, logs `/tmp/pr20-r2-*.log`, not committed)

| Command | Result | Log |
|---|---|---|
| `cargo test --locked --test nr3_enforcement` | 20 passed, 0 failed | `pr20-r2-focused.log` |
| `cargo test --locked --test nr3_language_catalog` | 22 passed, 0 failed | `pr20-r2-lang.log` |
| `cargo fmt --all -- --check` | exit 0 | `pr20-r2-fmt.log` |
| `git diff --check` | exit 0 | `pr20-r2-diff.log` |
| `cargo test --locked` | exit 0, 67 `test result: ok`, 0 FAILED | `pr20-r2-full.log` |
| `make quick` | `quick_integrity=PASS` | `pr20-r2-quick.log` |
| `make integrity` | `full_integrity=PASS`, `enumerated_test_entries=1131` (was 1129 at `356ac64`; +2 tests) | `pr20-r2-integrity.log` |

`nr3_enforcement` test names: `allow_list_never_names_message_prose_files_or_missing_files`, `catalog_checker_fails_closed`, `catalog_keys_and_placeholders_are_equal_in_both_languages`, `every_m3_output_site_is_classified`, `evidence_checks_fail_closed`, `gate_parse_call_sites_are_enumerated_and_structurally_proven`, `gate_parse_checkers_reject_aliases_extra_sites_and_unrelated_err_windows`, `language_checker_detects_malay_and_ignores_english`, `m3_class_i_files_are_proven_not_user_visible`, `m3_coverage_checker_rejects_unclassified_and_stale_sites`, `m3_every_message_site_is_classified_and_no_entry_is_stale`, `m3_files_build_no_diagnostics_or_catalog_messages`, `m3_scope_files_equal_the_filesystem`, `m3_site_entries_are_well_formed_and_class_i_has_unreachability_evidence`, `malay_review_is_complete_and_empty`, `no_malay_in_src_literals_or_m3_comments_beyond_the_allow_list`, `no_source_file_initialises_diagnostic_message_fields_with_prose`, `reachability_checker_rejects_inconsistent_records`, `site_detector_finds_prose_literals_and_output_macros`, `tier2_gate_is_file_reachable_but_not_user_visible`.

The validation ran on the tree of `0576621`; this record's commit changes only this file, and `git diff --check` is re-run on it before commit.
