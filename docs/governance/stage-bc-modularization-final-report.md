# MOD-BC Final Equivalence and Closure Report (MOD-14)

Status: Record for owner signature. Governing decision: `OD-MOD-BC-14-START-01` (2026-12-22). Closure record: `docs/governance/stage-bc-modularization-closure.json` (`owner_signature`: `PENDING`).

## 1. Final technical HEAD and governance candidate

Final technical/source HEAD (immutable): `3efb15ac6f64f0f87015a733d0b418ebdc898af9` (MOD-13, PR #227 merge). `governance_candidate_status`: later docs-only descendant; exact candidate SHA is established by the review packet and PR head readback after commit. MOD-14 changes are docs and records only. Raw equivalence and integrity logs were run on the last validated docs-only parent (`validation_run_head` `5c6ea677fa7d7da36b86076cefefebd39ddf38b1`); source and baseline state are unchanged from immutable technical HEAD `3efb15a`. `5c6ea67` is not the final technical head. Evidence was captured in scratch logs outside the repository; no source, test, baseline, script or workflow file changed.

Immutable-parent evidence note: `validation_parent_head`=`5c6ea677fa7d7da36b86076cefefebd39ddf38b1`. A later governance-only commit may follow, with no source, test, baseline or workflow bytes changed. `git diff --name-only validation_parent_head..HEAD` is governance-only for this repair (the two files `docs/governance/stage-bc-modularization-final-report.md` and `docs/governance/stage-bc-modularization-closure.json`); source, tests, baseline, scripts and workflows are unchanged; therefore the validation applies to the technical state.

Semantic-boundary evidence pointers: observed integrity gates `semantic_authority rc=0` and `architecture_control rc=0` (raw log `/home/msastudio/.hermes/cache/scratch/mod14-final-integrity-5c6ea67.log`); repository records `docs/architecture/current-authority.md` and `docs/architecture/module-map.md`; and this report's authority section, "## 7. LMAMS 9.3 checklist per PR" (rules 2 single semantic authority, 3 one canonical HIR).

CI workflow run 50902659519 was executed on the technical source base `3efb15ac6f64f0f87015a733d0b418ebdc898af9` and is inherited by the later docs-only governance candidate. Status completed, conclusion success. Six jobs, all successful: Check (fmt + clippy + build); Test (full suite); Fuzz smoke (V1); Release build + contract cases; Freestanding x86_64 QEMU boot; Size report (advisory).

## 2. Equivalence (`mod_bc_baseline.sh verify`, twice; `validation_run_head` `5c6ea67`, source unchanged from technical HEAD `3efb15a`)

| Run | LLVM | Result |
|---|---|---|
| 1 | 23.1.7 | PASS: records.jsonl x2 identical to baseline; state unchanged (rc=0) |
| 2 | 23.1.7 | PASS: records.jsonl x2 identical to baseline; state unchanged (rc=0) |

Provenance: both runs are bound to `validation_run_head` `5c6ea677fa7d7da36b86076cefefebd39ddf38b1` (last validated docs-only parent; source unchanged from technical HEAD `3efb15a`) by raw log `/home/msastudio/.hermes/cache/scratch/mod14-final-equivalence-5c6ea67.log`, whose decisive markers are `VERIFY_RUN_2_RC=0` and `MOD14_FINAL_EQUIVALENCE=PASS`. Complete raw log contents, verbatim:

```text
=== VERIFY_RUN_1 ===
llvm=23.1.7
verify PASS: records.jsonl x2 identical to baseline; state unchanged
VERIFY_RUN_1_RC=0
=== VERIFY_RUN_2 ===
llvm=23.1.7
verify PASS: records.jsonl x2 identical to baseline; state unchanged
VERIFY_RUN_2_RC=0
MOD14_FINAL_EQUIVALENCE=PASS
```

Aggregate marker: `MOD14_FINAL_EQUIVALENCE=PASS`. Baseline record digest: `d8694a2ea4399b53a43afa6556eb115a0dbcfdeca3bba4986fb2ecd2478a4ec0` (`research/mod_bc/baseline/digest.json`).

## 3. Full integrity (`make integrity`)

Provenance: the run is bound to `validation_run_head` `5c6ea677fa7d7da36b86076cefefebd39ddf38b1` (last validated docs-only parent; source unchanged from technical HEAD `3efb15a`) by raw log `/home/msastudio/.hermes/cache/scratch/mod14-final-integrity-5c6ea67.log`, whose decisive markers are `enumerated_test_entries=1359`, `full_integrity=PASS` and `MOD14_FINAL_INTEGRITY_RC=0`. Aggregate lines from `summary.log` (every gate `rc=0`, `failures.list` empty):

```
diff_check                       rc=0
architecture_control             rc=0
authority_docs_self_test         rc=0
authority_docs                   rc=0
version_reference_hygiene_self_test rc=0
version_reference_hygiene        rc=0
code_lifecycle_self_test         rc=0
code_lifecycle                   rc=0
cargo_fmt                        rc=0
cargo_clippy                     rc=0
test_inventory                   rc=0
full_cargo_test                  rc=0
semantic_authority               rc=0
contract_metadata                rc=0
contract_hashes                  rc=0
contract_cases                   rc=0
stdlib_stage0                    rc=0
cpb_runway                       rc=0
freestanding_boot_evidence       rc=0
freestanding_boot_e2e            rc=0
freestanding_validator           rc=0
enumerated_test_entries=1359
full_integrity=PASS
MOD14_FINAL_INTEGRITY_RC=0
```

`enumerated_test_entries=1359`.

## 4. Test inventory (source-level, whole MOD-BC range `d5e54dd`..`3efb15a`)

| Check | Result |
|---|---|
| `#[test]` functions (`src/`, `tests/`, `benches/`, `fuzz/`), signed owner inventory | 1284 -> 1323 (+39) |
| Test files deleted under `tests/` | none |
| Test names absent at final HEAD | 14, all reconciled |
| Ignored tests | 3 -> 5 (signed owner inventory); final-head `--list --ignored` evidence in §12 |

Source of the inventory figures: signed owner decision `OD-MOD-BC-14-START-01` §1. The enumerated 1359 above is the `make integrity` entry count and is a different measure.

**14 reconciled names**

| Count | Disposition |
|---|---|
| 13 | Moved with dormant modules to `research/quarantine/os/` (`source_provider.rs`: 5; `interrupts.rs`: 8) under the MOD-03 quarantine decision. Kept, not deleted. |
| 1 | Renamed in MOD-LV1 (#200): `plain_hir_codegen_entry_point_fails_closed` -> `plain_hir_codegen_has_no_entry_point_and_fails_closed` (adds `compile_lowered` entry-point assertions). |

**Ignored 3 -> 5.** The two new ones, `update_allowed_edges` (`tests/architecture_fitness.rs`) and `mod_bc_capture` (equivalence harness), are manual harness switches run by environment variable, not disabled checks.

## 5. MOD-BC pull requests (#196-#227, 32 PRs)

Merge SHA and date are from the PR manifest. Decision IDs are those observed in each PR body.

| PR | Title | Merge SHA | Merged (UTC date) | Decision IDs (PR body) |
|---|---|---|---|---|
| #196 | docs(mod-bc): record MOD-00 readiness audit | `d5e54ddc13197899c8f5d3f59571ba29d7f8ae48` | 2026-12-16 | `OD-00`, `OD-1` |
| #197 | feat(mod-bc): add MOD-01 equivalence harness | `cc00e4b24e7f1db5ee3d73586b90c99d33cbd936` | 2026-12-16 | `OD-01` |
| #198 | docs(mod-00b): record governance correction and hygiene exception | `993420fbe8a98bedcef7d73c7a15f2f34d4a3a99` | 2026-12-16 | `OD-00b`, `OD-BC` |
| #199 | fix(mod-bc): repair equivalence verify contract | `ceb75f8f7b953e4c7720367370cf4c6f56cb0bc3` | 2026-12-16 | `OD-BC`, `OD-MOD-BC-MOD-01B-01` |
| #200 | refactor(mod-lv1): remove legacy release names and lock final gates | `606fc91f1d6386b06a053b46b59e4868b1ec3f34` | 2026-12-17 | `OD-8`, `OD-BC`, `OD-LV1`, `OD-MOD-BC-LV1-CLI-MARKERS-01`, `OD-MOD-BC-LV1-CORPUS-REPIN-01`, `OD-MOD-BC-LV1-FINAL-GATES-01`, `OD-MOD-BC-MOD-01B-01` |
| #201 | refactor(mod-lv2): remove legacy CLI release surface | `e26374402a0b99a08f66efff0f5a069f3996237c` | 2026-12-17 | `OD-BC`, `OD-LV1`, `OD-LV2`, `OD-MOD-BC-LV2-RETIREMENT-01` |
| #202 | refactor(mod-02a): adopt one library module graph | `32eae370e4f06d2c075a11eebcc19345e0fd7d4a` | 2026-12-17 | `OD-02a`, `OD-LV2`, `OD-MOD-BC-02A-LIFECYCLE-01`, `OD-MOD-BC-CLASSIFICATION-METADATA-01` |
| #203 | refactor(mod-02b): extract library driver and CLI boundary | `58b4f6411dbb936f0cfd3ce46b4962e82053d432` | 2026-12-17 | `OD-02b`, `OD-2`, `OD-BC`, `OD-MOD-BC-02B-CLAP-01`, `OD-MOD-BC-02B-REPOINTS-01`, `OD-MOD-BC-CLASSIFICATION-METADATA-01` |
| #204 | docs(lex-r1): place LEX-BC and NCL-BC in roadmap | `0b80e47ec9b320683efbea443683790dfb4840e0` | 2026-12-17 | `OD-03`, `OD-BC`, `OD-LEX-BC-01`, `OD-MOD-BC-LEX-ALIGN-01` |
| #205 | chore(mod-03): quarantine dormant net/os files and re-pin NR-3 corpus | `f4bc9dff3e86c790f427543bfcfe74f4bdab9088` | 2026-12-18 | `OD-03`, `OD-MOD-BC-03-ALLOWLIST-REPIN-01`, `OD-MOD-BC-03-QUARANTINE-01` |
| #206 | MOD-04: break module cycles and establish ABI/layout layers | `f031ab1e940c7723fdc55cf42e2ad753bbf0dc42` | 2026-12-18 | `OD-04`, `OD-MOD-BC-04-CYCLES-01` |
| #207 | MOD-05: stage contracts and single validated codegen path | `9eec080def9bcd00cec9ced6f6750c9530d006ee` | 2026-12-18 | `OD-05`, `OD-4`, `OD-MOD-BC-05-VALIDATED-HIR-01`, `OD-MOD-BC-05-VALIDATED-HIR-01-A1`, `OD-MOD-BC-A-MOD-1` |
| #208 | MOD-06: split lexer into cohesive submodules | `de083eeef74ac4b12db317ffa2c444d6ef43e9b3` | 2026-12-18 | `OD-06`, `OD-5`, `OD-MOD-BC-06-LEXER-01` |
| #209 | MOD-01c: verify impl-member and module extraction moves | `7312aa638557ada4f23e45fba3d8806f56f742f0` | 2026-12-18 | `OD-01c`, `OD-07`, `OD-MOD-BC-07-IMPL-SPLIT-01` |
| #210 | refactor(parser): split Parser implementation into modules | `dc9654d52d5df5c75dd5433b254bea8a74ed1bbb` | 2026-12-18 | `OD-MOD-BC-07-TESTS-INLINE-01` |
| #211 | MOD-01d: classify cfg(test) file modules as test code | `2d3a431abda8b6ebff7c387e95e4094741e0a4a5` | 2026-12-18 | `OD-01d`, `OD-BC` |
| #212 | MOD-08a: move HIR model and symbols into cohesive modules | `5f3c218e42831ff26318860ea26ee43690bb8a8d` | 2026-12-19 | `OD-08a`, `OD-08b`, `OD-MOD-BC-08A-BOUNDARIES-01`, `OD-MOD-BC-A-MOD-1` |
| #213 | MOD-01e: harden move-only verifier façade and range checks | `0413ffd2f303ccc0105e1fa14c9c5a96fa576673` | 2026-12-19 | `OD-01e` |
| #214 | tool(mod-01f): verify ancestor reach and module visibility | `3ce3c477b88e67ae74195dc5d41804bf395e0e50` | 2026-12-20 | `OD-MOD-BC-08B-REACH-01` |
| #215 | historical roadmap documentation PR (title redacted under MOD-14 §4) | `f6d01e9502596ea602522fe45e5cb21972759701` | 2026-12-20 | `OD-BC`; others redacted under MOD-14 §4 no-private-material rule |
| #216 | MOD-01g: allow cfg(test) private wiring imports | `a34f1edb9849e15055fb21368e23041d2df321dc` | 2026-12-20 | `OD-01g`, `OD-07`, `OD-08a`, `OD-08b`, `OD-MOD-BC-08B-FACADE-REACH-01` |
| #217 | MOD-08b: split HIR lowering and monomorphization | `d136fc9165b2e6c7851271862c2f1c0364ccbf74` | 2026-12-20 | `OD-01g`, `OD-08b`, `OD-BC-08B-RESET-01`, `OD-BC-08B-RESET-01-A1`, `OD-MOD-BC-08B-DIVIDERS-01`, `OD-MOD-BC-08B-DIVIDERS-02`, `OD-MOD-BC-08B-FACADE-REACH-01` |
| #218 | MOD-01h: seal semantic gate submodules | `917e4e695ed5740def8e34b7daac56ad6b410d06` | 2026-12-20 | `OD-01h`, `OD-09`, `OD-MOD-BC-09-LAYOUT-01` |
| #219 | MOD-09: split semantic gate into sealed modules | `a05203e38d3b7d771d2440bce0ba2c0ea173ea5f` | 2026-12-21 | `OD-01h`, `OD-09`, `OD-MOD-BC-09-LAYOUT-01`, `OD-MOD-BC-09-READERS-01` |
| #220 | MOD-10: split codegen into sealed child modules | `78d17dba88722a6dd16e1812a328b015f388e09f` | 2026-12-21 | `OD-10`, `OD-MOD-BC-10-FACADE-01`, `OD-MOD-BC-10-MANIFEST-01`, `OD-MOD-BC-10-METADATA-01`, `OD-MOD-BC-10-PREP-01` |
| #221 | MOD-11: split codegen II into sealed child modules | `b02f55f50ba85a6f1f392a16b9cb4347f50fa197` | 2026-12-21 | `OD-11`, `OD-2`, `OD-MOD-BC-11-MANIFEST-01`, `OD-MOD-BC-11-RUN-01` |
| #222 | MOD-12: extract target policy and Linux emitters | `b7fdac49d93ce180eca15a6eee6ee0fd19d56c5b` | 2026-12-21 | `OD-12`, `OD-13`, `OD-MOD-BC-12-EDP-01`, `OD-MOD-BC-12-EDP-REPAIR-01`, `OD-MOD-BC-12-TARGET-01` |
| #223 | MOD-D1: decompose parser primary by expression kind | `534c91da99fc7737b6054a043ed5e5fe146d0c1e` | 2026-12-21 | `OD-12`, `OD-D1` |
| #224 | MOD-D2: decompose hir lower_expr by expression kind | `621dff497dc6a50acb70d149d370a01fe707536f` | 2026-12-21 | `OD-13`, `OD-14`, `OD-6`, `OD-BC`, `OD-D1`, `OD-D2`, `OD-D3`, `OD-MOD-BC-D-CAP-01` |
| #225 | MOD-D3: decompose codegen emit_hir_expr by expression kind | `aeb3e09cd56f0f601e02791113c83fd4b3989890` | 2026-12-21 | `OD-D3` |
| #226 | MOD-13: record practical compile-time gate owner decision | `fe9907ce43c3f08997f3072262f9644ba4248e42` | 2026-12-21 | `OD-BC`, `OD-MOD-BC-PERF-PRACTICAL-01` |
| #227 | MOD-13: modularize compiler subsystems | `3efb15ac6f64f0f87015a733d0b418ebdc898af9` | 2026-12-21 | `OD-13`, `OD-BC` |

## 6. Performance versus MOD-01 baseline

Policy `OD-MOD-BC-PERF-PRACTICAL-01`; no re-pin. Baseline `research/mod_bc/baseline/perf.json` vs final HEAD run (`mod14-perf.json`). Same host (Xeon E5-1650, WSL2), rustc 1.100.0, LLVM 23.1.7, 5 samples per unit; values are median seconds with (min-max). Tolerance: absolute 0.25 s or relative 0.1.

| # | Unit | Baseline median | Final median | Delta (s) | Baseline range | Final range |
|---|---|---|---|---|---|---|
| 1 | `examples/00_sanity.ldx` | 0.01 | 0.01 | +0.00 | 0.01-0.01 | 0.01-0.01 |
| 2 | `examples/01b_arithmetic.ldx` | 0.01 | 0.01 | +0.00 | 0.01-0.02 | 0.01-0.01 |
| 3 | `examples/02a_if_then_else.ldx` | 0.01 | 0.01 | +0.00 | 0.01-0.01 | 0.01-0.01 |
| 4 | `examples/03a_functions.ldx` | 0.01 | 0.01 | +0.00 | 0.01-0.01 | 0.01-0.01 |
| 5 | `examples/04a_struct.ldx` | 0.01 | 0.01 | +0.00 | 0.01-0.02 | 0.01-0.01 |
| 6 | `examples/05_comprehensive.ldx` | 0.02 | 0.01 | -0.01 | 0.01-0.02 | 0.01-0.01 |
| 7 | `examples/freestanding/minimal.ldx` | 0.02 | 0.01 | -0.01 | 0.02-0.03 | 0.01-0.01 |
| 8 | `tests/fixtures/stage_b_integration/p02_text_fixed_arrays_struct_copy.ldx` | 0.02 | 0.01 | -0.01 | 0.01-0.02 | 0.01-0.01 |
| 9 | `tests/fixtures/stage_b_integration/p10_freestanding_option_numeric.ldx` | 0.02 | 0.01 | -0.01 | 0.02-0.02 | 0.01-0.01 |
| 10 | `tests/fixtures/v2/control_flow.ldx` | 0.02 | 0.01 | -0.01 | 0.02-0.02 | 0.01-0.01 |
| 11 | `tests/fixtures/v2/functions.ldx` | 0.02 | 0.01 | -0.01 | 0.01-0.04 | 0.01-0.01 |

All 11 unit deltas are within the 0.25 s absolute tolerance: **yes**. Unit compile times are at the timer resolution floor (0.01-0.04 s), so unit deltas are small in absolute terms.

| Build / artifact | Baseline | Final | Delta |
|---|---|---|---|
| Cold release build (s) | 77.18 | 49.96 | -27.22 (-35.3%) |
| Warm build (s) | 0.17 | 0.13 | -0.04 (-23.5%) |
| Invalidated incremental build (s) | 69.64 | 39.64 | -30.00 (-43.1%) |
| Release binary (bytes) | 109647776 | 109644192 | -3584 (-0.003%) |

Noise band: under `OD-MOD-BC-PERF-PRACTICAL-01`, a build/artifact noise band was not practical because the baseline perf JSON stores one build measurement per metric rather than repeated samples; no band is invented and the baseline is not repinned (`noise_band_status: NOT_PRACTICAL_FOR_BUILD_ARTIFACT`). The 11 corpus units carry five-sample medians with min/max, and the declared tolerance (0.25 s absolute, 10% relative, minimum 5 samples) is the available noise band. The pinned baseline is not changed.

## 7. LMAMS 9.3 checklist per PR

Rules are those of `docs/architecture/module-architecture-standard.md` §9.3 (1 cohesion, 2 single semantic authority, 3 one canonical HIR, 4 codegen no semantic policy, 5 dependency direction, 6 private by default, 7 stable public interface, 8 target code at the edge, 9 language data stays data, 10 no new crates/dyn, 11 refactoring discipline, 12 navigation map). Evidence pointer for every row: the PR merge SHA in §5, its listed decision IDs, and the raw per-PR changed-path log appended in §14. "n/a" = not applicable.

| PR | LMAMS 9.3 rules touched | Evidence pointer |
|---|---|---|
| #196 | 12 (docs only); others n/a | `d5e54ddc1319`; decisions in §5 |
| #197 | 11 (equivalence harness/verifier); others n/a | `cc00e4b24e7f`; decisions in §5 |
| #198 | 12 (docs only); others n/a | `993420fbe8a9`; decisions in §5 |
| #199 | 11 (equivalence harness/verifier); others n/a | `ceb75f8f7b95`; decisions in §5 |
| #200 | 11; 7 (frozen paths kept); others n/a | `606fc91f1d63`; decisions in §5 |
| #201 | 11; 7 (frozen paths kept); others n/a | `e26374402a0b`; decisions in §5 |
| #202 | 1, 5, 7, 11 | `32eae370e4f0`; decisions in §5 |
| #203 | 1, 5, 7, 11 | `58b4f6411dbb`; decisions in §5 |
| #204 | 12 (docs only); others n/a | `0b80e47ec9b3`; decisions in §5 |
| #205 | 11; 6 (dormant quarantine); others n/a | `f4bc9dff3e86`; decisions in §5 |
| #206 | 5, 11 | `f031ab1e940c`; decisions in §5 |
| #207 | 2, 3, 4, 5, 11 | `9eec080def9b`; decisions in §5 |
| #208 | 1, 9, 11 | `de083eeef74a`; decisions in §5 |
| #209 | 11 (equivalence harness/verifier); others n/a | `7312aa638557`; decisions in §5 |
| #210 | 1, 11 | `dc9654d52d5d`; decisions in §5 |
| #211 | 11 (equivalence harness/verifier); others n/a | `2d3a431abda8`; decisions in §5 |
| #212 | 1, 3, 5, 11 | `5f3c218e4283`; decisions in §5 |
| #213 | 11 (equivalence harness/verifier); others n/a | `0413ffd2f303`; decisions in §5 |
| #214 | 11 (equivalence harness/verifier); others n/a | `3ce3c477b88e`; decisions in §5 |
| #215 | 12 (docs only); others n/a | `f6d01e950259`; decisions in §5 |
| #216 | 11 (equivalence harness/verifier); others n/a | `a34f1edb9849`; decisions in §5 |
| #217 | 1, 3, 5, 11 | `d136fc9165b2`; decisions in §5 |
| #218 | 11 (equivalence harness/verifier); others n/a | `917e4e695ed5`; decisions in §5 |
| #219 | 1, 2, 5, 6, 11 | `a05203e38d3b`; decisions in §5 |
| #220 | 1, 4, 5, 6, 11 | `78d17dba8872`; decisions in §5 |
| #221 | 1, 4, 5, 6, 11 | `b02f55f50ba8`; decisions in §5 |
| #222 | 1, 4, 8, 11 | `b7fdac49d93c`; decisions in §5 |
| #223 | 1, 11 | `534c91da99fc`; decisions in §5 |
| #224 | 1, 11 | `621dff497dc6`; decisions in §5 |
| #225 | 1, 11 | `aeb3e09cd56f`; decisions in §5 |
| #226 | 12 (docs only); others n/a | `fe9907ce43c3`; decisions in §5 |
| #227 | 5, 6, 7, 12 | `3efb15ac6f64`; decisions in §5 |

### LMAMS evidence basis

The mapping is a reproducible decision procedure. For each PR, rules are derived from its observed changed-path classes in the raw `git show --name-status` log (§14) and the PR manifest (§5): docs/governance/module-map-only changes map to rule 12; harness/verifier/lifecycle/refactor changes map to 11; semantic/type/HIR/authority changes map to 1/2/3/5 as listed; codegen policy changes map to 4; target-specific changes map to 8; private/quarantine changes map to 6; frozen public paths map to 7; language-data catalog changes map to 9; no crate/dyn changes map to 10; otherwise n/a. No rule outside §9.3 is used.

The mapping is grounded in the exact PR manifest (§5) and the per-PR command `git show --format=fuller --name-status --no-renames <merge_commit>`, captured at `/home/msastudio/.hermes/cache/scratch/mod14-lmams-evidence-redacted.log` (full contents in §14; embedded evidence is redacted under the no-private-material rule). A rule is marked not applicable where no LMAMS-relevant path or decision applies to that PR.

### LMAMS per-PR substantiation matrix

| PR | Observed changed-path class | Applicable rules | Raw evidence anchor |
|---|---|---|---|
| #196 | docs/governance/module-map only | 12 | merge `d5e54ddc13197899c8f5d3f59571ba29d7f8ae48`; §14 `PR #196 merge=...` |
| #197 | harness/verifier/lifecycle/refactor | 11 (equivalence harness/verifier) | merge `cc00e4b24e7f1db5ee3d73586b90c99d33cbd936`; §14 `PR #197 merge=...` |
| #198 | docs/governance/module-map only | 12 | merge `993420fbe8a98bedcef7d73c7a15f2f34d4a3a99`; §14 `PR #198 merge=...` |
| #199 | harness/verifier/lifecycle/refactor | 11 (equivalence harness/verifier) | merge `ceb75f8f7b953e4c7720367370cf4c6f56cb0bc3`; §14 `PR #199 merge=...` |
| #200 | frozen public paths; harness/verifier/lifecycle/refactor | 11; 7 (frozen paths kept) | merge `606fc91f1d6386b06a053b46b59e4868b1ec3f34`; §14 `PR #200 merge=...` |
| #201 | frozen public paths; harness/verifier/lifecycle/refactor | 11; 7 (frozen paths kept) | merge `e26374402a0b99a08f66efff0f5a069f3996237c`; §14 `PR #201 merge=...` |
| #202 | semantic/type/HIR/authority; frozen public paths; harness/verifier/lifecycle/refactor | 1, 5, 7, 11 | merge `32eae370e4f06d2c075a11eebcc19345e0fd7d4a`; §14 `PR #202 merge=...` |
| #203 | semantic/type/HIR/authority; frozen public paths; harness/verifier/lifecycle/refactor | 1, 5, 7, 11 | merge `58b4f6411dbb936f0cfd3ce46b4962e82053d432`; §14 `PR #203 merge=...` |
| #204 | docs/governance/module-map only | 12 | merge `0b80e47ec9b320683efbea443683790dfb4840e0`; §14 `PR #204 merge=...` |
| #205 | private/quarantine; harness/verifier/lifecycle/refactor | 11; 6 (dormant quarantine) | merge `f4bc9dff3e86c790f427543bfcfe74f4bdab9088`; §14 `PR #205 merge=...` |
| #206 | semantic/type/HIR/authority; harness/verifier/lifecycle/refactor | 5, 11 | merge `f031ab1e940c7723fdc55cf42e2ad753bbf0dc42`; §14 `PR #206 merge=...` |
| #207 | semantic/type/HIR/authority; codegen policy; harness/verifier/lifecycle/refactor | 2, 3, 4, 5, 11 | merge `9eec080def9bcd00cec9ced6f6750c9530d006ee`; §14 `PR #207 merge=...` |
| #208 | semantic/type/HIR/authority; language-data catalog; harness/verifier/lifecycle/refactor | 1, 9, 11 | merge `de083eeef74ac4b12db317ffa2c444d6ef43e9b3`; §14 `PR #208 merge=...` |
| #209 | harness/verifier/lifecycle/refactor | 11 (equivalence harness/verifier) | merge `7312aa638557ada4f23e45fba3d8806f56f742f0`; §14 `PR #209 merge=...` |
| #210 | semantic/type/HIR/authority; harness/verifier/lifecycle/refactor | 1, 11 | merge `dc9654d52d5df5c75dd5433b254bea8a74ed1bbb`; §14 `PR #210 merge=...` |
| #211 | harness/verifier/lifecycle/refactor | 11 (equivalence harness/verifier) | merge `2d3a431abda8b6ebff7c387e95e4094741e0a4a5`; §14 `PR #211 merge=...` |
| #212 | semantic/type/HIR/authority; harness/verifier/lifecycle/refactor | 1, 3, 5, 11 | merge `5f3c218e42831ff26318860ea26ee43690bb8a8d`; §14 `PR #212 merge=...` |
| #213 | harness/verifier/lifecycle/refactor | 11 (equivalence harness/verifier) | merge `0413ffd2f303ccc0105e1fa14c9c5a96fa576673`; §14 `PR #213 merge=...` |
| #214 | harness/verifier/lifecycle/refactor | 11 (equivalence harness/verifier) | merge `3ce3c477b88e67ae74195dc5d41804bf395e0e50`; §14 `PR #214 merge=...` |
| #215 | docs/governance/module-map only | 12 | merge `f6d01e9502596ea602522fe45e5cb21972759701`; §14 `PR #215 merge=...` |
| #216 | harness/verifier/lifecycle/refactor | 11 (equivalence harness/verifier) | merge `a34f1edb9849e15055fb21368e23041d2df321dc`; §14 `PR #216 merge=...` |
| #217 | semantic/type/HIR/authority; harness/verifier/lifecycle/refactor | 1, 3, 5, 11 | merge `d136fc9165b2e6c7851271862c2f1c0364ccbf74`; §14 `PR #217 merge=...` |
| #218 | harness/verifier/lifecycle/refactor | 11 (equivalence harness/verifier) | merge `917e4e695ed5740def8e34b7daac56ad6b410d06`; §14 `PR #218 merge=...` |
| #219 | semantic/type/HIR/authority; private/quarantine; harness/verifier/lifecycle/refactor | 1, 2, 5, 6, 11 | merge `a05203e38d3b7d771d2440bce0ba2c0ea173ea5f`; §14 `PR #219 merge=...` |
| #220 | semantic/type/HIR/authority; codegen policy; private/quarantine; harness/verifier/lifecycle/refactor | 1, 4, 5, 6, 11 | merge `78d17dba88722a6dd16e1812a328b015f388e09f`; §14 `PR #220 merge=...` |
| #221 | semantic/type/HIR/authority; codegen policy; private/quarantine; harness/verifier/lifecycle/refactor | 1, 4, 5, 6, 11 | merge `b02f55f50ba85a6f1f392a16b9cb4347f50fa197`; §14 `PR #221 merge=...` |
| #222 | semantic/type/HIR/authority; codegen policy; target-specific; harness/verifier/lifecycle/refactor | 1, 4, 8, 11 | merge `b7fdac49d93ce180eca15a6eee6ee0fd19d56c5b`; §14 `PR #222 merge=...` |
| #223 | semantic/type/HIR/authority; harness/verifier/lifecycle/refactor | 1, 11 | merge `534c91da99fc7737b6054a043ed5e5fe146d0c1e`; §14 `PR #223 merge=...` |
| #224 | semantic/type/HIR/authority; harness/verifier/lifecycle/refactor | 1, 11 | merge `621dff497dc6a50acb70d149d370a01fe707536f`; §14 `PR #224 merge=...` |
| #225 | semantic/type/HIR/authority; harness/verifier/lifecycle/refactor | 1, 11 | merge `aeb3e09cd56f0f601e02791113c83fd4b3989890`; §14 `PR #225 merge=...` |
| #226 | docs/governance/module-map only | 12 | merge `fe9907ce43c3f08997f3072262f9644ba4248e42`; §14 `PR #226 merge=...` |
| #227 | semantic/type/HIR/authority; private/quarantine; frozen public paths; docs/governance | 5, 6, 7, 12 | merge `3efb15ac6f64f0f87015a733d0b418ebdc898af9`; §14 `PR #227 merge=...` |

## 8. LEX hotfix

LEX hotfix row: **none**. No `LEX-HF-<n>` was merged during MOD-BC.

## 9. Open items carried forward

| Item | Detail |
|---|---|
| Functions over 150 lines | 18, including `lower_expr_ast` (`src/hir/lowering/expressions.rs:726`, 159 lines). Source: MOD-13 size report (advisory). Largest: `impl Analyzer::expression` (`src/semantic.rs:706`, 401 lines). |
| Unlayered modules | 5: `os`, `tier2`, `semantic`, `contract_metadata`, `codegen_contract`. Only the edge ratchet applies. |
| Unused candidates (MOD-13 visibility pass) | 6: `hir::monomorphize` re-export, `validate_module_with_reporting`, `LlvmCompiler.variables`, `MemoryIntegrityPlan` fields, `PhysicalMemoryAccessPlan` fields, `Endian`. Kept at current visibility to avoid new warnings. |
| Stale remote `mod/*` branches | 30 remote `mod/*` heads observed. May be deleted after closure; no deletion is done by MOD-14. |

## 10. Owner signature

`owner_signature`: **PENDING**. Not filled by the implementation agent. The owner signs by merging, or by an owner commit that sets it. Two independent reviews are to be recorded in the PR body before the owner is asked to sign.

## 11. Post-MOD-14 sequencing

1. After merge, LEX-00 is finalized on the post-MOD-14 tree under `OD-LEX-BC-01`.
2. LEX-BC work starts only after its RFC is approved and `current-authority.md` names it as active. LEX-BC is not active.
3. NCL-BC follows LEX-BC; Stage C starts only after NCL-BC closes. The Stage C entry gate is unchanged.

## 12. Raw final make integrity wrapper output

Exact raw make integrity wrapper output bound to `validation_run_head` `5c6ea677fa7d7da36b86076cefefebd39ddf38b1`, verbatim from `/home/msastudio/.hermes/cache/scratch/mod14-final-integrity-5c6ea67.log`:

```text
---------->>> FULL INTEGRITY START
log_dir=/home/msastudio/.hermes/cache/scratch/mod14-final-integrity-5c6ea67-logs
gate_start=diff_check
gate_done=diff_check rc=0
diff_check                       rc=0
gate_start=architecture_control
gate_done=architecture_control rc=0
architecture_control             rc=0
gate_start=authority_docs_self_test
gate_done=authority_docs_self_test rc=0
authority_docs_self_test         rc=0
gate_start=authority_docs
gate_done=authority_docs rc=0
authority_docs                   rc=0
gate_start=version_reference_hygiene_self_test
gate_done=version_reference_hygiene_self_test rc=0
version_reference_hygiene_self_test rc=0
gate_start=version_reference_hygiene
gate_done=version_reference_hygiene rc=0
version_reference_hygiene        rc=0
gate_start=code_lifecycle_self_test
gate_done=code_lifecycle_self_test rc=0
code_lifecycle_self_test         rc=0
gate_start=code_lifecycle
gate_done=code_lifecycle rc=0
code_lifecycle                   rc=0
gate_start=cargo_fmt
gate_done=cargo_fmt rc=0
cargo_fmt                        rc=0
gate_start=cargo_clippy
gate_done=cargo_clippy rc=0
cargo_clippy                     rc=0
gate_start=test_inventory
gate_done=test_inventory rc=0
test_inventory                   rc=0
gate_start=full_cargo_test
gate_running=full_cargo_test elapsed=20s
gate_running=full_cargo_test elapsed=40s
gate_running=full_cargo_test elapsed=60s
gate_running=full_cargo_test elapsed=80s
gate_running=full_cargo_test elapsed=100s
gate_running=full_cargo_test elapsed=120s
gate_running=full_cargo_test elapsed=140s
gate_running=full_cargo_test elapsed=160s
gate_running=full_cargo_test elapsed=180s
gate_running=full_cargo_test elapsed=200s
gate_running=full_cargo_test elapsed=220s
gate_running=full_cargo_test elapsed=240s
gate_running=full_cargo_test elapsed=260s
gate_running=full_cargo_test elapsed=280s
gate_running=full_cargo_test elapsed=300s
gate_running=full_cargo_test elapsed=320s
gate_done=full_cargo_test rc=0
full_cargo_test                  rc=0
gate_start=semantic_authority
gate_done=semantic_authority rc=0
semantic_authority               rc=0
gate_start=contract_metadata
gate_done=contract_metadata rc=0
contract_metadata                rc=0
gate_start=contract_hashes
gate_done=contract_hashes rc=0
contract_hashes                  rc=0
gate_start=contract_cases
gate_running=contract_cases elapsed=20s
gate_running=contract_cases elapsed=40s
gate_running=contract_cases elapsed=60s
gate_done=contract_cases rc=0
contract_cases                   rc=0
gate_start=stdlib_stage0
gate_running=stdlib_stage0 elapsed=20s
gate_running=stdlib_stage0 elapsed=40s
gate_running=stdlib_stage0 elapsed=60s
gate_done=stdlib_stage0 rc=0
stdlib_stage0                    rc=0
gate_start=cpb_runway
gate_running=cpb_runway elapsed=20s
gate_running=cpb_runway elapsed=40s
gate_running=cpb_runway elapsed=60s
gate_done=cpb_runway rc=0
cpb_runway                       rc=0
gate_start=freestanding_boot_evidence
gate_done=freestanding_boot_evidence rc=0
freestanding_boot_evidence       rc=0
gate_start=freestanding_boot_e2e
gate_done=freestanding_boot_e2e rc=0
freestanding_boot_e2e            rc=0
gate_start=freestanding_validator
gate_done=freestanding_validator rc=0
freestanding_validator           rc=0
enumerated_test_entries=1359
---------->>> FULL INTEGRITY SUMMARY
diff_check                       rc=0
architecture_control             rc=0
authority_docs_self_test         rc=0
authority_docs                   rc=0
version_reference_hygiene_self_test rc=0
version_reference_hygiene        rc=0
code_lifecycle_self_test         rc=0
code_lifecycle                   rc=0
cargo_fmt                        rc=0
cargo_clippy                     rc=0
test_inventory                   rc=0
full_cargo_test                  rc=0
semantic_authority               rc=0
contract_metadata                rc=0
contract_hashes                  rc=0
contract_cases                   rc=0
stdlib_stage0                    rc=0
cpb_runway                       rc=0
freestanding_boot_evidence       rc=0
freestanding_boot_e2e            rc=0
freestanding_validator           rc=0
enumerated_test_entries=1359
full_integrity=PASS
---------->>> FULL INTEGRITY END
MOD14_FINAL_INTEGRITY_RC=0
```

### Final-head inventory re-run

Ignored-test inventory at `validation_run_head` `5c6ea677fa7d7da36b86076cefefebd39ddf38b1` (source unchanged from technical HEAD `3efb15a`), command `cargo test --all-targets -- --list --ignored` (log `/home/msastudio/.hermes/cache/scratch/mod14-ignored-list.log`): exactly five ignored tests: `update_allowed_edges`, `g10_bss_data_segment_init`, `g14_stack_pointer_initialized`, `g1_startup_code_exists`, `mod_bc_capture`. Status: PASS. This is the authoritative ignored-test inventory.

Non-authoritative source-token diagnostic: a literal `#[ignore]` grep over `src tests benches fuzz` is not an inventory (it misses ignore attributes with reasons and counts tokens in comments or strings) and is not used for any figure here.

The signed owner inventory remains the authoritative whole-range reconciliation (1284 -> 1323, +39; 14 names; ignored 3 -> 5). `enumerated_test_entries=1359` is the separate final integrity runner count.

## 13. Raw baseline-vs-final performance comparison

Raw baseline-vs-final performance comparison (verbatim from `/home/msastudio/.hermes/cache/scratch/mod14-perf-comparison.log`; baseline path `research/mod_bc/baseline/perf.json`):

```text
COMMAND: python3 baseline_vs_final_perf.py
BASELINE=research/mod_bc/baseline/perf.json
FINAL_CAPTURE=/home/msastudio/.hermes/cache/scratch/mod14-perf.json
cold_seconds: baseline=77.18 final=49.96 delta_pct=-35.27
warm_seconds: baseline=0.17 final=0.13 delta_pct=-23.53
invalidated_incremental_seconds: baseline=69.64 final=39.64 delta_pct=-43.08
release_binary_bytes: baseline=109647776 final=109644192 delta_pct=-0.0033
examples/00_sanity.ldx: baseline=0.01 final=0.01 baseline_range=0.01-0.01 final_range=0.01-0.01
examples/01b_arithmetic.ldx: baseline=0.01 final=0.01 baseline_range=0.01-0.02 final_range=0.01-0.01
examples/02a_if_then_else.ldx: baseline=0.01 final=0.01 baseline_range=0.01-0.01 final_range=0.01-0.01
examples/03a_functions.ldx: baseline=0.01 final=0.01 baseline_range=0.01-0.01 final_range=0.01-0.01
examples/04a_struct.ldx: baseline=0.01 final=0.01 baseline_range=0.01-0.02 final_range=0.01-0.01
examples/05_comprehensive.ldx: baseline=0.02 final=0.01 baseline_range=0.01-0.02 final_range=0.01-0.01
examples/freestanding/minimal.ldx: baseline=0.02 final=0.01 baseline_range=0.02-0.03 final_range=0.01-0.01
tests/fixtures/stage_b_integration/p02_text_fixed_arrays_struct_copy.ldx: baseline=0.02 final=0.01 baseline_range=0.01-0.02 final_range=0.01-0.01
tests/fixtures/stage_b_integration/p10_freestanding_option_numeric.ldx: baseline=0.02 final=0.01 baseline_range=0.02-0.02 final_range=0.01-0.01
tests/fixtures/v2/control_flow.ldx: baseline=0.02 final=0.01 baseline_range=0.02-0.02 final_range=0.01-0.01
tests/fixtures/v2/functions.ldx: baseline=0.02 final=0.01 baseline_range=0.01-0.04 final_range=0.01-0.01
COMPARISON_STATUS=PASS
```

## 14. Raw LMAMS per-PR changed-path evidence

Raw LMAMS per-PR changed-path evidence (from `/home/msastudio/.hermes/cache/scratch/mod14-lmams-evidence-redacted.log`; redacted under the no-private-material rule):

```text
COMMAND: git show --format=fuller --name-status --no-renames <merge_commit> for every PR manifest row

PR #196 merge=d5e54ddc13197899c8f5d3f59571ba29d7f8ae48
d5e54ddc13197899c8f5d3f59571ba29d7f8ae48
a10be6dcb9935e48179ae9b6817838ab1e788ef3
2026-12-16

A	docs/architecture/modularization-audit.md
A	docs/architecture/module-inventory.json
A	docs/governance/mod-bc-owner-amendment-a-mod-1.md
A	scripts/dev/mod_00_readiness.py

PR #197 merge=cc00e4b24e7f1db5ee3d73586b90c99d33cbd936
cc00e4b24e7f1db5ee3d73586b90c99d33cbd936
d5e54ddc13197899c8f5d3f59571ba29d7f8ae48
2026-12-16

A	research/mod_bc/allowed-edges.json
A	research/mod_bc/baseline/README.md
A	research/mod_bc/baseline/corpus.json
A	research/mod_bc/baseline/digest.json
A	research/mod_bc/baseline/env.json
A	research/mod_bc/baseline/perf.json
A	research/mod_bc/baseline/records.jsonl
A	research/mod_bc/corpus-spec.json
A	research/mod_bc/move-allowlist.json
A	scripts/dev/mod_bc_baseline.sh
A	scripts/dev/verify_move_only.py
A	tests/architecture_fitness.rs
A	tests/mod_bc_equivalence.rs
A	tests/support/mod_bc_capture.inc

PR #198 merge=993420fbe8a98bedcef7d73c7a15f2f34d4a3a99
993420fbe8a98bedcef7d73c7a15f2f34d4a3a99
cc00e4b24e7f1db5ee3d73586b90c99d33cbd936
2026-12-16

M	docs/architecture/modularization-audit.md
M	docs/governance/mod-bc-owner-amendment-a-mod-1.md
A	docs/governance/mod-bc-owner-decision-e6-delegation-20261216.md
A	docs/governance/mod-bc-work-order-a-mod-1.md
M	scripts/dev/version_reference_hygiene_runtime.py

PR #199 merge=ceb75f8f7b953e4c7720367370cf4c6f56cb0bc3
ceb75f8f7b953e4c7720367370cf4c6f56cb0bc3
993420fbe8a98bedcef7d73c7a15f2f34d4a3a99
2026-12-17

A	docs/governance/mod-bc-owner-decision-mod-01b-20261216.md
M	research/mod_bc/baseline/README.md
A	research/mod_bc/harness-lock.json
M	scripts/dev/mod_bc_baseline.sh

PR #200 merge=606fc91f1d6386b06a053b46b59e4868b1ec3f34
606fc91f1d6386b06a053b46b59e4868b1ec3f34
ceb75f8f7b953e4c7720367370cf4c6f56cb0bc3
2026-12-17

M	.github/workflows/ci.yml
M	benches/README.md
M	benches/criterion/micro/callable_lookup.rs
M	benches/criterion/micro/door_latency.rs
M	benches/criterion/micro/gate_latency.rs
M	benches/criterion/micro/hir_lower.rs
M	benches/criterion/micro/llvm_emit.rs
M	benches/criterion/micro/mempool_latency.rs
M	benches/harness/compare_baseline.py
M	benches/harness/run_all.sh
M	benches/reactor/echo_server.rs
M	benches/reactor/flood_client.rs
M	benches/reactor/throughput.sh
M	benches/security/fd_exhaustion.py
M	benches/security/malformed.py
M	benches/security/slowloris.py
M	benches/security/syn_flood.py
M	benches/stability/longrun.sh
M	benches/stability/rss_monitor.py
M	benches/stability/valgrind_check.sh
M	docs/architecture/compiler-api-freeze.md
M	docs/architecture/module-inventory.json
M	docs/architecture/stage-b-fuzzing.md
A	docs/governance/mod-bc-owner-decision-lv1-cli-markers-20261217.md
A	docs/governance/mod-bc-owner-decision-lv1-corpus-repin-20261217.md
A	docs/governance/mod-bc-owner-decision-lv1-final-gates-20261217.md
M	docs/governance/nr2-message-classification.json
M	fuzz/src/pipeline.rs
M	research/mod_bc/baseline/corpus.json
M	research/mod_bc/baseline/digest.json
M	research/mod_bc/baseline/env.json
M	research/mod_bc/baseline/records.jsonl
M	research/mod_bc/harness-lock.json
M	scripts/dev/test_version_reference_hygiene.py
M	scripts/dev/verify_full_integrity.sh
M	scripts/dev/verify_version_reference_hygiene.py
A	scripts/validators/tier_c_stress/validate_freestanding.py
D	scripts/validators/tier_c_stress/validate_v144_freestanding.py
M	src/codegen.rs
M	src/main.rs
M	src/module_loader.rs
M	src/net/connection.rs
M	src/net/mod.rs
M	src/os/startup.rs
M	src/parser.rs
M	src/semantic_gate.rs
M	src/tier2/capability_ir.rs
M	src/tier2/pass.rs
M	src/tier2/shard.rs
M	tests/architecture_fitness.rs
M	tests/capability_fabric.rs
M	tests/cpb2_assignment_return_compatibility.rs
M	tests/cpb2_callable_semantic_consumers.rs
M	tests/cpb2_diagnostic_boundary_matrix.rs
M	tests/diag_identity_freeze.rs
M	tests/diag_span_coverage.rs
M	tests/fixtures/stage_b_integration/README.md
M	tests/float_arithmetic.rs
A	tests/freestanding_gaps.rs
D	tests/freestanding_v144_gaps.rs
M	tests/generic_option_result.rs
M	tests/generics_core.rs
M	tests/mod_bc_equivalence.rs
M	tests/numeric_contextual_agreement.rs
M	tests/numeric_contextual_width.rs
M	tests/numeric_floats.rs
M	tests/p0_type_checking.rs
M	tests/semantic_authority_boundary.rs
M	tests/shard_topology.rs
M	tests/support/corpus.inc
M	tests/support/mod_bc_capture.inc
M	tests/v2_dictionary_identity.rs
M	tests/wasm_codegen.rs

PR #201 merge=e26374402a0b99a08f66efff0f5a069f3996237c
e26374402a0b99a08f66efff0f5a069f3996237c
606fc91f1d6386b06a053b46b59e4868b1ec3f34
2026-12-17

M	CHANGELOG.md
M	dict/messages.json
M	docs/architecture/compiler-api-freeze.md
M	docs/examples/REFLEX_ENGINE_EXAMPLES.md
A	docs/governance/mod-bc-owner-decision-lv2-retirement-20261217.md
M	docs/governance/nr2-message-classification.json
M	docs/governance/stage-b-diagnostic-identities.json
M	research/mod_bc/baseline/corpus.json
M	research/mod_bc/baseline/digest.json
M	research/mod_bc/baseline/env.json
M	research/mod_bc/baseline/records.jsonl
M	research/mod_bc/corpus-spec.json
M	research/mod_bc/harness-lock.json
M	scripts/dev/test_version_reference_hygiene.py
M	scripts/dev/verify_version_reference_hygiene.py
M	src/main.rs
M	src/parser.rs
M	tests/diag_identity_freeze.rs
M	tests/fixtures/nr3_m2/render_pins.json
M	tests/nr3_language_catalog.rs

PR #202 merge=32eae370e4f06d2c075a11eebcc19345e0fd7d4a
32eae370e4f06d2c075a11eebcc19345e0fd7d4a
e26374402a0b99a08f66efff0f5a069f3996237c
2026-12-17

M	docs/architecture/code-lifecycle-inventory.md
A	docs/governance/mod-bc-owner-decision-02a-lifecycle-20261217.md
A	docs/governance/mod-bc-owner-decision-classification-metadata-20261217.md
M	docs/governance/nr2-message-classification.json
M	src/main.rs

PR #203 merge=58b4f6411dbb936f0cfd3ce46b4962e82053d432
58b4f6411dbb936f0cfd3ce46b4962e82053d432
32eae370e4f06d2c075a11eebcc19345e0fd7d4a
2026-12-18

A	docs/governance/mod-bc-owner-decision-02b-clap-20261217.md
A	docs/governance/mod-bc-owner-decision-02b-repoints-20261217.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/allowed-edges.json
M	research/mod_bc/baseline/corpus.json
M	research/mod_bc/baseline/digest.json
M	research/mod_bc/baseline/env.json
M	research/mod_bc/harness-lock.json
M	research/mod_bc/move-allowlist.json
A	src/cli/mod.rs
A	src/driver.rs
A	src/driver/render.rs
M	src/lib.rs
M	src/main.rs
M	src/semantic_gate.rs
M	tests/architecture_fitness.rs
M	tests/diag_structured_fields.rs
M	tests/fixtures/stage_b_integration/README.md
M	tests/mod_bc_equivalence.rs
M	tests/nr3_enforcement.rs
M	tests/nr3_language_catalog.rs
M	tests/semantic_authority_boundary.rs
M	tests/support/mod_bc_capture.inc

PR #204 merge=0b80e47ec9b320683efbea443683790dfb4840e0
0b80e47ec9b320683efbea443683790dfb4840e0
58b4f6411dbb936f0cfd3ce46b4962e82053d432
2026-12-18

M	CHANGELOG.md
M	docs/architecture/current-authority.md
A	docs/architecture/master-roadmap-addendum-02.md
M	docs/architecture/master-roadmap-adoption-report.md
M	docs/architecture/master-roadmap.md
A	docs/governance/lex-bc-owner-directive-01.md

PR #205 merge=f4bc9dff3e86c790f427543bfcfe74f4bdab9088
f4bc9dff3e86c790f427543bfcfe74f4bdab9088
0b80e47ec9b320683efbea443683790dfb4840e0
2026-12-18

M	.github/CODEOWNERS
M	CHANGELOG.md
M	README.md
M	docs/architecture/code-lifecycle-inventory.md
A	docs/governance/mod-bc-owner-decision-03-allowlist-repin-20261218.md
A	docs/governance/mod-bc-owner-decision-03-quarantine-20261218.md
A	docs/governance/mod-bc-owner-decision-lex-align-20261218.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/baseline/corpus.json
M	research/mod_bc/baseline/digest.json
M	research/mod_bc/baseline/env.json
M	research/mod_bc/move-allowlist.json
A	research/quarantine/README.md
A	research/quarantine/net/affinity.rs
A	research/quarantine/net/connection.rs
A	research/quarantine/net/event.rs
A	research/quarantine/net/host_reactor.rs
A	research/quarantine/net/mod.rs
A	research/quarantine/net/nr2-m3-sites.json
A	research/quarantine/net/policy.rs
A	research/quarantine/net/reactor.rs
A	research/quarantine/net/service.rs
A	research/quarantine/net/shard_local_pool.rs
A	research/quarantine/net/sharded_reactor.rs
A	research/quarantine/os/interrupts.rs
A	research/quarantine/os/source_provider.rs
M	scripts/dev/test_version_reference_hygiene.py
M	scripts/dev/verify_move_only.py
M	scripts/dev/version_reference_hygiene_runtime.py
M	scripts/validators/tier_c_stress/validate_freestanding.py
D	src/net/affinity.rs
D	src/net/connection.rs
D	src/net/event.rs
D	src/net/host_reactor.rs
D	src/net/mod.rs
D	src/net/policy.rs
D	src/net/reactor.rs
D	src/net/service.rs
D	src/net/shard_local_pool.rs
D	src/net/sharded_reactor.rs
D	src/os/interrupts.rs
D	src/os/source_provider.rs
M	tests/fixtures/nr3_allowlist.txt
M	tests/freestanding_gaps.rs
M	tests/nr3_enforcement.rs

PR #206 merge=f031ab1e940c7723fdc55cf42e2ad753bbf0dc42
f031ab1e940c7723fdc55cf42e2ad753bbf0dc42
f4bc9dff3e86c790f427543bfcfe74f4bdab9088
2026-12-18

M	.github/CODEOWNERS
M	CHANGELOG.md
M	docs/architecture/code-lifecycle-inventory.md
A	docs/governance/mod-bc-owner-decision-04-cycles-20261218.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/allowed-edges.json
A	src/abi.rs
M	src/cli/mod.rs
M	src/codegen_contract.rs
M	src/driver.rs
M	src/ffi.rs
M	src/ffi/raylib.rs
M	src/hir.rs
D	src/layout.rs
M	src/lib.rs
M	src/messages.rs
M	src/types.rs
A	src/types/callable.rs
A	src/types/layout.rs
M	tests/architecture_fitness.rs
M	tests/layout_checked_arithmetic_inventory.rs
M	tests/llvm23_target_contract.rs
M	tests/nr3_language_catalog.rs

PR #207 merge=9eec080def9bcd00cec9ced6f6750c9530d006ee
9eec080def9bcd00cec9ced6f6750c9530d006ee
f031ab1e940c7723fdc55cf42e2ad753bbf0dc42
2026-12-18

M	CHANGELOG.md
A	docs/architecture/stage-boundaries.md
A	docs/governance/mod-bc-owner-decision-05-validated-hir-20261218.md
A	docs/governance/mod-bc-owner-decision-05-validated-hir-a1-20261218.md
M	docs/governance/nr2-message-classification.json
M	src/codegen.rs
M	src/driver.rs
M	src/semantic_gate.rs
A	src/semantic_gate/validated.rs
M	tests/semantic_authority_boundary.rs

PR #208 merge=de083eeef74ac4b12db317ffa2c444d6ef43e9b3
de083eeef74ac4b12db317ffa2c444d6ef43e9b3
9eec080def9bcd00cec9ced6f6750c9530d006ee
2026-12-18

M	.github/CODEOWNERS
A	docs/governance/mod-bc-owner-decision-06-lexer-20261218.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/move-allowlist.json
M	src/lexer.rs
A	src/lexer/error.rs
A	src/lexer/lexicon.rs
A	src/lexer/literals.rs
A	src/lexer/scanner.rs
A	src/lexer/tests.rs
A	src/lexer/token.rs
M	tests/nr3_enforcement.rs
M	tests/nr3_language_catalog.rs

PR #209 merge=7312aa638557ada4f23e45fba3d8806f56f742f0
7312aa638557ada4f23e45fba3d8806f56f742f0
de083eeef74ac4b12db317ffa2c444d6ef43e9b3
2026-12-18

A	docs/governance/mod-bc-owner-decision-07-impl-split-20261218.md
M	scripts/dev/verify_move_only.py

PR #210 merge=dc9654d52d5df5c75dd5433b254bea8a74ed1bbb
dc9654d52d5df5c75dd5433b254bea8a74ed1bbb
7312aa638557ada4f23e45fba3d8806f56f742f0
2026-12-18

M	.github/CODEOWNERS
A	docs/governance/mod-bc-owner-decision-07-tests-inline-20261218.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/baseline/corpus.json
M	research/mod_bc/baseline/digest.json
M	research/mod_bc/baseline/env.json
M	research/mod_bc/move-allowlist.json
M	src/parser.rs
A	src/parser/cursor.rs
A	src/parser/declarations.rs
A	src/parser/expressions.rs
A	src/parser/statements.rs
A	src/parser/type_syntax.rs
M	tests/fixtures/nr3_allowlist.txt
M	tests/nr3_language_catalog.rs

PR #211 merge=2d3a431abda8b6ebff7c387e95e4094741e0a4a5
2d3a431abda8b6ebff7c387e95e4094741e0a4a5
dc9654d52d5df5c75dd5433b254bea8a74ed1bbb
2026-12-19

M	docs/architecture/current-authority.md
A	docs/governance/mod-bc-owner-decision-next-01d-20261218.md
M	docs/governance/stage-bc-modularization-gate-and-lmams.md
M	tests/architecture_fitness.rs
M	tests/nr3_enforcement.rs
M	tests/nr3_language_catalog.rs

PR #212 merge=5f3c218e42831ff26318860ea26ee43690bb8a8d
5f3c218e42831ff26318860ea26ee43690bb8a8d
2d3a431abda8b6ebff7c387e95e4094741e0a4a5
2026-12-19

A	docs/governance/mod-bc-owner-decision-08a-boundaries-20261219.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/move-allowlist.json
M	src/hir.rs
A	src/hir/builtins.rs
A	src/hir/context.rs
A	src/hir/model.rs
A	src/hir/symbols.rs
M	tests/core_array_stage1.rs
M	tests/m13_owned_text.rs
M	tests/nr3_language_catalog.rs
M	tests/text_stage2.rs

PR #213 merge=0413ffd2f303ccc0105e1fa14c9c5a96fa576673
0413ffd2f303ccc0105e1fa14c9c5a96fa576673
5f3c218e42831ff26318860ea26ee43690bb8a8d
2026-12-19

A	docs/governance/mod-bc-owner-decision-01e-facade-glob-20261219.md
A	docs/governance/mod-bc-owner-decision-01e-facade-pairing-20261219.md
A	docs/governance/mod-bc-owner-decision-01e-facade-replace-20261219.md
A	docs/governance/mod-bc-owner-decision-01e-tool-class-20261219.md
M	scripts/dev/verify_move_only.py

PR #214 merge=3ce3c477b88e67ae74195dc5d41804bf395e0e50
3ce3c477b88e67ae74195dc5d41804bf395e0e50
0413ffd2f303ccc0105e1fa14c9c5a96fa576673
2026-12-20

A	docs/governance/mod-bc-owner-decision-08b-reach-20261219.md
M	scripts/dev/verify_move_only.py

PR #215 merge=f6d01e9502596ea602522fe45e5cb21972759701
f6d01e9502596ea602522fe45e5cb21972759701
3ce3c477b88e67ae74195dc5d41804bf395e0e50
2026-12-20

M	CHANGELOG.md
A	docs/architecture/master-roadmap-addendum-03.md
M	docs/architecture/master-roadmap.md
[redacted under MOD-14 no-private-material rule]
[redacted under MOD-14 no-private-material rule]

PR #216 merge=a34f1edb9849e15055fb21368e23041d2df321dc
a34f1edb9849e15055fb21368e23041d2df321dc
f6d01e9502596ea602522fe45e5cb21972759701
2026-12-20

A	docs/governance/mod-bc-owner-decision-08b-facade-reach-20261220.md
M	scripts/dev/verify_move_only.py

PR #217 merge=d136fc9165b2e6c7851271862c2f1c0364ccbf74
d136fc9165b2e6c7851271862c2f1c0364ccbf74
a34f1edb9849e15055fb21368e23041d2df321dc
2026-12-20

A	docs/governance/mod-bc-owner-decision-08b-dividers-02-20261220.md
A	docs/governance/mod-bc-owner-decision-08b-dividers-20261220.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/move-allowlist.json
M	src/hir.rs
A	src/hir/lowering/callables.rs
A	src/hir/lowering/expressions.rs
A	src/hir/lowering/generics.rs
A	src/hir/lowering/matching.rs
A	src/hir/lowering/mod.rs
A	src/hir/lowering/module.rs
A	src/hir/lowering/statements.rs
A	src/hir/tests.rs
A	src/hir/walk.rs
M	tests/nr3_language_catalog.rs

PR #218 merge=917e4e695ed5740def8e34b7daac56ad6b410d06
917e4e695ed5740def8e34b7daac56ad6b410d06
d136fc9165b2e6c7851271862c2f1c0364ccbf74
2026-12-21

A	docs/governance/mod-bc-owner-decision-09-layout-20261220.md
M	scripts/dev/verify_move_only.py
M	tests/architecture_fitness.rs

PR #219 merge=a05203e38d3b7d771d2440bce0ba2c0ea173ea5f
a05203e38d3b7d771d2440bce0ba2c0ea173ea5f
917e4e695ed5740def8e34b7daac56ad6b410d06
2026-12-21

M	.github/CODEOWNERS
A	docs/governance/mod-bc-owner-decision-09-readers-20261221.md
M	research/mod_bc/move-allowlist.json
M	scripts/dev/test_version_reference_hygiene.py
M	scripts/dev/version_reference_hygiene_runtime.py
M	src/semantic_gate.rs
A	src/semantic_gate/arrays.rs
A	src/semantic_gate/callables.rs
A	src/semantic_gate/context.rs
A	src/semantic_gate/control_flow.rs
A	src/semantic_gate/ffi.rs
A	src/semantic_gate/generics.rs
A	src/semantic_gate/io.rs
A	src/semantic_gate/metadata.rs
A	src/semantic_gate/numerics.rs
A	src/semantic_gate/ownership.rs
A	src/semantic_gate/tests.rs
A	src/semantic_gate/text.rs
A	src/semantic_gate/types.rs
M	tests/catalog_labels.rs
M	tests/core_array_stage1.rs
M	tests/m13_owned_text.rs
M	tests/nr2_m1_catalog_conformance.rs
M	tests/text_stage2.rs

PR #220 merge=78d17dba88722a6dd16e1812a328b015f388e09f
78d17dba88722a6dd16e1812a328b015f388e09f
a05203e38d3b7d771d2440bce0ba2c0ea173ea5f
2026-12-21

M	.github/CODEOWNERS
A	docs/governance/mod-bc-owner-decision-10-facade-20261221.md
A	docs/governance/mod-bc-owner-decision-10-manifest-20261221.md
A	docs/governance/mod-bc-owner-decision-10-metadata-20261221.md
A	docs/governance/mod-bc-owner-decision-10-prep-20261221.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/move-allowlist.json
M	scripts/dev/test_version_reference_hygiene.py
M	scripts/dev/version_reference_hygiene_runtime.py
M	scripts/validators/tier_c_stress/validate_freestanding.py
M	src/codegen.rs
A	src/codegen/abi.rs
A	src/codegen/context.rs
A	src/codegen/control_flow.rs
A	src/codegen/functions.rs
A	src/codegen/statements.rs
A	src/codegen/types.rs

PR #221 merge=b02f55f50ba85a6f1f392a16b9cb4347f50fa197
b02f55f50ba85a6f1f392a16b9cb4347f50fa197
78d17dba88722a6dd16e1812a328b015f388e09f
2026-12-21

A	docs/governance/mod-bc-owner-decision-11-manifest-20261221.md
A	docs/governance/mod-bc-owner-decision-11-run-20261221.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/move-allowlist.json
M	scripts/dev/test_version_reference_hygiene.py
M	scripts/dev/version_reference_hygiene_runtime.py
M	scripts/validators/tier_c_stress/validate_freestanding.py
M	src/codegen.rs
A	src/codegen/aggregates.rs
A	src/codegen/calls.rs
A	src/codegen/expressions.rs
A	src/codegen/failure.rs
A	src/codegen/io.rs
A	src/codegen/memory.rs
A	src/codegen/numerics.rs
A	src/codegen/tests.rs
A	src/codegen/text.rs
M	tests/freestanding_gaps.rs

PR #222 merge=b7fdac49d93ce180eca15a6eee6ee0fd19d56c5b
b7fdac49d93ce180eca15a6eee6ee0fd19d56c5b
b02f55f50ba85a6f1f392a16b9cb4347f50fa197
2026-12-21

A	docs/governance/mod-bc-12-edp-20261221.md
A	docs/governance/mod-bc-owner-decision-12-edp-20261221.md
A	docs/governance/mod-bc-owner-decision-12-edp-repair-20261221.md
A	docs/governance/mod-bc-owner-decision-12-target-policy-20261221.md
M	docs/governance/nr2-message-classification.json
M	research/mod_bc/move-allowlist.json
M	src/codegen.rs
M	src/codegen/failure.rs
M	src/codegen/io.rs
A	src/codegen/target/freestanding.rs
A	src/codegen/target/linux_x86_64.rs
A	src/codegen/target/mod.rs
A	src/codegen/target/wasm.rs
M	src/codegen/text.rs
A	tests/codegen_target_policy.rs

PR #223 merge=534c91da99fc7737b6054a043ed5e5fe146d0c1e
534c91da99fc7737b6054a043ed5e5fe146d0c1e
b7fdac49d93ce180eca15a6eee6ee0fd19d56c5b
2026-12-21

M	src/parser/expressions.rs

PR #224 merge=621dff497dc6a50acb70d149d370a01fe707536f
621dff497dc6a50acb70d149d370a01fe707536f
534c91da99fc7737b6054a043ed5e5fe146d0c1e
2026-12-21

A	docs/governance/mod-bc-owner-decision-d-cap-20261221.md
M	docs/governance/nr2-message-classification.json
M	src/hir/lowering/expressions.rs

PR #225 merge=aeb3e09cd56f0f601e02791113c83fd4b3989890
aeb3e09cd56f0f601e02791113c83fd4b3989890
621dff497dc6a50acb70d149d370a01fe707536f
2026-12-21

M	docs/governance/nr2-message-classification.json
M	src/codegen/expressions.rs

PR #226 merge=fe9907ce43c3f08997f3072262f9644ba4248e42
fe9907ce43c3f08997f3072262f9644ba4248e42
aeb3e09cd56f0f601e02791113c83fd4b3989890
2026-12-21

A	docs/governance/mod-bc-owner-decision-perf-practical-20261221.md

PR #227 merge=3efb15ac6f64f0f87015a733d0b418ebdc898af9
3efb15ac6f64f0f87015a733d0b418ebdc898af9
fe9907ce43c3f08997f3072262f9644ba4248e42
2026-12-22

M	.github/workflows/ci.yml
A	docs/architecture/module-architecture-standard.md
A	docs/architecture/module-map.md
A	docs/governance/mod-bc-13-headers-packet-20261221.md
A	docs/governance/mod-bc-owner-approval-13-headers-20261221.md
A	docs/governance/mod-bc-owner-decision-13-boundary-20261221.md
A	docs/governance/mod-bc-owner-directive-module-headers-20261221.md
M	docs/governance/nr2-message-classification.json
A	scripts/dev/size_report.py
M	src/abi.rs
M	src/cli/mod.rs
M	src/codegen.rs
M	src/codegen/abi.rs
M	src/codegen/aggregates.rs
M	src/codegen/calls.rs
M	src/codegen/context.rs
M	src/codegen/control_flow.rs
M	src/codegen/expressions.rs
M	src/codegen/failure.rs
M	src/codegen/functions.rs
M	src/codegen/io.rs
M	src/codegen/memory.rs
M	src/codegen/numerics.rs
M	src/codegen/statements.rs
M	src/codegen/target/freestanding.rs
M	src/codegen/target/linux_x86_64.rs
M	src/codegen/target/mod.rs
M	src/codegen/tests.rs
M	src/codegen/text.rs
M	src/codegen/types.rs
M	src/driver.rs
M	src/driver/render.rs
M	src/hir.rs
M	src/hir/builtins.rs
M	src/hir/context.rs
M	src/hir/lowering/callables.rs
M	src/hir/lowering/expressions.rs
M	src/hir/lowering/generics.rs
M	src/hir/lowering/matching.rs
M	src/hir/lowering/mod.rs
M	src/hir/lowering/module.rs
M	src/hir/lowering/statements.rs
M	src/hir/model.rs
M	src/hir/symbols.rs
M	src/hir/tests.rs
M	src/hir/walk.rs
M	src/lexer.rs
M	src/lexer/error.rs
M	src/lexer/lexicon.rs
M	src/lexer/literals.rs
M	src/lexer/scanner.rs
M	src/lexer/tests.rs
M	src/lexer/token.rs
M	src/parser.rs
M	src/parser/cursor.rs
M	src/parser/declarations.rs
M	src/parser/expressions.rs
M	src/parser/statements.rs
M	src/parser/type_syntax.rs
M	src/semantic_gate.rs
M	src/semantic_gate/arrays.rs
M	src/semantic_gate/callables.rs
M	src/semantic_gate/context.rs
M	src/semantic_gate/control_flow.rs
M	src/semantic_gate/ffi.rs
M	src/semantic_gate/generics.rs
M	src/semantic_gate/io.rs
M	src/semantic_gate/metadata.rs
M	src/semantic_gate/numerics.rs
M	src/semantic_gate/ownership.rs
M	src/semantic_gate/tests.rs
M	src/semantic_gate/text.rs
M	src/semantic_gate/types.rs
M	src/semantic_gate/validated.rs
M	src/types/callable.rs
M	src/types/layout.rs
M	tests/architecture_fitness.rs

LMAMS_EVIDENCE_STATUS=PASS
```
