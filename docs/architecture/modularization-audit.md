# MOD-BC MOD-00 Readiness Audit

**Repository:** `msa-studio/logicodex`
**Measured HEAD:** `a10be6dcb9935e48179ae9b6817838ab1e788ef3`
**Branch:** `mod/mod-00-readiness-audit-20261216`
**Measurement script:** `scripts/dev/mod_00_readiness.py`
**Machine-readable inventory:** `docs/architecture/module-inventory.json`
**Date:** 2026-12-16

## Purpose

This audit re-measures the post-Stage-B repository before MOD-01 and confirms the target modularization map. It is documentation/data only; no production source or test behavior is changed.

## Entry-gate mapping

The legacy gate text names `docs/governance/stage-b-closure.json`, which is not present. The accepted closure evidence is mapped as follows:

- Closure record: `docs/governance/stage-b-memory-track-closure.json` — present, status `CLOSED`.
- D19 evidence: `docs/governance/stage-b-d19-final-audit-20261216/` — present.
- Owner acceptance: `docs/governance/stage-b-owner-decision-od-stage-b-final-acceptance-01.md` — present, `OD-STAGE-B-FINAL-ACCEPTANCE-01` accepted.
- CPB-3 freeze: `docs/architecture/compiler-api-freeze.md` — present.
- Known lowering gaps: `docs/governance/stage-b-known-lowering-gaps.json` — present and `gaps=[]`.
- Malay review record: `dict/lang/ms.review.json` — present; its exact review state remains a repository gate to be checked by the applicable validator.
- Post-merge technical base: `origin/main` at the measured HEAD above; PR #195 is merged at this SHA.

This mapping is the MOD-00 amendment to the stale path in the 2026-12-04 gate document. It does not rewrite historical Stage-B records.

## Re-measured source shape

The inventory reports **54 Rust source files** and **39,338 source lines** under `src/`.

| File | Lines | Inline test lines | Functions | Longest functions |
|---|---:|---:|---:|---|
| `src/codegen.rs` | 6,844 | 665 | 185 | `emit_hir_expr` 679; `emit_hir_stmt` 320; `emit_hir_call` 247 |
| `src/hir.rs` | 5,354 | 235 | 141 | `lower_expr` 432; `lower_module_with_metadata` 230; `lower_program_with_tests` 195 |
| `src/semantic_gate.rs` | 4,740 | 1,092 | 175 | `check_callable_metadata_integrity` 290; `check_statement` 229; `check_expression` 226 |
| `src/parser.rs` | 2,115 | 91 | 85 | `primary` 368; `parse_type` 187 |
| `src/main.rs` | 1,748 | 43 | 59 | `compile_pipeline` 149; `compile` 126 |
| `src/semantic.rs` | 1,341 | 0 | 30 | `expression` 401; `statement` 320 |
| `src/lexer.rs` | 1,166 | 61 | 30 | `default_aliases` 282 |

The complete per-file and per-function inventory is in `module-inventory.json`. Function lengths use deterministic brace matching and are a planning signal, not a parser-grade proof.

## Tests and public surface

- Test files: **93** under `tests/`.
- Explicit `#[test]` attributes: **1,083**.
- All functions found in `tests/`: **1,849**; this broader count includes helpers and non-test functions.
- Bench files: **8**.
- The CPB-3 freeze document is present; façade re-exports remain mandatory for all frozen paths.

The counts intentionally distinguish the exact attribute count from the broader function count so later MOD-01 tooling can define its corpus/test inventory without conflating helper functions with executed tests.

## Dependency evidence

Top-level `crate::`/`logicodex::` references produce five reciprocal dependency pairs:

1. `ffi ↔ hir`
2. `ffi ↔ types`
3. `layout ↔ types`
4. `lexer ↔ messages`
5. `messages ↔ parser`

The graph also contains two strongly connected components: `{ffi, hir, layout, types}` and `{ast, lexer, messages, parser, span}`. The exact adjacency list and cycle computation are in `module-inventory.json`. MOD-04 must break these cycles before broad file moves; MOD-01 must freeze the measured edge set as a ratchet.

## Reachability and quarantine candidates

The following candidates are retained for MOD-03 investigation, not deleted by this PR:

- `src/net/`: present and not part of the active library module graph; measured counts are in `module-inventory.json`.
- `src/os/interrupts.rs`: present.
- `src/os/source_provider.rs`: present.
- `src/semantic.rs` and `src/semantic/`: legacy reference-only surface; retain until `tier2` no longer depends on `SemanticError`.
- `src/tier2/`: retained; the gate path is active and non-gate lifecycle treatment remains a separate bounded move.

A supported-target `cfg` reachability check remains a MOD-03 acceptance predicate. This audit does not claim those files are safe to delete.

## MOD-NOTE collection

GitHub PR bodies were queried live with `gh pr list --state all --limit 300`. Result: **0** `MOD-NOTE:` items found. This is a measured empty result, not an assumption that no historical discussion exists outside PR bodies.

## Confirmed target map

The plan's five-layer target is accepted as the working map, subject to cycle-break decisions in MOD-04:

1. **Entry/CLI:** thin `main.rs` and binary-only `cli/`.
2. **Language front end:** `lexer/`, `parser/`, AST/HIR façades.
3. **Semantic authority:** `semantic_gate/`, including the only constructor for `ValidatedHir`.
4. **Backend:** `codegen/` and target policy modules.
5. **Foundations/edge:** `span`, `messages`, `types`, `layout`, `abi`, `naming`, OS/FFI edges.

The following plan amendments are confirmed for the next PRs:

- Entry-gate path is mapped to the accepted Stage-B closure records above.
- `size-exception` is valid only with a passing `verify_move_only.py` result and edit commits no larger than 500 changed lines.
- One module graph precedes library-driver extraction.
- Quarantine precedes broad splits.
- Dependency-cycle removal precedes file moves.
- `ValidatedHir` removes the production double-validation path while preserving defensive wrappers for existing callers.
- `CodegenBackend` remains contract-only during MOD-BC; no unused adapter is added.
- The keyword alias source is documented and deferred as a behavior PR.
- Legacy release names are removed in MOD-LV1/MOD-LV2 before moves.
- The three approved large-function decompositions remain separate edit PRs.

## MOD-00 acceptance

- [x] Measurement script committed in the candidate.
- [x] Machine-readable module inventory generated and JSON-validated.
- [x] Post-Stage-B HEAD recorded.
- [x] Entry-gate path contradiction mapped without rewriting historical evidence.
- [x] Five reciprocal dependency pairs recorded.
- [x] Reachability/quarantine candidates recorded without deletion.
- [x] Live GitHub `MOD-NOTE:` collection performed.
- [x] Target map and owner amendment recorded.

MOD-00 does not claim the complete MOD-BC track is ready to close. MOD-01 must establish the equivalence corpus, baseline and ratchet before any source move.

## Addendum (MOD-00b)

This append-only addendum supersedes the earlier current-state statements listed below for current MOD-BC governance; historical audit bytes above remain unchanged.

- **E5 — post-merge CI:** CI run `#515` / run `49723701990` on head `a10be6dcb9935e48179ae9b6817838ab1e788ef3` concluded `success`: https://github.com/msa-studio/logicodex/actions/runs/49723701990
- **E6 — off-machine evidence copy:** E6: VERIFIED in PR #198 (https://github.com/msa-studio/logicodex/pull/198#issuecomment-7772999916) by the implementation agent under `OD-MOD-BC-E6-DELEGATION-01` revision 2, gh account `msa-studio`. Off-machine copy: GitHub draft release `evidence-stage-b-20261216` (id `484813883`); SHA-256 `24eb3a7446970b859c7122d8175f306e457d93e562a3b09b81473b8850c4f40d`, 45,133,350 bytes, 109 regular files and 24 directories (133 tar entries), `ARCHIVE-MANIFEST.json` SHA-256 `137a2948fee1df2f22fcffe2ff59d1ea280d0993b329f6cb4008fc07ef5c1144`, verified by download. The "separate storage" backup in `stage-b-evidence-index-20261216.json` is on the same host (`/mnt/d`); this draft is the off-machine copy. The index field `archive_member_count_observed: 109` counts regular files, not tar entries.
- **Malay review:** `dict/lang/ms.review.json` is `status: REVIEWED` with `pending: []`.
- **Inventory correction:** for the measured `a10be6d` source, the `main.rs` row names `compile_v130_pipeline`; the inventory JSON is correct.
- **Superseding layer map:** MOD-13 fitness rules follow the five layers in work-order Part I.4: L0 `span`/`messages`; L1 `ast`/`hir` model/`types`+`layout`/`abi`/`naming`; L2 pipeline stages; L3 `driver`; L4 binary.

The following authority boundaries remain unchanged: `semantic_gate` is the sole Meaning Authority; HIR is the canonical execution path; LLVM is the sole production backend; `semantic.rs::Analyzer` remains `LegacyReferenceOnly`; `LayoutEngine` remains the sole target-sensitive layout authority; Community semantics do not receive private Enterprise semantics; Dormant/FutureReserved code must not activate silently; unsupported behavior fails closed; and no architecture, ABI, backend, or ownership change is authorized without the applicable RFC/owner approval.
