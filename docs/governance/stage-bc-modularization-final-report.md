# MOD-BC Final Equivalence and Closure Report (MOD-14)

Status: Record for owner signature. Governing decision: `OD-MOD-BC-14-START-01` (2026-12-22). Closure record: `docs/governance/stage-bc-modularization-closure.json` (`owner_signature`: `PENDING`).

## 1. Final technical HEAD

Final technical HEAD (MOD-13, PR #227): `3efb15ac6f64f0f87015a733d0b418ebdc898af9`. MOD-14 changes are docs and records only. Evidence was captured in scratch logs outside the repository; no source, test, baseline, script or workflow file changed.

CI status of the final HEAD `3efb15ac6f64f0f87015a733d0b418ebdc898af9`: workflow run 50902659519, status completed, conclusion success. Six jobs, all successful: Check (fmt + clippy + build); Test (full suite); Fuzz smoke (V1); Release build + contract cases; Freestanding x86_64 QEMU boot; Size report (advisory).

## 2. Equivalence (`mod_bc_baseline.sh verify`, twice on the final HEAD)

| Run | LLVM | Result |
|---|---|---|
| 1 | 23.1.7 | PASS: records.jsonl x2 identical to baseline; state unchanged (rc=0) |
| 2 | 23.1.7 | PASS: records.jsonl x2 identical to baseline; state unchanged (rc=0) |

Aggregate marker: `MOD14_FINAL_EQUIVALENCE=PASS`. Baseline record digest: `d8694a2ea4399b53a43afa6556eb115a0dbcfdeca3bba4986fb2ecd2478a4ec0` (`research/mod_bc/baseline/digest.json`).

## 3. Full integrity (`make integrity`)

Aggregate lines from `summary.log` (every gate `rc=0`, `failures.list` empty):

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
MAKE_INTEGRITY_RC=0
```

`enumerated_test_entries=1359`.

## 4. Test inventory (source-level, whole MOD-BC range `d5e54dd`..`3efb15a`)

| Check | Result |
|---|---|
| `#[test]` functions (`src/`, `tests/`, `benches/`, `fuzz/`), signed owner inventory | 1284 -> 1323 (+39) |
| Test files deleted under `tests/` | none |
| Test names absent at final HEAD | 14, all reconciled |
| `#[ignore]` | 3 -> 5 |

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

Build-time increases are single-run measurements with no noise band recorded. The pinned baseline is not changed.

## 7. LMAMS 9.3 checklist per PR

Rules are those of `docs/architecture/module-architecture-standard.md` §9.3 (1 cohesion, 2 single semantic authority, 3 one canonical HIR, 4 codegen no semantic policy, 5 dependency direction, 6 private by default, 7 stable public interface, 8 target code at the edge, 9 language data stays data, 10 no new crates/dyn, 11 refactoring discipline, 12 navigation map). The rules column is a title-based classification prepared for review; it is not independently verified. Evidence pointer for every row: the PR merge SHA in §5 and its listed decision IDs. "n/a" = not applicable.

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

Raw final make integrity wrapper output (verbatim from `/home/msastudio/.hermes/cache/scratch/mod14-final-integrity.log`):

```text
---------->>> FULL INTEGRITY START
log_dir=/home/msastudio/.hermes/cache/scratch/mod14-final-integrity-logs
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
FINAL_MAKE_INTEGRITY_RC=0
```

### Final-head inventory re-run

Observed at final technical HEAD `3efb15ac6f64f0f87015a733d0b418ebdc898af9`:

- `git grep -h -n #[test] 3efb15ac6f64f0f87015a733d0b418ebdc898af9 -- src tests benches fuzz | wc -l` returned `1323`.
- `git grep -h -n #[ignore] 3efb15ac6f64f0f87015a733d0b418ebdc898af9 -- src tests benches fuzz | wc -l` returned `2`.

The signed owner inventory remains the authoritative whole-range reconciliation (1284 -> 1323, +39; 14 names). This source-level grep is distinct from `enumerated_test_entries=1359`, which is the count of test entries enumerated by `make integrity`, not a source `#[test]` grep.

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
