# Owner decision — MOD-02b: test and harness re-points, edge relocation, diagnostic language

**Decision ID:** `OD-MOD-BC-02B-REPOINTS-01`
**Date:** 2026-12-17
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-02b owner clarification — source-test re-points and CLI language state"
**Base checked:** `origin/main` = `32eae370e4f06d2c075a11eebcc19345e0fd7d4a`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-02b-repoints-20261217.md`, in the MOD-02b PR.

---

## 1. Decision

**Option 1, with the bounds below.** Source-text tests that read `src/main.rs` by path must follow the code to its new files; that is a re-point, not a change of what they check. One correction to the plan is required first (section 2).

## 2. Correction: diagnostic language cannot live only in `src/cli/`

The owner question says `DIAGNOSTIC_LANGUAGE` / `diagnostic_language()` are used only at `src/main.rs` lines 114–117 and 298. There is a third use: line 1487, inside `format_diagnostic`, which `validate_file` calls (line 1410). `validate_file` moves to `driver`. `driver` is in the library and cannot reach `src/cli/` (it is declared only from `main.rs`), so the planned placement would not compile, or would pull CLI state into the library.

Required placement:

- `enum DiagnosticLanguage` (now `src/main.rs` line 89) with its `parse`, and `format_diagnostic` / `format_diagnostics`, move into the library under `src/driver/` (for example `src/driver/render.rs`).
- The rendering functions take the language as an **explicit argument**. The library holds no global language state.
- The `OnceLock` `DIAGNOSTIC_LANGUAGE`, its `set` from `--lang`, and `diagnostic_language()` stay in `src/cli/mod.rs`. The CLI passes `diagnostic_language()` into every `driver` call that renders.
- Driver functions that render gain a `language: DiagnosticLanguage` parameter. This is part of the one edit commit already allowed for the `driver` API.
- Accept: every help and diagnostic output byte-identical (`verify` PASS, including `ms` and `en` lanes).
- Stop if any other global or CLI-only state is needed by moved library code.

## 3. Test re-points — authorised files and bounds

Authorised: `tests/architecture_fitness.rs`, `tests/semantic_authority_boundary.rs`, `tests/diag_structured_fields.rs`, `tests/nr3_enforcement.rs`, `tests/nr3_language_catalog.rs`, `tests/mod_bc_equivalence.rs`, `tests/support/mod_bc_capture.inc`. `tests/nr2_m1_span_recovery_pin.rs` and `tests/diag_span_coverage.rs` do not name `src/main.rs` today; touch them only if a run shows a path they read moved, and list it.

Bounds for every re-point:

1. **Only paths, file sets and call routing change.** Predicates, expected strings, counts and messages in assertions stay byte-identical.
2. **Positive checks** ("X exists / is called") look in the file the item moved to.
3. **Negative checks** ("X must not appear") scan the **union** of every file the old `src/main.rs` content went to (`src/main.rs`, `src/cli/**`, `src/driver.rs`, `src/driver/**`). A negative check may never cover fewer lines than before.
4. Production source sets (for example in `nr3_language_catalog.rs`) may only grow: add `src/driver.rs`, `src/driver/**`, `src/cli/**`; remove nothing that still exists.
5. One commit for test re-points: `test(mod-02b): re-point source-text checks to driver and cli (OD-MOD-BC-02B-REPOINTS-01)`. Harness files (`mod_bc_equivalence.rs`, `mod_bc_capture.inc`) go in their own commit under rule 2.3 of `OD-MOD-BC-MOD-01B-01`, with the harness-lock update.
6. PR body: for each test file, the list of changed path literals (old → new); a statement that no assertion line changed otherwise.

## 4. Dependency ratchet — edge relocation, not new edges

`research/mod_bc/allowed-edges.json` today allows `main → {ast, codegen, ffi, hir, layout, lexer, lod, messages, module_loader, os, parser, semantic_gate, span, tier2, types}`. Moving code out of `main.rs` relocates those edges. Allowed changes, nothing else:

- `driver → X` only where `main → X` is in the base set above.
- `cli → driver`, and `cli → X` only where `main → X` is in the base set.
- `main → cli`, `main → driver`; every other `main → X` edge that is no longer used is **removed**.
- No library module may gain an edge to `driver` (it is the top library layer) or to `cli`.
- Append to `history`: `{"phase": "MOD-02b", "reason": "edges relocated from main to driver and cli (OD-MOD-BC-02B-REPOINTS-01); no new target module"}`.

`research/mod_bc/move-allowlist.json`: register only what `verify_move_only.py` needs to recognise the `src/main.rs` → `src/driver*`, `src/cli/**` moves. No change to `bootstrap_paths`, `policy_paths` or `ignore_untracked`. Explain each added entry in the PR body.

## 5. Baseline records

As already decided in `OD-MOD-BC-02B-CLAP-01`: `records.jsonl` byte-identical, except — only if needed — one new `gate_proof` value in the same 92 `gate_check` records. In addition:

- `tests/fixtures/stage_b_integration/README.md` line 36 names `src/main.rs`'s `compile_pipeline` module loop, which moves to `driver`. Update it to the new location and re-pin that support file exactly as `OD-MOD-BC-LV1-CORPUS-REPIN-01` section 3 describes (no record refers to it). Do it in the same baseline commit as any `gate_proof` re-pin, so the baseline changes once.
- The comment in `tests/fixtures/nr3_allowlist.txt` line 7 names `src/main.rs`; update it to `src/driver.rs` if the capability check moves there (comment only).

## 6. Order and acceptance

1. Move commits (`verify_move_only.py` PASS on each).
2. Edit commit: `driver` public API, `DiagnosticLanguage` parameter, `SemanticContext` constructor.
3. Test re-point commit; harness commit with lock update; clap fitness test commit.
4. Classification metadata commit under `OD-MOD-BC-CLASSIFICATION-METADATA-01`.
5. Baseline commit (section 5), only if needed.
6. `verify` PASS; `make quick`; `make integrity`; clean and incremental build times vs `perf.json`; `main.rs` 50 lines or fewer.
7. Fresh external review on the final HEAD; push; PR with `size-exception` under D-MOD-2 (move commits verified, edit commits 500 lines or fewer in total); do not merge.

## 7. Stop if

- An assertion would need to change beyond a path, file set or call route.
- An edge would be needed to a module `main` did not already reach.
- Any `verify` record changes outside section 5.

**Owner:** msa-studio — ACCEPT — 2026-12-17.
