# PR-20 Implementation Review: NR-2 M3 (fresh candidate)

- Branch: `feat/stage-b-pr20-nr2-m3-fresh-20261203`
- Baseline: `670983d` (`origin/main`, #169 "migrate NR-2 M2 to NR-3 message catalog")
- Head reviewed: `37359f1`; repair applied on top of `be668cf` (see Repair section)
- Authority: `docs/governance/stage-b-pr20-amendment-a20-1.md` (A20-1)
- This record is the only file added after `37359f1`. It does not authorize push, merge, release, or Stage B closure.

## Commits (baseline..head)

| SHA | Subject |
|---|---|
| `14d12e6` | docs: record PR-20 amendment A20-1 and Malay review |
| `ac3fdad` | chore: apply owner Malay review W-19-1 (A20-1) |
| `d7f0a1e` | refactor: remove Malay and mixed-language text from NR-2 M3 sources |
| `b5dd583` | test: add NR-3 M3 classification and enforcement (PR-20, A20-1) |
| `37359f1` | fix: pre-review scope repair for PR-20 (A20-1) |

## A20-1 scope

- A20-1.2: owner Malay review W-19-1 applied (37 rows; 36 unchanged, 1 corrected).
- A20-1.3: M3 files (`src/net/*`, `src/tier2/*`, `src/semantic.rs`, `src/semantic/type_checker.rs`) classified. Malay and mixed-language text removed from Rust source.
- A20-1.5: `tests/nr3_enforcement.rs` plus fixtures. Every checker has a synthetic negative test.
- A20-1.4: `Diagnostic` field privacy is deferred to PR-21. `src/span.rs` is untouched.
- A20-1.3 EN-CONTENT follow-ups (A20-1 section 3.3) stay in PR-21.

## Changed files

`git diff --shortstat 670983d 37359f1`: **27 files changed, 3386 insertions(+), 644 deletions(-)** (4030 changed lines).

| Group | Files | Insertions | Deletions |
|---|---|---|---|
| Rust source (`src/net/*` 10, `src/tier2/*` 6, `src/semantic.rs`, `src/semantic/type_checker.rs`) | 18 | 578 | 595 |
| Tests and fixtures (`tests/nr3_enforcement.rs`, `tests/nr3_language_catalog.rs`, `tests/fixtures/nr3_allowlist.txt`, `tests/fixtures/nr3_m3/malay_words_extra.txt`) | 4 | 938 | 7 |
| Governance docs (`stage-b-pr20-amendment-a20-1.md`, `reviews/malay-review-w19-1.md`, `nr2-message-classification.json`) | 3 | 1867 | 1 |
| Dictionary (`dict/lang/ms.json`, `dict/lang/ms.review.json`) | 2 | 3 | 41 |

All 27 paths fall inside the A20-1.6 file scope. Adding this record makes 28 files.

## Size-exception rationale

The PR is above 500 changed lines and needs `size-exception`. The scope is cohesive and not architectural:

- The bulk is mechanical NR-3 M3 enforcement: a 1660-line classification record (203 site entries with per-file evidence), a 835-line enforcement test, fixtures, and the A20-1 record.
- Source changes are one source cleanup: removing Malay and mixed-language text from 18 files, replaced by English developer text or removed comments. No control flow, public API, or `Diagnostic` shape changes.
- Splitting the cleanup from enforcement would leave either an unenforced rule or a failing test.
- A20-1.7 requires two review records above 1,000 changed lines. This document is the implementation review record. The independent review passes for this fresh candidate are not recorded here and remain owed before merge.

## Protected-path proof

`git diff --name-only 670983d 37359f1 -- <paths>` returned no files for each of:

- `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`
- `docs/architecture/` (including `current-authority.md` and `master-roadmap.md`)
- `.github/`, `scripts/`
- `src/span.rs`, `src/messages.rs`, `src/codegen.rs`, `src/hir.rs`, `src/lexer.rs`, `src/parser.rs`, `src/main.rs`, `src/layout.rs`, `src/ffi.rs`, `src/semantic/registry.rs`
- `dict/messages.json`, `dict/lang/en.json`
- `docs/governance/stage-b-known-lowering-gaps.json` (no class-R site)

HIR and `semantic_gate` Meaning Authority are unchanged. `src/semantic.rs` (`LegacyReferenceOnly`) was edited only for text.

## Classification totals (M3)

`docs/governance/nr2-message-classification.json`, `m3.counts`:

- total **203**, class I **203**, U **0**, R **0**
- 20 scope files, each with `file_reachable`, `user_visible` and non-empty evidence notes
- `user_visible: false` for all 20 files (required for class I); `file_reachable: false` for 19 files, `true` for `src/tier2/gate.rs` only
- No catalog key and no known-lowering-gap entry added

## W-19-1 Malay review

- `dict/lang/ms.review.json`: `status: REVIEWED`, `pending: []`.
- Record: `docs/governance/reviews/malay-review-w19-1.md` (37 rows, 36 approved unchanged, 1 corrected: `cli.profile_service_not_implemented`).

## Repair: reachability vs user-visibility (external-review finding on `src/tier2/gate.rs`)

Finding: the record marked `src/tier2/gate.rs` `cli_reachable: false`, but the file is compiled and called from `src/main.rs` `validate_capabilities` (`GateRef::parse`, `all_standard_domains`). Its `GateParseError` text is not user-visible: the parse error is discarded with `Err(_)` and the CLI prints the catalog message `cli.capability_malformed`.

- Schema: `cli_reachable` is replaced in all 20 `m3.files` records by two fields. `file_reachable`: code in the file can execute on a CLI command path. `user_visible`: a message site in the file can reach a user. `user_visible` implies `file_reachable`.
- Values: `src/tier2/gate.rs` is `file_reachable=true`, `user_visible=false`. Every other M3 file is `false`/`false`. Class I still requires `user_visible=false`; a U/R site would require `true`.
- Evidence checks: `tier2_gate_entry_only` is split into `tier2_entry_points` (only `gate.rs` has code on the CLI path) and `tier2_parse_error_discarded` (`gate.rs` text is not user-visible). `gate.rs` carries both.
- Enforcement (`tests/nr3_enforcement.rs`): `reachability_problems` requires both booleans on every file, rejects `cli_reachable`, `user_visible` without `file_reachable`, `file_reachable` without entry-point evidence, reachable-but-unproven visibility, and unreachable files without unreachability evidence. New tests: `tier2_gate_is_file_reachable_but_not_user_visible`, `reachability_checker_rejects_inconsistent_records` (includes the original `gate.rs` misclassification as a negative case). `m3_class_i_files_are_proven_unreachable_from_the_cli` is renamed `m3_class_i_files_are_proven_not_user_visible`.
- Unchanged: Rust source, `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `docs/architecture/`, `src/main.rs`, `src/span.rs`, catalog, class totals (203 I, 0 U, 0 R). No behavior change.
- Evidence artifact: none added under `research/`. A20-1.6 lists the allowed files and has no `research/` path, so evidence stays in logs. Commands are in the Validation section.

## Known limitation

Class-I status rests on evidence-backed non-visibility (file unreachable, or reachable with message text proven discarded), not on a type-level guarantee. Each file's `evidence` checks are re-run mechanically by `m3_class_i_files_are_proven_unreachable_from_the_cli`. A future CLI path that reaches or prints from an M3 file without tripping those checks would show unclassified English text. This is an accepted PR-20 limitation. PR-21 structured diagnostic fields should reduce it.

## Validation (head `37359f1`, logs `/tmp/pr20-fresh-*.log`)

| Check | Result | Source |
|---|---|---|
| Focused `nr3_enforcement` | 16 passed, 0 failed | `pr20-fresh-full.log` |
| Focused `nr3_language_catalog` | 22 passed, 0 failed | `pr20-fresh-full.log` |
| Full `cargo test` | PASS: 67 `test result: ok` lines, 0 FAILED, doc-test ok | `pr20-fresh-full.log` |
| `quick_integrity` | PASS (all gates `rc=0`) | `pr20-fresh-quick.log` |
| `enumerated_test_entries` | 1127 | `pr20-fresh-integrity.log` |
| `full_integrity` | PASS (all gates `rc=0`) | `pr20-fresh-integrity.log` |
| `cargo fmt` | PASS | `pr20-fresh-fmt.log` is empty (no diff); quick gate `cargo_fmt rc=0`; `cargo fmt --check` re-run exit 0 |
| `git diff --check` | PASS | `pr20-fresh-diff.log` is empty (no findings); quick gate `diff_check rc=0` |

The focused counts come from the full-run log. No separate focused log exists for the fresh candidate.

## Validation after repair (logs `/tmp/pr20-repair-*.log`)

Run from the repository root on the repaired tree, before the repair commit:

| Command | Result | Log |
|---|---|---|
| `cargo test --locked --test nr3_enforcement` | 18 passed, 0 failed | `pr20-repair-focused.log` |
| `cargo fmt --all -- --check` | exit 0 | `pr20-repair-fmt.log` |
| `git diff --check` | exit 0 | `pr20-repair-diff.log` |
| `cargo test --locked` | exit 0, 67 `test result: ok`, 0 FAILED | `pr20-repair-full.log` |
| `make quick` | `quick_integrity=PASS` | `pr20-repair-quick.log` |
| `make integrity` | `full_integrity=PASS`, `enumerated_test_entries=1129` (was 1127; +2 tests) | `pr20-repair-integrity.log` |

Logs live in `/tmp` and are not committed.
