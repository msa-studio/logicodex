# Owner decision — MOD-09: catalog-label scan and source-reader retargeting

**Decision ID:** `OD-MOD-BC-09-READERS-01`
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-09 Owner Question — catalog label scan after semantic_gate split"
**Base checked:** `origin/main` = `917e4e695ed5740def8e34b7daac56ad6b410d06` (MOD-01h, PR #218)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-09-readers-20261221.md`, the next commit on the MOD-09 branch.

---

## 1. Findings

1. **`tests/catalog_labels.rs` is not MOD-BC tooling.** It is a source-proof test, like the negative scans in `OD-MOD-BC-08A-BOUNDARIES-01` §2.3. The `tool:` class (`OD-MOD-BC-01E-TOOL-CLASS-01` §4) covers only the MOD-BC tools listed there. So retargeting this test is a **`test:`** commit and may sit in the MOD-09 PR. Option B (a separate PR) is not needed.

2. **On `main`, the test scans only the production part of `src/semantic_gate.rs`.** It cuts the text at `#[cfg(test)]\nmod tests`. After the split, the same production text is the coordinator plus the production child files. The test-only `src/semantic_gate/tests.rs` stays out, exactly as the inline tests were out at base.

3. **The bigger risk: silent scope loss in other readers.** On `main`, these files read `src/semantic_gate.rs` by path. `scripts/_archive/` is excluded from this list.

   | Group | Readers |
   |---|---|
   | Tests | `m13_owned_text`, `catalog_labels`, `nr2_m1_catalog_conformance`, `architecture_fitness`, `text_stage2`, `nr2_m1_span_recovery_pin`, `semantic_authority_boundary`, `nr3_enforcement`, `cpb2_diagnostic_conformance`, `core_array_stage1` |
   | Scripts | `scripts/dev/version_reference_hygiene_runtime.py` (`ACTIVE_RUNTIME_SURFACES`, which reads the whole file), its self-test `scripts/dev/test_version_reference_hygiene.py` (line 273), `scripts/dev/verify_move_only.py` (self-test fixtures only) |

   A reader that asserts something is **absent** keeps passing after the split while scanning less code. `catalog_labels` failed only because it also asserts that call sites **exist**. The others must be checked explicitly.

## 2. Decision: Option A, as a `test:` commit

**Commit:** `test(mod-09): retarget catalog label scan to semantic gate production sources`.

**Change to `gate_emitting_sites_use_label_constants_not_literals`:**

1. Build the scanned text from:
   - `src/semantic_gate.rs`;
   - **every** `src/semantic_gate/*.rs`, found by directory listing at test time and sorted by path, **except** test-only files, i.e. `tests.rs`, which is `#[cfg(test)] mod tests;` in the coordinator.

   Apply the existing cut (`#[cfg(test)]\nmod tests`) to each file, and join the parts with `"\n"`. `validated.rs` is included; that is an addition, which is allowed.
2. Everything else stays unchanged: the helper list, the call-site and `label::` predicate, the `calls > 0` assertion, and the `expected` / `boundary` literal check.
3. **Allowed message edit (only this one):** `in src/semantic_gate.rs` may become `in the semantic gate production sources`.
4. **Add one assertion:** the scanned file list contains `src/semantic_gate.rs` and at least one child file.

The directory listing means later moves within `semantic_gate` will not break the test again. Do not hard-code `numerics.rs`.

## 3. Standing rule from now on: source-reader inventory for every split PR

This applies to MOD-09 now and to MOD-10, MOD-11 and MOD-12. It replaces case-by-case questions.

### Inventory

Before external review, run `grep -rln '<split file>'` over `tests/`, `scripts/` (excluding `scripts/_archive/`) and `.github/`, for every file being split. Put a table in the PR body with one row per reader:

- what it checks: positive, negative, count, or literal;
- the action taken;
- the evidence.

### Retarget rule (a `test:` commit, no owner question needed)

- The scanned text after the split equals the scanned text at base: the same content, now spread over the coordinator and the files that received it, with the same production/test cut.
- Files of the same module that already existed may be added.
- The scope may never shrink.
- Predicates, assertions and counts stay unchanged. Only path lists, path discovery, and a file name inside a message may change.
- Use directory discovery where the reader already reads by module.

### For MOD-09 specifically

- **`version_reference_hygiene_runtime.py`** reads the whole file, including its inline tests. Keep `src/semantic_gate.rs` and add **all** `src/semantic_gate/*.rs`, **including** `tests.rs`. Update its self-test expectations only where they list surfaces.
- **The three negative scans** (`core_array_stage1`, `m13_owned_text`, `text_stage2`): additive paths, under the existing standing rule.
- **The NR-2/NR-3 and conformance readers:** retarget per the metadata rule. Any `anchor.function` or count change means stop.
- **`architecture_fitness`:** stop if it needs any change other than what MOD-01h already covers.

### Stop instead of retargeting when

- a reader is in `harness-lock.json` (for example `scripts/dev/mod_bc_baseline.sh`); that needs rule 2.3 of `OD-MOD-BC-MOD-01B-01`;
- the retarget would change a predicate, count or assertion;
- the scanned text cannot be made equal to base.

## 4. Forward notes for MOD-10, MOD-11 and MOD-12 (do not act now)

These files read `src/codegen.rs` directly:

- `scripts/dev/mod_bc_baseline.sh`, line 90: it `touch`es the file for the incremental-build timing. This file is in `harness-lock.json`. While `src/codegen.rs` remains the coordinator, nothing needs to change. Any change is a stop.
- `scripts/validators/tier_c_stress/validate_freestanding.py`, line 163.
- `version_reference_hygiene_runtime.py`.
- Several `tests/`: `m13_owned_text`, `freestanding_gaps`, `b_q1_check_implies_compile`, `semantic_authority_boundary`, `cpb2_callable_semantic_consumers`, `nr3_language_catalog`, `core_array_stage1`, `text_stage2` and `std_io_stage_b`.

The inventory in §3 applies to all of them.

## 5. Remaining MOD-09 steps

1. `docs:` this decision.
2. `test:` the §2 retarget.
3. `test:` the other retargets from the §3 inventory.
4. `make integrity` from the resulting HEAD.
5. The inventory table in the PR body.
6. External review, push, PR. No merge.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
