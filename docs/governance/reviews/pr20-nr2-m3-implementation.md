# PR-20 Implementation Review: NR-2 M3 (fresh candidate)

- Branch: `feat/stage-b-pr20-nr2-m3-fresh-20261203`
- Baseline: `670983dc9765fe42dde12e9b6db5f6c9252311a4` (`origin/main`, #169 "migrate NR-2 M2 to NR-3 message catalog")
- Exact candidate/review-record head: `HEAD` (this resulting docs-only review-record commit; parent `7bf37bc`)
- Validated implementation/code head: `7bf37bc8122f4e78fcbb81f10b114c2c8b2f9499` (`fix: close remaining PR-20 review blockers`)
- Authority: `docs/governance/stage-b-pr20-amendment-a20-1.md` (A20-1)
- This record distinguishes the resulting exact candidate/review-record head from the validated implementation/code head. The review-record head is docs-only; the validated implementation range is `670983d..7bf37bc`, while the exact candidate/review-record range is `670983d..HEAD`. It does not authorize push, merge, release, or Stage B closure.

## Commits (baseline..exact candidate/review-record head `HEAD`; validated implementation/code head `7bf37bc`)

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
| `5b69268` | docs: update PR-20 implementation review to head 0576621 |
| `e8b66b2` | test: harden PR-20 NR-3 enforcement |
| `6ae48be` | test: verify transitive tier2 entry reachability |
| `71e4456` | docs: bind PR-20 review to repaired candidate |
| `872ad53` | test: structurally detect NR-3 message sites |
| `0d4b860` | test: fail closed after cfg(test) modules |
| `de1bb27` | docs: bind PR-20 review to 0d4b860 |
| `ea2d60f` | test: make PR-20 scanners fail closed |
| `3f3ab84` | docs: record PR-20 scanner repair validation |
| `03af9f9` | fix: harden PR-20 scanner scope and rejection |
| `4e42e2f` | docs: bind PR-20 review to current head |
| `37f736e` | fix: fail closed on malformed character literals |
| `eb722ec` | docs: bind PR-20 review to char scanner repair |
| `431d058` | fix: validate PR-20 scanner escapes and lifetimes |
| `daf9f69` | docs: bind PR-20 review to scanner repair head |
| `aafb7e7` | fix: harden PR-20 scanner escape validation |
| `9acbac9` | docs: distinguish PR-20 candidate and validated heads |
| `7493800` | docs: bind PR-20 review to candidate 9acbac9 |
| `17e91f0` | fix: reject non-ASCII byte string bodies |
| `3ee9ef1` | docs: update PR-20 scanner review record |
| `7f41535` | fix: close PR-20 scanner bypasses |
| `88658ac` | docs: bind PR-20 review record to exact head |
| `7bf37bc` | fix: close remaining PR-20 review blockers |
| `HEAD` | docs: distinguish validated implementation and review-record heads |

## A20-1 scope

- A20-1.2: owner Malay review W-19-1 applied (37 rows; 36 unchanged, 1 corrected).
- A20-1.3: M3 files (`src/net/*`, `src/tier2/*`, `src/semantic.rs`, `src/semantic/type_checker.rs`) classified. Malay and mixed-language text removed from Rust source.
- A20-1.5: `tests/nr3_enforcement.rs` plus fixtures. Every checker has a synthetic negative test.
- A20-1.4: `Diagnostic` field privacy is deferred to PR-21. `src/span.rs` is untouched.
- A20-1.3 EN-CONTENT follow-ups (A20-1 section 3.3) stay in PR-21.

## Changed files

`git diff --shortstat 670983d..7bf37bc` for the validated implementation/code: **28 files changed, 5685 insertions(+), 757 deletions(-)** (6442 changed lines). The exact candidate/review-record range `670983d..HEAD` is **28 files changed, 5687 insertions(+), 757 deletions(-)** (6444 changed lines); its two additional lines are docs-only review-record updates. This includes the structural production scanner repair and its regression tests in the two authorized NR-3 integration-test paths; the scanner helper is inline in `tests/nr3_enforcement.rs` and reused mechanically by `tests/nr3_language_catalog.rs`; `tests/nr3_scan.rs` is not part of the candidate.

| Group | Files | Insertions | Deletions |
|---|---|---|---|
| Rust source (`src/net/*` 10, `src/tier2/*` 6, `src/semantic.rs`, `src/semantic/type_checker.rs`) | 18 | 605 | 612 |
| Tests and fixtures (`tests/nr3_enforcement.rs`, `tests/nr3_language_catalog.rs`, `tests/fixtures/nr3_allowlist.txt`, `tests/fixtures/nr3_m3/malay_words_extra.txt`) | 4 | 3027 | 103 |
| Governance docs (`stage-b-pr20-amendment-a20-1.md`, `reviews/malay-review-w19-1.md`, `reviews/pr20-nr2-m3-implementation.md`, `nr2-message-classification.json`) | 4 | 2050 | 1 |
| Dictionary (`dict/lang/ms.json`, `dict/lang/ms.review.json`) | 2 | 3 | 41 |

All 28 paths fall inside the A20-1.6 file scope.

## Size-exception rationale

The PR is above 500 changed lines and needs `size-exception`. The scope is cohesive and not architectural:

- The bulk is mechanical NR-3 M3 enforcement: a 1684-line classification record (203 site entries with per-file evidence), a 1418-line enforcement test, fixtures, and the A20-1 record.
- Source changes are one source cleanup: removing Malay and mixed-language text from 18 files, replaced by English developer text or removed comments. No control flow, public API, or `Diagnostic` shape changes.
- Splitting the cleanup from enforcement would leave either an unenforced rule or a failing test.
- A20-1.7 requires two review records above 1,000 changed lines. This document is the implementation review record. The independent review passes for this fresh candidate are not recorded here and remain owed before merge.

## Protected-path proof

`git diff --name-only 670983d -- <paths>` returned no files for each of the following protected-path groups in the current candidate:

- `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`
- `docs/architecture/` (including `current-authority.md` and `master-roadmap.md`)
- `.github/`, `scripts/`
- `src/span.rs`, `src/messages.rs`, `src/codegen.rs`, `src/hir.rs`, `src/lexer.rs`, `src/parser.rs`, `src/main.rs`, `src/layout.rs`, `src/ffi.rs`, `src/semantic/registry.rs`
- `dict/messages.json`, `dict/lang/en.json`
- `docs/governance/stage-b-known-lowering-gaps.json` (no class-R site)

HIR and `semantic_gate` Meaning Authority are unchanged. `src/semantic.rs` was edited within the authorized M3 cleanup scope: Malay/mixed-language comments were converted to English, and the `SemanticError` `#[error(...)]` strings were changed from bilingual Malay/English text to English-only text; no runtime control flow, API shape, or protected boundary changed.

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

## Repair: `GateRef::parse` call-site proof, lexical coverage, production-item scanning, scanner-scope repair, and review-state hardening (candidate code commits `e8b66b2`, `6ae48be`, `872ad53`, `0d4b860`, `ea2d60f`, `03af9f9`, `37f736e`, `431d058`, `7f41535`, `7bf37bc`; validated implementation/code head `7bf37bc`)

Findings from the latest external review, and the repair:

1. **Malay `Ketuk 1/2/3` in `src/semantic.rs`.** All 11 comment occurrences (3 section headings, 8 inline) now read as English (`Core Memory Model`, `Result Abstraction`, `File Handle ABI`, and the existing descriptive text). `ketuk` is added to `tests/fixtures/nr3_m3/malay_words_extra.txt`, so the M3 comment scan fails if it returns. `src/parser.rs` also contains `Ketuk` in comments; it is outside the A20-1.6 file scope and was not touched.
2. **Public `GateRef::parse` / `GateParseError` evidence.** The old check searched a 1500-character window after the call for any `Err(_)`, which an unrelated nearby `Err(_)` could satisfy, and only looked at `src/main.rs`. It is replaced in `tests/nr3_enforcement.rs`:
   - Inventory: every `.rs` file in the repository outside `target/` (and the test file itself) is scanned with comments stripped and whitespace squashed. Expected call sites are exactly `src/main.rs` (1) and `tests/capability_fabric.rs` (4). Any other direct call, `<GateRef>::parse`, `parse::<GateRef>`, `GateRef::{..}` import, `gate::*`/`tier2::*` glob, `GateRef`/`GateParseError`/`gate`/`tier2` rename (`as`), `type = GateRef` alias, `Self::parse(` call, or a `GateParseError` mention outside `gate.rs`/`mod.rs` fails.
   - `src/main.rs` (`catalog_rendered_error_discarded`): `check_validate_capabilities` brace-matches `validate_capabilities` and requires `GateRef` to appear once, as the sole scrutinee of a `match` followed directly by its block; exactly two arms, `Ok(<binding>)` and `Err(_)`; the `Err(_)` body is `errors.push(messages::render_pair("cli.capability_malformed", ..))`, and that key exists in `dict/messages.json`. Binding the error is rejected, so the library error text cannot be formatted.
   - `tests/capability_fabric.rs` (`test_target`): the file is a top-level integration-test target, no other source file names it, and each call sits in a `#[test]` function. Integration tests are not compiled into the `logicodex` binary and are not a CLI path. Their `unwrap()` calls would print the error only on a failing test run.
3. **Owner-level boundary (not an A20-1 blocker, stated openly).** `GateParseError` is public library API (`pub mod tier2` in `src/lib.rs`). A20-1 defines class U by `logicodex` CLI command paths, so a library consumer printing the error is outside this classification, and no in-repository call site shows it to a user. If the owner treats public library `Display` text as user-visible, that needs an A20-1 amendment, not a code guess. No runtime behavior was changed to resolve this.
4. **Mutation check (manual, not committed).** Changing `Err(_)` to `Err(_e)` in `src/main.rs` made `m3_class_i_files_are_proven_not_user_visible` fail with `error arm is Err(_e), expected Err(_)`; the change was reverted.

5. **Repair commit `e8b66b2`.** The enforcement test now uses a lossless syntax-aware lexer covering line/doc comments, nested block/doc comments, normal/raw/byte/raw-byte/C strings, and char literals. The inventory rejects `Self::parse`, qualified/indirect paths, aliases, type aliases, glob/braced imports, `?` propagation, non-allowed `GateRef` impls, and unrelated `GateParseError` mentions. Message-site scanning retains single-word output literals through output-marker detection, and language scanning covers every literal/comment form. `format_error` tests assert both tuple slots contain the same English text. `dict/lang/ms.review.json` is required to be exactly `REVIEWED` with `pending: []`.

Tests added or hardened: `gate_parse_call_sites_are_enumerated_and_structurally_proven`, `gate_parse_checkers_reject_aliases_extra_sites_and_unrelated_err_windows`, `lexer_handles_every_comment_and_string_form`, `language_scan_sees_malay_in_every_comment_form`, and the strict review-state assertions.

Unchanged: Rust runtime control flow, `src/main.rs`, `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `docs/architecture/`, class totals (203 I, 0 U, 0 R).

6. **Production scanner repair.** `production_code()` in both NR-3 integration tests now masks comments and string literals, structurally removes each `#[cfg(test)]` item with balanced delimiters, skips attached attributes, and continues scanning later production items. Whitespace variants such as `#[ cfg ( test ) ]` are covered. Regression tests prove production message and Malay content after test modules is retained while test-only content is removed.

7. **Fail-closed scanner consolidation and scope repair.** The shared lossless lexer is now inline in the authorized `tests/nr3_enforcement.rs` path and is mechanically reused by `tests/nr3_language_catalog.rs`; the unauthorized `tests/nr3_scan.rs` path was removed. It handles nested block comments, normal/raw/byte/raw-byte/C/raw-C strings, char and byte-char literals, and rejects malformed or unterminated string forms instead of classifying them as `Kind::Str`; helper failures propagate as test failure. Output/error site matching is token-like across whitespace/newlines (`println !`, `write !`, `#[error (`), while Tier2 evidence resolves module declarations, `self::` paths, aliases/braced imports, and formatted `#[path]` literals. Negative tests cover all six cited string forms plus empty, unterminated, invalid-escape, multi-scalar, and byte-character forms; valid Rust lifetimes, labels, escaped chars, and byte chars remain accepted. The current scanner-scope repair also masks comments and strings, removes each balanced `#[cfg(test)]` item and attached attributes, and continues scanning later production items, including whitespace variants such as `#[ cfg ( test ) ]`; regression tests prove production content after test modules remains covered while test-only content is excluded. No production runtime/API or protected file changed.

8. **Escape and lifetime repair (`431d058`).** The authorized shared scanner now validates escapes in normal, byte, and C strings instead of skipping every escaped character. Unsupported escapes, incomplete `\\x`/`\\u{...}` forms, invalid Unicode scalar values, byte-string Unicode escapes, and C-string NUL escapes fail closed; raw forms remain raw, and valid line-continuation escapes remain accepted. Expression-position alphanumeric character forms such as `let x = 'a` are rejected unless conservative punctuation, lifetime-bound, or label/break/continue context proves a Rust lifetime or label. Regression coverage includes invalid `\\q`, trailing escapes, malformed C/byte strings, `let x = 'a`, and preserved valid lifetimes, labels, escaped chars, and byte chars. No production runtime/API or protected file changed.

9. **Validated escape-domain repair (`aafb7e7`).** Normal strings and ordinary character literals now reject `\\xNN` values above ASCII, while byte and C forms retain their valid byte escape behavior. Character `\\u{...}` escapes now require 1–6 hexadecimal digits and a Unicode scalar value, excluding values above `0x10FFFF` and UTF-16 surrogates. Regression tests cover `"\\xFF"`, `'\\xFF'`, `\\u{110000}`, `\\u{D800}`, excessive digits, valid byte/C forms, and fail-closed helper behavior.

10. **Byte-string body repair (`17e91f0`).** The shared scanner now rejects non-ASCII body characters for both ordinary byte strings (`b"…"`) and raw byte strings (`br"…"`), while retaining valid byte escapes and ASCII raw bodies. The negative cases `b"é"` and `br"é"` assert both direct lexical rejection and fail-closed `production_code_source` behavior. No production runtime/API or protected file changed.
11. **Final bypass repair (`7f41535`).** Language matching decodes valid `\\xNN` and `\\u{...}` bodies before word matching; output markers are recognized across comments; every identifier in braced Tier2 imports must resolve (aliases remain valid); and direct NUL characters in normal/raw C strings are rejected. Regression tests cover each bypass and preserve valid behavior. No production runtime/API or protected file changed.

## Known limitation
Class-I status rests on evidence-backed non-visibility (file unreachable, or reachable with message text proven discarded), not on a type-level guarantee. Each file's `evidence` checks are re-run mechanically by `m3_class_i_files_are_proven_not_user_visible`. A future CLI path that reaches or prints from an M3 file without tripping those checks would show unclassified English text. This is an accepted PR-20 limitation. PR-21 structured diagnostic fields should reduce it.

## Validation (validated implementation/code `7bf37bc`; exact candidate/review-record head `HEAD`)

| Command | Result |
|---|---|
| `cargo test --locked --test nr3_enforcement -- --nocapture` | 34 passed, 0 failed |
| `cargo test --locked --test nr3_language_catalog -- --nocapture` | 57 passed, 0 failed (includes the mechanically included authorized scanner support module) |
| `cargo fmt --all -- --check` | exit 0 |
| `git diff --check` | exit 0 |
| `cargo test --locked` | exit 0; all test binaries and doc-tests passed |
| `make quick` | `quick_integrity=PASS` |
| `make integrity` | `full_integrity=PASS`, `enumerated_test_entries=1180` |

The focused enforcement run includes the shared lossless scanner, every cited literal and whitespace form, structural production scanning after `cfg(test)` modules, Tier2 module/import/path variants, and fail-closed malformed string and character syntax cases. The full integrity run also passed clippy, release build, full cargo tests, semantic-authority, contract, stdlib, CPB runway, freestanding, and validator gates.
