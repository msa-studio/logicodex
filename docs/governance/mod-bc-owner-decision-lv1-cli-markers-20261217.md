# Owner decision — MOD-LV1: deferred CLI markers, identifiers, and benches README

**Decision ID:** `OD-MOD-BC-LV1-CLI-MARKERS-01`
**Date:** 2026-12-17
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-LV1 deferred CLI marker allow-list"
**Base checked:** `origin/main` = `ceb75f8f7b953e4c7720367370cf4c6f56cb0bc3` (MOD-01b merged)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-lv1-cli-markers-20261217.md`, in the MOD-LV1 PR.

---

## 1. Decision

**ACCEPT the logical-marker interpretation, narrowed as below.** MOD-LV1 must not change CLI behaviour; MOD-LV2 removes the CLI surface. So every occurrence that the CLI needs to behave and print exactly as today stays in MOD-LV1. But only **string literals the CLI shows or accepts** may stay. **Code identifiers are renamed in MOD-LV1**, because renaming them changes no observable output.

## 2. What may stay until MOD-LV2 (exact allow-list)

| # | File | Occurrence | Why it stays |
|---|---|---|---|
| 1 | `src/main.rs` | `default_value = "v1.30"` on the `compile` and `check` `--pipeline` arguments (2 lines) | CLI default value |
| 2 | `src/main.rs` | the `help = "Compatibility selector: v1.30 … v1.21 …"` text on the same two arguments (2 lines) | `--help` output |
| 3 | `src/main.rs` | `name = "v130-check"` and its `about = "… (legacy command name: v130-check)"` (2 lines) | subcommand name and help text |
| 4 | `src/parser.rs` | the two `FromStr` match arms with the string literals `"v1.30" \| "V130" \| "130"` and `"v1.21" \| "V121" \| "121"`, plus the comment line on the deprecated alias directly above the second arm (3 lines) | accepted `--pipeline` spellings |
| 5 | `tests/fixtures/nr3_m2/render_pins.json` | the exact pinned render entry for `parser.unrecognized_pipeline` | diagnostic identity fixture, retired in MOD-LV2 |
| 6 | tests that drive the CLI with these spellings | only string literals passed to the binary (for example `"--pipeline"`, `"v1.21"`, `"v130-check"`), if such tests exist | they test today's CLI; MOD-LV2 updates them |

Nothing else with a release-tagged name may remain in `src/`, `tests/`, `benches/` or `fuzz/` after MOD-LV1.

## 3. What MOD-LV1 renames anyway

| Today | MOD-LV1 | Check |
|---|---|---|
| enum variant `Commands::V130Check` and its match arm | `Commands::SelfCheck` | `#[command(name = "v130-check", hide = true, about = …)]` stays exactly as it is, so the subcommand name, visibility and help text are unchanged |
| `v130_check(…)` | `self_check(…)` | — |
| `CompilerPipeline::V130` in the `FromStr` arms and in `main.rs` line 495 | `CompilerPipeline::Hir` | per work order D-MOD-8 |
| `compile_v130_pipeline`, `v130_validate_file`, `format_v130_*`, `run_v130_subsystem_self_check`, codegen `*_v130_*` | as in the work order rename map | — |

If clap derives anything visible from the variant name despite the explicit `name`, `verify` will show a help-lane diff: then keep `V130Check` in MOD-LV1, add it as allow-list row 7, and report it in the PR body. Do not change help text to compensate.

## 4. How the allow-list is implemented in the hygiene gate

- **Exact occurrences, not categories.** Implement it like `TOOLCHAIN_HISTORICAL_EXCEPTIONS`: a mapping from file path to the exact lines allowed, each line matched byte for byte, each expected **exactly once**. No regex, no per-file or per-directory exemption.
- Name the mapping so its purpose is plain, for example `RELEASE_NAME_DEFERRED_TO_MOD_LV2`, with the comment `# OD-MOD-BC-LV1-CLI-MARKERS-01: removed by MOD-LV2; every entry must be deleted there.`
- The existing stale-exception rule must cover it: if an allowed line disappears, the gate fails until its entry is removed. This forces MOD-LV2 to delete every entry.
- Keep the three required markers of the old gate only as far as the work order says (replace `CompilerPipeline::V130` with `CompilerPipeline::Hir`; the two CLI markers go in MOD-LV2).
- PR body lists every allow-list entry with file and line number, and the total count.

## 5. `benches/README.md`

`scripts/validators/tier_c_stress/validate_v145_benchmarks.py` does not exist, and no workflow runs `benches/harness` on a schedule. Correct the README to what the repository does:

- Step 3 of "Adding a New Benchmark": delete it (there is no Tier C benchmark validator). Renumber the remaining steps.
- "CI Integration": replace with: benchmarks are not run by CI; run them with `make bench` (quick) or `make bench-full`, and compare with `benches/harness/compare_baseline.py`.
- Do not invent a validator file name.

## 6. One more release-tagged name in scope: `validate_v144_freestanding.py`

`scripts/validators/tier_c_stress/validate_v144_freestanding.py` is active: `.github/workflows/ci.yml` runs it (line 303) and checks its name (line 53), and `scripts/dev/verify_full_integrity.sh` calls it (line 163). Rename it in MOD-LV1, in its own commit:

- `git mv` to `scripts/validators/tier_c_stress/validate_freestanding.py`;
- update exactly those three references;
- no content change in the script, unless it prints its own old file name, in which case change only that text.

Accept: the CI "freestanding" job and `make integrity` pass with the new name. If any other caller exists, update it in the same commit and list it.

## 7. Before you commit

The 60 uncommitted paths are fine to keep. Then:

1. Split into the commits the work order and owner response require (row groups of the rename map, harness-proof commit under rule 2.3 of `OD-MOD-BC-MOD-01B-01` with the harness-lock update, hygiene-gate commit, freeze-exception record in `compiler-api-freeze.md`, the validator rename of section 6, the README fix of section 5, and this decision file).
2. With a clean tree, run `bash scripts/dev/mod_bc_baseline.sh verify`: PASS, `records.jsonl` byte-identical. Any help-lane diff is a stop.
3. `make quick`, then `make integrity`: PASS.
4. Paste the release-name inventory command and its output; the only hits outside the keep-list must be the section 2 allow-list.

## 8. Stop if

- `verify` shows any record difference.
- An allow-list entry would need to be a pattern rather than an exact line.
- A release-tagged occurrence remains that is neither in section 2 nor in the keep-list of work order section 3.4.

**Owner:** msa-studio — ACCEPT — 2026-12-17.
