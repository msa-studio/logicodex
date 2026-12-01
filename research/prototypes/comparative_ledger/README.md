# Stage B R5 — comparative evidence ledger (host reference only)

Evidence classes: `HOST_REFERENCE_EXPERIMENT`, `NOT_NATIVE_LOGICODEX_EXECUTION`.

**This is the R5 comparative evidence ledger only. It is not a recommendation,
selection, ranking, scoring, elimination, or hard-gate result.** No dimension
carries a number; no candidate is declared viable or passing. Production
memory-model selection, implementation, and Stage B closure remain NOT
AUTHORIZED. Python standard library only, deterministic, disposable. Removal:
delete this directory; nothing else references it.

Baseline: `origin/main` `8056dbea5ac2cf16c5138ae01a023b074699046d` (merged R3
falsification and R4 D9 compatibility artifacts). It imports nothing from
`src/` or the sibling prototypes; it runs their runners as subprocesses and
reads their JSON stdout as evidence snapshots (no JSON outputs are committed).

## Layout

| Path | Role |
|---|---|
| `evidence.py` | Raw evidence index from R2 common controls, memory_models prototype, R3, R4 |
| `ledger.py` | Rows (M00 control, M13, M14, M15), dimension cells, DS/HG placeholders, validator |
| `runner.py` | Build, validate, rerun-equality check, JSON output, exit code |
| `tests/` | `unittest` coverage (36 tests) |

## Run

```
python3 research/prototypes/comparative_ledger/runner.py [--out ledger.json]
python3 -m unittest discover -s research/prototypes/comparative_ledger/tests \
    -t research/prototypes/comparative_ledger
```

Exit 1 if schema, candidate ids, forbidden aggregate/ranking keys, evidence
references, or rerun equality fail. Output is key-sorted JSON, no timestamps.

## Ledger structure

- `rows[]`: `M00`, `M13`, `M14`, `M15`. Each has `dimensions` (11) and
  `hard_gates` (`DS-1..DS-7`, `HG-1..HG-7`).
- Dimensions: safety, semantic_cost, HIR_cost, runtime_cost, memory_overhead,
  freestanding, expressiveness, hybrid_compatibility, target_layout,
  failure_policy, evidence_status.
- Every cell: `status`, `evidence_refs` (`path` plus exact `scenario_ids`),
  `finding`, `limitation`. Dimension statuses: `OBSERVED_HOST_EVIDENCE`,
  `PARTIAL_HOST_EVIDENCE`, `NOT_TESTED`, `BLOCKED_OWNER_DECISION`,
  `NOT_APPLICABLE` (declared, currently unused).
- Gate cells use only `NOT_TESTED`, `PARTIAL_HOST_EVIDENCE`,
  `BLOCKED_OWNER_DECISION`. A gate cell is `PARTIAL_HOST_EVIDENCE` only when a
  host scenario tagged with that gate is attributable to the candidate
  (attribution rules in `ledger.r3_candidates`; scenarios the simulator
  reported as `UNSUPPORTED_MECHANISM` are excluded). Simulation is never
  converted into PASS or FAIL.
- `common_control_gate_evidence`: R2 control scenarios by gate tag. They are
  candidate-independent and are deliberately not attributed to any row.
- `raw_evidence_index`: per source, exact runner/test paths, static test counts,
  scenario counts and IDs with source file, F1/F2/F3/F5/F6/F8 statuses and
  outcome classes (R3), compatibility status counts (R4).

## Observed advantages and limitations (host evidence only)

- **M13**: second-class reference rule rejected 5 unsafe and accepted 3 safe F3
  patterns, but also rejected 3 safe ones (false positives); no handle or shared
  ownership support in the simulator. Affine two-state collapse diverged from
  the three-state domain in 6 F2 scenarios (all candidates share affine).
- **M14**: naive generation wraparound admitted stale handles (4 F5 scenarios);
  retirement admitted none within a small bound but loses slot capacity.
- **M15**: counter wrap and a missing retain produced early-free or resurrection
  outcomes; cycles leaked without a safety violation; promotion fails under the
  freestanding profile label (`PROFILE_NO_ALLOCATOR`).
- **M00**: defined as a control only; no scenario for it exists, so every cell
  is `NOT_TESTED`.
- Not ranked: these are different kinds of observations over different
  experiments and say nothing about relative merit.

## Missing native evidence

No HIR, `semantic_gate`, `LayoutEngine`, LLVM, freestanding build, wall-clock
or byte-level data exists. Host counters are operation counts. R2 layout
scenarios use synthetic descriptors and are not candidate evidence. R4 rows
`CM.M13`, `CM.M14`, `CM.M15`, `CM.M14_RA`, `CM.M15_RA`, `CM.POOL_HANDLE` are
`HYPOTHESIS_NOT_TESTED`.

## OD-RFP-1 unresolved

Runtime failure policy and registered failure identities are an owner decision
(`OD-RFP-1`, `UNRESOLVED`). `failure_policy`, `DS-6` and `HG-6` are therefore
`BLOCKED_OWNER_DECISION` for every row, even though host scenarios show
deterministic, distinct prototype-local failure categories.

## Next evidence required

See `next_evidence_required` in the JSON: OD-RFP-1 decision; native HIR
representation; LayoutEngine layout of handles/headers/regions; LLVM and
freestanding evidence; measured native runtime and memory cost; HG-7 first
slice; dependency/generics boundary; an executed M00 control; hybrid candidate
evidence beyond boundary rows.
