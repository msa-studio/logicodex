# Stage B R7 — native-evidence qualification plan (planning only)

Evidence classes: `PLANNING_ARTIFACT_NOT_EXECUTION`, `NOT_NATIVE_LOGICODEX_EXECUTION`.

**This is a native-evidence plan only.** No native execution happened or is
performed by this package: it does not build or run the compiler, cargo, or
LLVM. **No production implementation** is proposed or authorized
(`production_implementation_authorized` is `false` in
`docs/governance/stage-b-memory-research-mandate.json`). **No model
selection**, ranking, scoring or elimination of M00/M13/M14/M15. **No Stage B
closure.** No hard gate passes or fails. OD-RFP-1 (= OD-MEM-4) stays
`UNRESOLVED_OWNER_CONTROLLED`. Python standard library only, deterministic,
disposable. Removal: delete this directory; nothing else references it.

Baseline: `origin/main` `6c0639e95ea5984414cb2472ed36631ad5a7a18e` (merged R6
architecture-options package). It imports nothing from `src/` or sibling
prototypes; it only checks that the paths it cites exist.

## Layout

| Path | Role |
|---|---|
| `plan.py` | Lanes NQ-01..NQ-10, blockers, gate-order graph, gate maps, validator |
| `runner.py` | Build, validate, rerun-equality check, JSON output, exit code |
| `tests/` | `unittest` coverage (32 tests) |

## Run

```
python3 research/prototypes/native_evidence_plan/runner.py --out /home/msastudio/.hermes/cache/scratch/r7-native-evidence-plan-20261201.json
python3 -m unittest discover -s research/prototypes/native_evidence_plan/tests \
    -t research/prototypes/native_evidence_plan
```

Without `--out` the JSON goes to stdout. Exit 1 if lane IDs are not exactly
NQ-01..NQ-10, a status is outside `NOT_TESTED` / `PARTIAL_HOST_EVIDENCE` /
`BLOCKED_OWNER_DECISION`, a PASS/FAIL-style token appears, gate mappings differ
from the fixed map, a cited source path is missing, a proposed probe location
already exists, required gate-order edges are missing or cyclic, a
ranking/recommendation/selection key appears, disposition non-claims change, or
a rerun differs. Output is key-sorted JSON, no timestamps.

## Lanes

| Lane | Dimension | Gates | Status |
|---|---|---|---|
| NQ-01 | semantic_gate routing | DS-1, HG-1 | NOT_TESTED |
| NQ-02 | HIR canonical representation | DS-1, HG-1 | NOT_TESTED |
| NQ-03 | LayoutEngine target propagation | DS-4, HG-4 | PARTIAL_HOST_EVIDENCE |
| NQ-04 | LayoutEngine checked arithmetic | DS-4, HG-4, DS-6, HG-6 | PARTIAL_HOST_EVIDENCE |
| NQ-05 | LLVM lowering | DS-2, HG-2 | NOT_TESTED |
| NQ-06 | ABI | DS-2, HG-2, DS-4, HG-4 | NOT_TESTED |
| NQ-07 | freestanding zero-runtime | DS-2, HG-2 | NOT_TESTED |
| NQ-08 | deterministic checked failure | DS-6, HG-6 | BLOCKED_OWNER_DECISION |
| NQ-09 | ownership / aliasing / lifetime / safety | DS-3, DS-5, DS-7 and HG-3, HG-5, HG-7 | PARTIAL_HOST_EVIDENCE |
| NQ-10 | host-vs-native parity | DS-1..DS-7, HG-1..HG-7 | PARTIAL_HOST_EVIDENCE |

Every lane applies to M00, M13, M14 and M15 and records: evidence class,
prerequisite sources to inspect, a proposed disposable probe location under
`research/prototypes/native_evidence_plan/_proposed_probes/` (not created),
command contract, expected observable evidence, acceptance predicate, failure
classification, rollback/disposal, blockers and `execution_state:
NOT_EXECUTED`. Acceptance predicates are defined, never evaluated.
`PARTIAL_HOST_EVIDENCE` refers only to earlier host simulations (R2/R3/R5), not
native evidence.

## Blockers

`BLK-OD-RFP-1` (OD-RFP-1 / OD-MEM-4), `BLK-PRODUCTION-AUTH`,
`BLK-NATIVE-ARTIFACT` (no `target/` build artifact observed at this baseline;
toolchain availability unconfirmed), `BLK-OD-FIRST-SLICE` (OD-MEM-5, HG-7),
`BLK-F-LO-001` (`LayoutEngine::new` ignores the supplied target). F-LO-001 and
F-LO-002 are not fixed here.

## Gate-order graph

Constraints only, not a ranking: common-foundation lanes (NQ-01..NQ-08) precede
`CANDIDATE_NATIVE_QUALIFICATION_START`, which precedes NQ-09 and NQ-10;
NQ-01 → NQ-02 (semantic gate before HIR); NQ-02 → NQ-05 (HIR before LLVM);
NQ-03 → NQ-06 and NQ-05 → NQ-06 (target layout before ABI);
OD-RFP-1 → NQ-08 → `IDENTITY_CLOSURE` (failure policy before deterministic
identity closure), with `IDENTITY_CLOSURE` before NQ-09.

## Limitations

- Command contracts are templates; flag names and test targets must be confirmed
  from source by whoever executes them under a separate authorization.
- Failure classes are triage labels, not scores.
- Execution needs an owner-authorized bounded plan; none exists.
