# Owner decision — MOD-LV1: final gates, gate_proof records, size gate

**Decision ID:** `OD-MOD-BC-LV1-FINAL-GATES-01`
**Date:** 2026-12-17
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** the MOD-LV1 status report ending "Please confirm one option: 1. Run full integrity with current system python3 … 2. Restore/provide the project venv path"
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-lv1-final-gates-20261217.md`, in the MOD-LV1 PR.

---

## 1. `make integrity` environment — option 1 approved

Run full integrity with the system `python3` (PyYAML 6.0.4). Do not recreate the old venv path.

- Record in the PR body: `command -v python3`, Python version, PyYAML version, and the full `make integrity` exit line.
- The last attempt did not run because the command-approval prompt timed out after 5 minutes. That is an approval timeout, not a refusal. Re-issue the same command; the owner will approve it. Do not change any approval or timeout setting yourself.
- If integrity fails on a PyYAML-related check that CI does not fail on, stop and report with the log; do not patch around it.

## 2. `gate_proof` field — revert the "historical bytes" repair

The repair that keeps `v130_validate_file` in the `gate_proof` field of the records by assembling it at runtime from fragments is **rejected**:

- the record would state that the CLI check path calls a function that no longer exists, so the proof record would stop describing the code;
- assembling a release name from fragments inside `tests/` defeats the release-name hygiene rule that MOD-LV1 introduces;
- it was not covered by any owner decision.

The earlier owner instruction that "records.jsonl must stay byte-identical" in MOD-LV1 assumed the proof strings did not reach the records. They do: the `gate_check` lane has 93 records; 92 of them carry the field `gate_proof = "check-arm>v130_validate_file>SemanticContext.check_lowered_module"`, and no other lane or field contains the name. The correct treatment is an **intended, bounded record change**, the same way MOD-LV2 will handle its help lane.

### 2.1 Procedure

1. Revert the fragment-based harness repair commit (do not rewrite history; add a revert commit). The harness proof uses the new name `validate_file`. Keep the harness-lock entry consistent with the reverted files (rule 2.3 of `OD-MOD-BC-MOD-01B-01`).
2. Capture twice into scratch directories, as in `OD-MOD-BC-LV1-CORPUS-REPIN-01` section 3 step 1.
3. **Gate before touching the baseline.** The two scratch `records.jsonl` must be identical to each other. Against the committed baseline:
   - exactly the 92 `gate_check` records that carry `gate_proof` differ, and nothing else (the 93rd `gate_check` record, which has no `gate_proof`, stays byte-identical);
   - in each of them, only the `gate_proof` field changes, from `check-arm>v130_validate_file>SemanticContext.check_lowered_module` to `check-arm>validate_file>SemanticContext.check_lowered_module`; every other field is byte-identical;
   - every record of every other lane is byte-identical;
   - the number of records must be unchanged.
   Write a short script that checks exactly this and paste its output. Anything else: stop.
4. Write the scratch `records.jsonl` into `research/mod_bc/baseline/`. Keep `corpus.json` and `env.json` as already re-pinned by `ea443f4`. Regenerate `digest.json` with the unchanged `digest_json` function. Do not touch `perf.json`.
5. Commit: `chore(mod-bc): re-pin gate_proof records after LV1 rename (OD-MOD-BC-LV1-FINAL-GATES-01)`.
6. `bash scripts/dev/mod_bc_baseline.sh verify` → PASS.

### 2.2 Evidence

- Old and new SHA-256 of all five baseline members.
- The check-script output from step 3: 92 changed records, all `gate_check`, each changed only in `gate_proof` as above; all other lanes unchanged.

### 2.3 Standing rule

No release-tagged name may be assembled from fragments, encoded, or otherwise hidden from the hygiene scan anywhere in `src/`, `tests/`, `benches/` or `fuzz/`. The only fragment-built tokens allowed are those already inside the hygiene gate's own source (`scripts/dev/version_reference_hygiene_runtime.py`) for its patterns and exceptions.

## 3. Size gate

MOD-LV1 is a rename PR, not a move PR, so D-MOD-2 does not cover it, and its diff is far above 500 lines. The owner grants **`size-exception`** for the MOD-LV1 PR on these conditions:

- `verify` PASS after section 2;
- commits grouped by type, as `OD-MOD-BC-LV1-CLI-MARKERS-01` section 7 lists, each with a one-line purpose in the PR body;
- no commit mixes a rename with any other change.

## 4. External review findings

- Requests that conflict with owner decisions (for example restoring `compile_v130`, or keeping internal `*_v130_*` identifiers) are **declined**. List each one in the PR body as "declined per `OD-MOD-BC-A-MOD-1` D-MOD-8 / `OD-MOD-BC-LV1-CLI-MARKERS-01`".
- The evidence-packet defects are yours to fix: rebuild the review packets so each has the full owner excerpts, raw logs and an un-truncated diff partition, then run a fresh external review on the final HEAD.
- The validator usage-text repair (`11acf10`) is within `OD-MOD-BC-LV1-CLI-MARKERS-01` section 6 and is accepted.

## 5. Order

1. Section 2 (revert, gate_proof re-pin, `verify`).
2. `make quick`, focused suites, then `make integrity` with system `python3` (section 1).
3. Rebuilt evidence packets and fresh external review on the final HEAD.
4. Push and open the PR with `size-exception`; do not merge.

## 6. Stop if

- Any record outside the 92 `gate_check` records changes, or any field other than `gate_proof` changes, or `gate_proof` changes to anything other than the value in section 2.1 step 3.
- `make integrity` fails.
- The fresh external review finds an in-scope defect not covered by an owner decision.

**Owner:** msa-studio — ACCEPT — 2026-12-17.
