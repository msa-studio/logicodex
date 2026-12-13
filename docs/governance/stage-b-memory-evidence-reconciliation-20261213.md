# Logicodex Stage B — MEM-B closure-evidence reconciliation (Option A)

**Date:** 2026-12-13
**Worktree HEAD at authoring:** `7e038819f6cd32081d74741a28282fcb208154e9` (PR #193 governance merge on `origin/main`)
**Frozen technical candidate SHA:** `4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9` (PR #192 merge commit)
**Governance candidate SHA:** `7e038819f6cd32081d74741a28282fcb208154e9` (PR #193 merge commit)
**Record type:** reconciliation of stale authority records; MEM-B closure **candidate** evidence.

## 1. Status and non-claims

This document reconciles stale authority and evidence records and prepares MEM-B closure candidate evidence. It is **not** a closure record.

- MEM-B is **not closed**. `docs/governance/stage-b-memory-track-closure.json` has status `CANDIDATE_NOT_CLOSED`.
- Stage B / CPB-2L is **not closed**. MOD-BC and Stage C are not started.
- The independent technical audit completed with verdict `CHANGES_REQUIRED`; the owner signature is `null` / `PENDING` and is not fabricated.
- No release, push, merge, PR creation, or audit commissioning is authorized by this document.

## 2. Authorization: owner Option A directive

`docs/governance/stage-b-pr29-mem-b-blocker-clarification-20261210.md` offered the owner two bounded paths. The owner (`adyabd79`) has since chosen **Option A — authorize and reconcile MEM-B closure evidence**, as a new bounded directive issued on 2026-12-13 in the implementation task for this worktree. It authorizes only:

1. reconciling the stale `NOT_STARTED_NO_AUTHORIZATION` authority and evidence records without rewriting historical records;
2. binding one exact implementation candidate SHA;
3. stating how the common-foundation findings are handled;
4. preparing MEM-B closure **candidate** evidence — not a final PASS or `CLOSED`.

The directive is not stored in any other repository file; this document is its record. Constraints carried over: `semantic_gate` stays Meaning Authority; canonical HIR; LLVM backend; freestanding with no mandatory runtime; backward compatibility; no Stage C / MOD-BC and no unrelated features. The directive does not authorize PR-30, release or publication.

## 3. Preservation and supersession pointers

No historical record is edited. Each stale statement below is superseded **for current-state reading only** by the pointer shown; the original text stays as written.

| Historical record (unchanged) | Stale statement | Superseded for current state by |
|---|---|---|
| `docs/governance/stage-b-implementation-evidence-manifest.json` | `NOT_STARTED_NO_AUTHORIZATION`, `implementation_authorized: false`, `memory_model_selected: false`, no commits or runs | Same file, reconciled in place; the old values are kept in its `historical_state` object |
| `docs/governance/stage-b-memory-owner-selection-m13-m00.json` | `OWNER_DIRECTED_PLAN_ONLY`, no native evidence | `docs/governance/stage-b-decisions-final.json` D10 (`IN_FORCE`: M13 + M00 is the Stage B memory model; evidence set E-SEL) |
| `docs/governance/stage-b-memory-research-mandate.json` | production implementation not authorized by the mandate | D2, D6, D10 and PR cards PR-02..PR-28 (section 4); the mandate itself is unchanged |
| `docs/architecture/stage-b-memory-common-foundation-audit.md` | F-LO-001, F-LO-002, F-ARR-001, F-REP-001 open | Section 6 of this document (current-source verification) |
| `docs/architecture/rfc-stage-b-memory-model.md` Appendix A | `NOT_YET_EVALUATED` | Not superseded. Appendix A remains a historical, unscored ledger; HG-1..HG-7 stay `NOT_TESTED` in the closure JSON |
| `docs/governance/stage-b-pr29-mem-b-blocker-clarification-20261210.md` | PR-29 BLOCKED / NOT READY | Its Option A is exercised by section 2. Its non-claims still hold |

## 4. Implementation authorization and evidence basis

- **D2** (`stage-b-decisions-final.json`, `IN_FORCE`, record `stage-b-memory-owner-decisions-d1-d3.json`): foundation fixes authorized — layout target, checked layout arithmetic, array bounds static + dynamic, array length conversion, F-REP-001 audit.
- **D10** (`IN_FORCE`): M13 core with M00 fixed-capacity inline storage is the Stage B memory model, so `memory_model_selected` is `true`. D10 records M13+M00 evidence set E-SEL and native implementation PRs #135–#150. CS-4 (all hard gates PASS, owner records selection) stays mandatory and is **not** satisfied by this document.
- **D4** is `SUPERSEDED` by D6 and PRs #143–#150. D5–D9 and D11–D16 are `IN_FORCE`.
- PR cards PR-01..PR-28 (CHANGELOG, `stage-b-remaining-work-replan-r2.md`) bound each implementation step.

Linked commits (all merged on `main`):

| PR | Commit | Subject |
|---|---|---|
| #143 | `e457201dd3aa1ecddebb2163f6d7b676c0555985` | research: add M13 affine stage one candidate |
| #144 | `35194483a33fafe460c58bdafa90643d226cc6c3` | research: add M13 affine stage C2 metrics mode |
| #145 | `d6b5496b93ab014bb6e9e985c4bbba558c3329c6` | research: add M13 affine semantic probe evidence |
| #146 | `e87034c9cb4c203bd2f85965e60c5b8a91ff3d2a` | research: record M13 SCR feasibility boundary |
| #147 | `9d01d401d829897e29e77442ab86f3ba1921a98e` | docs: record accepted M13 D5-D9 direction |
| #148 | `f7c1c2f2fd1e3cbaf060d1e4029b2a397d852321` | fix: classify existing values as copy under D5 |
| #149 | `184c325fdba4dc57d9b0f8092f0037353c4479da` | feat: implement D7 parameter passing modes |
| #150 | `7bb052e2f6d926e5d1b03ac79810c90741407c6e` | feat: implement D8 owned fixed-capacity text |
| #192 | `4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9` | fix: close PR-29 integration regressions (candidate) |

## 5. Candidate evidence

Evidence files outside the repository (local, not committed): `/home/msastudio/.hermes/cache/scratch/lcx-mem-b/`.

| Evidence | Path or reference | Result |
|---|---|---|
| Focused local suite at current source (worktree HEAD `5ab99b9`; docs-only delta on the candidate) | `/home/msastudio/.hermes/cache/scratch/lcx-mem-b/focused-retry-20261213.log` | `FOCUSED_RETRY_EXIT=0`; 14 suites, 212 tests, 0 failed (table below) |
| Fresh PR-27 harness at the exact candidate, pinned LLVM 23.1.7, baseline `f89a066` | `pr27-candidate-results.json`, `pr27-candidate-run.log`, `pr27-candidate-validate.log`, `baseline-provenance.json` | run exit 0; validate exit 0 (`PASS`); `execution_sha` `4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9`; determinism `MEASURED`, 3 identical reruns; `.text` delta `MEASURED` -96 bytes; `c0_acceptance` `BLOCKED` 11/12 (`C0-B-01C` output mismatch); `freestanding_runtime_ids` `NOT_YET_VERIFIED`; `nq` `NOT_YET_VERIFIED` |
| Post-merge GitHub CI | run `49088389507` on the candidate | success; all five CI jobs successful |
| PR #192 checks | GitHub PR #192 | all 10 checks successful |
| Committed PR-27c evidence (A27-3) | `research/prototypes/m13_slice_evidence/results.json`, `tc2-behaviour-comparison.md` | separate earlier run at `13e9b39`; not re-bound to the candidate |
| PR-28 evidence | `tests/stage_b_exit_proof.rs`, `tests/stage_b_integration.rs`, `docs/governance/stage-b-pr28-amendment-a28-{1,2,3}.md` | see table |
| PR-192 regressions | `tests/pr29_regressions.rs` | see table |

Focused suite, taken from the log `test result` lines:

| Suite | Passed / total |
|---|---|
| `actor_boundary` | 7/7 |
| `b_q1_check_implies_compile` | 8/8 |
| `cpb_fixed_array_boundary` | 2/2 |
| `diag_identity_freeze` | 45/45 |
| `f_txt_001_aggregate_text` | 6/6 |
| `generic_option_result` | 20/20 |
| `m13_affine_stage1` | 7/7 |
| `m13_owned_text` | 22/22 |
| `m13_pass_modes` | 15/15 |
| `m13_soundness_sweep` | 15/15 |
| `pr29_regressions` | 2/2 |
| `stage_b_exit_proof` | 12/12 |
| `stage_b_integration` | 13/13 |
| `std_io_stage_b` | 38/38 |

**Count note.** These are the exact `Running`/`test result` lines from `focused-retry-20261213.log`: 212 passed and 0 failed across 14 suites. The log is authoritative; no other suite is counted here.

**Qualification batch at governance candidate `7e038819f6cd32081d74741a28282fcb208154e9`.** `/home/msastudio/.hermes/cache/scratch/lcx-mem-b/memb-qualification-20261213.log` records 19 suites, all wrapper exit codes `0`, and all 19 final test-result lines with `0 failed`. The executed suites include `property_affine` (256 cases), `property_text` (256 sequences / 16 programs), `no_unknown_after_gate`, `nr3_enforcement`, `nr3_language_catalog`, `scalar_boundary_matrix_record`, `p0_hardening_closure_matrix`, `p0_type_checking`, `core_array_stage1`, `fuzz_pipeline_parity`, `freestanding_v144_gaps`, `lg_gate_target_agreement`, `diag_identity_freeze`, B-Q1, `m13_soundness_sweep`, `m13_affine_stage1`, `m13_owned_text`, `m13_pass_modes`, and `cpb_fixed_array_boundary`. This advances exact-candidate test evidence but does not by itself satisfy HG-1..HG-7, the C0 acceptance predicate, or the independent-audit/owner-signature gates.

**PR-27 notes.**

- The fresh run's `freestanding_runtime_ids` is `NOT_YET_VERIFIED` because the harness observes SIGILL (`llvm.trap`) but does not prove the runtime ID survives into the artifact. The PR-27c changelog entry records the D1 freestanding aggregate as `PASS` by static IR/objdump attribution, with runtime-ID distinguishability on freestanding out of Stage B scope (`OBS-FS-ID-1`). These are different evidence bases; this reconciliation does not merge them and does not claim the fresh run passes that aggregate.
- C0 is `BLOCKED` at 11/12 on `C0-B-01C` (`BASELINE_DEFECT_FIXED` per PR-27c). The fresh result is unchanged from PR-27c, but it is still a blocked predicate here.
- The run has `claims`: `memory_model_selected: false`, `native_performance_claim: false`, `stage_b_closed: false`. Those are the harness's own conservative claims and are not changed by this reconciliation.

## 6. Common-foundation disposition

Findings from `stage-b-memory-common-foundation-audit.md` (baseline `b462747`), re-read against live source at the worktree HEAD. The audit text stays unchanged.

| Finding | Disposition at the candidate | Current-source verification | Limitation |
|---|---|---|---|
| F-LO-001 target layout ignored | Fixed by D2 | `src/layout.rs:85-90` `LayoutEngine::new` stores the supplied `target.clone()`; unit tests `new_retains_supplied_target`, `supplied_target_changes_struct_layout` (`src/layout.rs` `cfg(test)`) | Lib unit tests are not in the focused log; 32-bit/custom-target LLVM DataLayout comparison is not re-run here |
| F-LO-002 unchecked layout arithmetic | Fixed by D2 | `src/layout.rs` uses `checked_add`; `align_to` returns `Result<usize, LayoutError>` (`src/layout.rs:224`); overflow surfaces as a layout diagnostic; unit tests `array_size_overflow_is_a_layout_error`, `field_offset_accumulation_overflow_is_a_layout_error`, `alignment_padding_overflow_is_a_layout_error` | Same as above |
| F-ARR-001 array bounds unproven | Fixed by D2 (static + dynamic) | Constant invalid index rejected (`diag_identity_freeze::source_index_out_of_bounds`, in the focused log); dynamic failure is runtime ID 1001 exit 70 (`tests/core_array_stage1.rs::pin_bounds_failure_is_runtime_1001`); `cpb_fixed_array_boundary` 2/2 in the focused log | `core_array_stage1` is not in the focused log |
| F-REP-001 width mismatch | Resolved in live source by PR-13 width-aware codegen | `tests/m13_soundness_sweep.rs:316-356` now asserts `alloca { i8, i16, i64 }` (15/15 pass); `tests/numeric_widths.rs` | The test name `f_rep_001_integer_widths_still_collapse_to_i64_in_codegen` and its doc comment (lines 312-314) are stale; the assertion is the inverted one. Not edited here. The historical audit record is unchanged |
| F-LEG-001 legacy bounds check | Not applicable | `semantic.rs::Analyzer` stays `LegacyReferenceOnly`; no legacy result is counted as evidence | None |

## 7. Predicate matrix

Authority for the predicate list is `stage-b-remaining-work-replan-r2.md` section 6.1. Classification values are limited to `PASS`, `FAIL`, `NOT_TESTED`, `BLOCKED`, `NOT_APPLICABLE`. Per-predicate evidence and limitations are in `stage-b-memory-track-closure.json`.

| ID | Predicate | Class |
|---|---|---|
| MEMB-1a | Memory decisions D5–D16 `IN_FORCE` | PASS |
| MEMB-1b | RFC-B-MEM statuses consistent | NOT_TESTED |
| MEMB-2 | HG-1..HG-7 PASS for M13 with evidence (CS-4) | BLOCKED |
| MEMB-3a | Floor table fully evidenced | NOT_TESTED |
| MEMB-3b | D14 implemented and tested | PASS |
| MEMB-3c | F-TXT-001 test passing | PASS |
| MEMB-4 | Full rejection-test list of 14 forms mapped one-to-one | NOT_TESTED |
| MEMB-5 | V1 fuzz and property tests over memory paths green | NOT_TESTED |
| MEMB-6a | PR-27 fresh run at candidate (overall) | BLOCKED |
| MEMB-6b | PR-27 determinism | PASS |
| MEMB-6c | PR-27 `.text` delta | PASS |
| MEMB-6d | PR-27 C0 acceptance | BLOCKED |
| MEMB-6e | PR-27 freestanding execution of 1001–1005 | NOT_TESTED |
| MEMB-6f | PR-27 NQ | NOT_TESTED |
| MEMB-7a | Diagnostic identities: planned lists empty | PASS |
| MEMB-7b | NR-3 enforcement complete | NOT_TESTED |
| MEMB-8 | No defect pin left as evidence | NOT_TESTED |
| MEMB-9 | Consolidated independent audit and owner signature | BLOCKED |
| EXTRA-1 | PR-28 exit proof and integration suite | PASS |
| EXTRA-2 | PR #192 regression tests | PASS |
| EXTRA-3 | GitHub CI at the candidate | PASS |
| EXTRA-4 | Common-foundation F-LO-001, F-LO-002, F-ARR-001, F-REP-001 | PASS |
| EXTRA-5 | F-LEG-001 | NOT_APPLICABLE |

Among the MEMB rows, six are `NOT_TESTED` (1b, 3a, 4, 6e, 6f, 8) and four are `BLOCKED` (2, 6a, 6d, 9). The qualification and fuzz/property evidence now passes for the executed suites, NR-3 enforcement is PASS, and a current HG matrix records six design/empirical rows PASS with HG-3 BLOCKED. The candidate remains not closable because PR-27 has unresolved C0/NQ/freestanding classifications and the independent-audit/owner-signature gate is not complete. Remaining work: resolve or owner-govern the PR-27 limitations, complete the floor/rejection/defect-pin qualification, then commission the consolidated audit and obtain the owner signature.

## 8. Files changed by this qualification update

- `docs/governance/stage-b-memory-evidence-reconciliation-20261213.md` (updated candidate binding, qualification result and audit disposition)
- `docs/governance/stage-b-implementation-evidence-manifest.json` (updated candidate binding, raw-run summaries and limitations)
- `docs/governance/stage-b-memory-track-closure.json` (updated predicate results and audit disposition)
- `docs/governance/stage-b-mem-b-hg-qualification-20261213.json` (current HG matrix; overall `BLOCKED`)

The earlier PR #193 governance candidate also contains the historical SR-4 `CHANGELOG.md` entry; `CHANGELOG.md` is not changed by this qualification update. No change to `src/**`, `tests/**`, `research/**`, RFC historical sections, `current-authority.md`, the master roadmap, or any owner or historical decision record. `current-authority.md` still needs an owner-approved update before any current-state reading changes; that is outside this scope.
