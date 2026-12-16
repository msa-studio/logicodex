Operative text: `docs/governance/mod-bc-work-order-a-mod-1.md`. This file is a summary; where they differ, the work order wins.
# MOD-BC Owner Amendment A-MOD-1

**Decision record:** `OD-MOD-BC-A-MOD-1`
**Date:** 2026-12-16
**Repository baseline:** `a10be6dcb9935e48179ae9b6817838ab1e788ef3`
**Track:** MOD-BC, MOD-00

## Decision

The owner-approved MOD-BC execution plan is adopted as the operative amendment to the 2026-12-04 modularization gate. Stage B is closed; the accepted D19 technical verdict remains valid. MOD-BC may proceed only within the bounded sequence and guardrails in the execution plan.

This amendment changes planning/governance records only. It does not change production semantics, reopen MEM-B or CPB-3 qualification, rewrite Git history, or authorize merge/release.

## Decisions

### D-MOD-1 — Entry gate evidence mapping

The stale `docs/governance/stage-b-closure.json` reference maps to:

- `docs/governance/stage-b-memory-track-closure.json`
- `docs/governance/stage-b-d19-final-audit-20261216/`
- `docs/governance/stage-b-owner-decision-od-stage-b-final-acceptance-01.md`
- `docs/architecture/compiler-api-freeze.md`
- `docs/governance/stage-b-known-lowering-gaps.json`
- `dict/lang/ms.review.json`

The current closure record is `CLOSED`, known lowering gaps are empty, and the owner acceptance record is present. The complete measured evidence is recorded in `docs/architecture/module-inventory.json` and `docs/architecture/modularization-audit.md`.

### D-MOD-2 — Move-only size gate

Move-only commits may use the existing `size-exception` label only when `scripts/dev/verify_move_only.py` passes on every move commit and edit commits remain at or below 500 changed lines. Gatekeeper itself is unchanged.

### D-MOD-3 — Quarantine disposition

`src/net/` and the two unwired OS files move to `research/quarantine/` with provenance and lifecycle documentation in MOD-03; they are not deleted. `semantic` remains until `tier2` no longer requires `SemanticError`. `tier2` remains active, with non-gate lifecycle notes. Any deletion requires a later explicit decision.

### D-MOD-4 — Codegen backend contract

`codegen_contract::CodegenBackend` remains contract-only during MOD-BC. The LLVM compiler does not receive an unused adapter. Revisit at FUT-40 when a second backend is actually authorized.

### D-MOD-5 — Keyword aliases

`lexer::default_aliases()` remains behaviorally unchanged during MOD-BC. MOD-06 documents the duplicate source and defers moving aliases into `dict/` to a separate behavior PR with an explicit `--dict` semantics decision.

### D-MOD-6 — Large-function decomposition

Only these functions are decomposed, each in a separate edit PR after its subsystem move:

- `parser::primary`
- `hir::lower_expr`
- `codegen::emit_hir_expr`

No other large-function decomposition is included in MOD-BC.

### D-MOD-7 — Single production validation

Production compilation may validate once after `ValidatedHir` and pass that type to `compile_validated`. Existing plain-HIR entry points remain defensive wrappers so direct library callers and existing tests preserve their behavior and diagnostics.

### D-MOD-8 — Legacy release naming

Remove legacy release names from active code and CLI before file moves:

- rename `CompilerPipeline::V130` to `CompilerPipeline::Hir`;
- rename `compile_v130*` and related private helpers to behavior-based names;
- remove the retired `compile_v130` stub and constant;
- remove `--pipeline` and its `FromStr` surface;
- rename `v130-check` to `self-check`;
- update required tests, fuzz callers, catalogs and changelog entries;
- leave archive/provenance zones untouched.

The CPB-3 type and `with_pipeline` paths remain frozen; the variant rename is recorded as a CPB-3 clarification, not a semantic change.

## Guardrails

1. One PR, one subsystem, one change kind.
2. Equivalence output remains byte-identical except the explicitly approved CLI naming changes.
3. Dependency ratchet may remove edges but may not add one.
4. CPB-3 and test-visible paths remain available through façade re-exports.
5. No new crate, trait object, plugin, feature flag or runtime dependency.
6. Visibility only narrows unless a frozen boundary requires otherwise.
7. Each PR records build, incremental build, binary-size and corpus-time measurements.
8. PR bodies list touched modules, ownership, move-only output, ratchet diff and measurements.
9. Stop on any behavior change, frozen-path break, unresolved cycle requiring semantic change, or scope expansion.

## MOD-00 evidence

- `docs/architecture/modularization-audit.md`
- `docs/architecture/module-inventory.json`
- `scripts/dev/mod_00_readiness.py`

The amendment is effective for MOD-00 and its dependent PRs. It does not by itself authorize MOD-01 implementation outside the approved file scope, and it does not authorize merge.
