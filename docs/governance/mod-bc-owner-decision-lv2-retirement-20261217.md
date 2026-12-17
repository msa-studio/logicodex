# Owner decision — MOD-LV2: catalog-key retirement scope and build approval

**Decision ID:** `OD-MOD-BC-LV2-RETIREMENT-01`
**Date:** 2026-12-17
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-LV2 owner question (2026-12-17)"
**Base checked:** `origin/main` = `606fc91` (MOD-LV1, PR #200)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-lv2-retirement-20261217.md`, in the MOD-LV2 PR.

---

## 1. Running cargo and make — approved

The owner approves running, in the MOD-LV2 worktree only: `cargo build`, `cargo fmt --all`, `cargo clippy`, `cargo test` (focused or full), `make quick`, `make integrity`, `bash scripts/dev/mod_bc_baseline.sh verify`, and the capture commands of the re-record in section 5. The "requires approval" prompt is the session's command approval; re-issue the commands and the owner will approve them. Do not change approval settings yourself. Nothing is pushed until section 7 is complete.

## 2. Retirement scope — yes, all of these files

Retiring `parser.unrecognized_pipeline` is authorised in every file below. "Retire" follows the existing model of the nine PR-26b-2 keys: the key **stays** in the frozen catalog and in both language files, its class becomes `retired`, and it is recorded in `retired_catalog_keys`. It is not deleted.

| # | File | Change |
|---|---|---|
| 1 | `src/parser.rs` | `impl FromStr for CompilerPipeline` deleted (done) |
| 2 | `dict/messages.json` | `messages["parser.unrecognized_pipeline"].class`: `"U"` → `"retired"`. Keep `en`, `params` and the text unchanged. |
| 3 | `dict/lang/ms.json` | No change. The Malay text stays; retired keys must still render bilingual (`ms` ≠ `en`). |
| 4 | `docs/governance/stage-b-diagnostic-identities.json` | Keep the key in `catalog.keys` (line 544) and `key_count` unchanged. Append to `retired_catalog_keys`: `{"key": "parser.unrecognized_pipeline", "superseded_by": null, "retired_by": "MOD-LV2", "reason": "CLI --pipeline selector removed with impl FromStr for CompilerPipeline (OD-MOD-BC-A-MOD-1 D-MOD-8); one compiler engine, no user-facing successor."}` |
| 5 | `docs/governance/nr2-message-classification.json` | Section 3 |
| 6 | `tests/fixtures/nr3_m2/render_pins.json` | Delete the `parser.unrecognized_pipeline` pin (lines 263–270). The key has no production site any more, and its English text contains a release name the hygiene gate forbids in `tests/`. The table keeps ≥ 30 pins, as `nr3_language_catalog.rs` requires. |
| 7 | `tests/diag_identity_freeze.rs`, `tests/nr3_language_catalog.rs` | Section 4 — minimal edits only |

## 3. `nr2-message-classification.json` — how to update it

There is no generator for this file; it is maintained by hand and checked by `tests/nr3_enforcement.rs` (`every_classification_anchor_resolves_and_is_consistent`, which resolves every anchor by parsing the source and compares it with the legacy `line`).

1. Delete the one entry in `sites` whose `key` is `parser.unrecognized_pipeline` (the entry around lines 6806–6819; `m3.sites` has none).
2. Update `counts`: `total` 509 → 508, `U` 100 → 99, `per_file["src/parser.rs"].U` 5 → 4.
3. Update the legacy `line` of every remaining top-level `sites` entry in `src/parser.rs` and `src/main.rs` whose line moved. Do not edit any `anchor`. Compute the new lines mechanically: write a one-off script (not committed) that, for each such entry, finds the line its anchor resolves to by the rule in `anchor_scheme` (innermost enclosing `fn`, `ordinal`-th string literal equal to `key`), or run the test and take the expected values from its failure messages. Paste the old → new line table in the PR body.
4. If any anchor no longer resolves (not just a moved line), stop: that means a message site changed, which LV2 does not authorise.
5. If `nr3_language_catalog.rs` reads the legacy lines, the same updated values satisfy it.

## 4. Test edits allowed (and nothing more)

The two retirement tests hard-code the PR-26b-2 batch. Change only what the new record requires:

- `tests/diag_identity_freeze.rs` (`retired_catalog_keys_are_recorded_superseded_and_kept`): count `9` → `10`; accept `retired_by` in `{"PR-26b-2", "MOD-LV2"}`.
- `tests/nr3_language_catalog.rs` (`retired_keys_render_bilingual_are_recorded_and_never_listed_as_gaps`): count `9` → `10`; accept `retired_by` in `{"PR-26b-2", "MOD-LV2"}`; replace the blanket `id.starts_with("codegen.")` assertion with: `codegen.*` keys must have `retired_by == "PR-26b-2"`, and the only non-`codegen.` retired key allowed is `parser.unrecognized_pipeline` with `retired_by == "MOD-LV2"`. Update the comment "the nine former class-R codegen keys" accordingly.

Every other assertion stays as it is. If another test fails because of the retirement, stop and report it; do not edit it without a further decision.

## 5. Baseline: help lane and corpus re-pin

As the work order and owner response section 6 already approve:

1. Add a `sub:self-check` help row to `research/mod_bc/corpus-spec.json` (harness change under rule 2.3 of `OD-MOD-BC-MOD-01B-01`: own commit, harness-lock update).
2. Re-record in one commit `chore(mod-bc): re-record help lane and re-pin render pins for MOD-LV2`:
   - changed records allowed: `help` lane rows `sub:check` and `sub:compile` (`--pipeline` gone), the new `sub:self-check` row, and `top` only if it actually changes (the subcommand stays `hide = true`, so it should not);
   - `corpus.json`: the `render_pins.json` entry (support file, no record refers to it) and the spec-derived changes; `env.json` and `digest.json` follow;
   - every record of every other lane byte-identical — prove it with a per-lane diff script, two captures, as in `OD-MOD-BC-LV1-FINAL-GATES-01` section 2.1.
3. `verify` → PASS.

## 6. Other files in the LV2 scope

- `scripts/dev/verify_version_reference_hygiene.py` and its test: delete `RELEASE_NAME_DEFERRED_TO_MOD_LV2` entirely and the two CLI markers; the forbid rule then covers everything. The stale-exception check must pass with the mapping gone.
- `CHANGELOG.md`: add `### Breaking changes` under the unreleased section (create the heading; it does not exist yet), listing every removed spelling and its replacement, as work order section 3.3 says.
- `docs/architecture/compiler-api-freeze.md`: complete the exception section with the `FromStr` removal row (dated).
- `docs/examples/REFLEX_ENGINE_EXAMPLES.md`: line 25 `cargo run --quiet -- v130-check "$file"` → `self-check`; fix line 3 if it names the old command.
- `self-check` keeps `hide = true`; its `about` text says what it checks, without "legacy command name".
- **Leave as historical records** (do not edit): `docs/release/V130_MAIN_READINESS.md`, `docs/architecture/hir-decision.md`, everything under `docs/archive/`, and the governance files that quote the old names.

## 7. Validation and stop conditions

Before push: `cargo fmt --all` with no diff left; `make quick`; focused suites `diag_identity_freeze`, `nr3_language_catalog`, `nr3_enforcement`, `cpb3_api_freeze`, `architecture_fitness`, hygiene self-tests; `verify` PASS; `make integrity` PASS. Then fresh external review on the final HEAD; push and open the PR; do not merge. `size-exception` is granted on the same conditions as `OD-MOD-BC-LV1-FINAL-GATES-01` section 3.

Stop if:
- any classification anchor stops resolving;
- any test other than those in section 4 needs an edit;
- any record outside the allowed help rows changes;
- `cpb3_api_freeze.rs` fails (only the `FromStr` removal and the variant rename are excepted).

**Owner:** msa-studio — ACCEPT — 2026-12-17.
