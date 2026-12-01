# Stage B R6 — architecture options and owner decision package (host reference only)

Evidence classes: `HOST_REFERENCE_EXPERIMENT`, `NOT_NATIVE_LOGICODEX_EXECUTION`.

**This is architecture synthesis and owner decision preparation only. It is not
an owner decision, not a production plan, and not a recommendation, selection,
ranking, scoring or elimination of any option.** No hard gate passes; no option
is declared viable. OD-RFP-1 remains owner-controlled and `UNRESOLVED`.
Stage B closure and implementation remain NOT AUTHORIZED. Python standard
library only, deterministic, disposable. Removal: delete this directory;
nothing else references it.

Baseline: `origin/main` `3071e34b2c91c58df97e687b515c0d7ef8fac446` (merged
R2/R3/R4/R5 research). It imports nothing from `src/` or sibling prototypes; it
runs the R5 ledger runner as a subprocess to carry hard-gate statuses.

## Layout

| Path | Role |
|---|---|
| `options.py` | Options A-F, evidence map (R0-R5), owner decision items (static data) |
| `package.py` | Build, gate-status carry-over, validator |
| `runner.py` | Build, validate, rerun-equality check, JSON output, exit code |
| `tests/` | `unittest` coverage (31 tests) |

## Run

```
python3 research/prototypes/architecture_options/runner.py [--out package.json]
python3 -m unittest discover -s research/prototypes/architecture_options/tests \
    -t research/prototypes/architecture_options
```

Exit 1 if schema, option IDs (exactly A-F), required decision IDs, forbidden
ranking/recommendation/selection keys or status tokens, evidence paths, gate
statuses, OD-RFP-1 status, or rerun equality fail. Output is key-sorted JSON,
no timestamps.

## Contents

- **Options A-F** (research options only): A single restricted semantic model;
  B unified semantics + multiple storage policies; C unified semantics +
  selective dynamic safety; D unified semantics + selective shared ownership;
  E profile-aware multi-mechanism; F novel Logicodex architecture. Each records
  semantic foundation, compatible mechanisms, profile implications, supporting
  evidence refs, strongest blockers, known risks, deferred questions, evidence
  confidence and disposition (`RESEARCH_OPTION_ONLY`, `NEEDS_NATIVE_EVIDENCE`,
  `BLOCKED_OWNER_DECISION`, `NOT_TESTED`). A disposition describes the state of
  evidence for that option; it is not a ranking and differs between options
  because their evidence differs, not because of merit.
- **Owner decisions**: unified semantic foundation, default
  ownership/access/allocation, optional dynamic safety/shared ownership, target
  layout, HIR, failure policy (`OD-RFP-1`), first-slice scope/budget, deferred
  mechanisms. Each has options, evidence refs, tradeoffs, risks,
  consequence_of_choice, consequence_of_deferral, confidence and status. None is
  resolved.
- **Evidence map**: R0 baseline, R1 source audit and RFC, R2 common controls and
  memory_models, R3 falsification, R4 compatibility matrix, R5 ledger, each with
  observed host findings and missing native evidence.
- **Hard-gate status**: DS-1..DS-7 and HG-1..HG-7 from the R5 ledger, combined
  conservatively across rows into `NOT_TESTED`, `PARTIAL_HOST_EVIDENCE` or
  `BLOCKED_OWNER_DECISION`. Never PASS or FAIL.

## Limitations

- Option definitions are research descriptions written for this package; A-E
  overlap by design and F has no definition or experiment.
- Evidence is host simulation over small bounded models and operation counts.
  It is not compiler proof and carries no wall-clock or byte-level data.
- Evidence confidence labels are qualitative (`LOW_HOST_ONLY`, `VERY_LOW`,
  `NONE`) and are not scores.
- Refs name files, not exact scenario IDs; R5 holds the scenario-level index.
- R1 layout defects F-LO-001/F-LO-002 affect every option and are not fixed.

## Next evidence needed

See `next_evidence_required` in the JSON: OD-RFP-1 decision; OD-MEM-5 budget and
HG-7 first slice; native HIR representation; LayoutEngine layout of
handles/headers/regions; LLVM and freestanding evidence; measured native cost;
an executed M00 control; hybrid combination evidence; a falsifiable first
experiment for option F.
