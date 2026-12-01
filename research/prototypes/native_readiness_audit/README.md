# Stage B R8 — native-evidence readiness audit (static source audit only)

**No native execution happened or is performed by this package.** It reads
Logicodex source files as text. It does not build or run the compiler, cargo, or
LLVM, and it produces no native evidence (`native_execution_performed` is
`false`). **No production implementation** is proposed or authorized. **No
memory-model selection**, ranking, scoring, elimination or recommendation of
M00/M13/M14/M15. **No Stage B closure.** No DS/HG hard gate passes or fails.
OD-RFP-1 (= OD-MEM-4) stays `UNRESOLVED`. F-LO-001 and F-LO-002 are observed,
not fixed. An observed flag in source is not proof the command works.

Python standard library only, deterministic, disposable. Removal: delete this
directory; nothing else references it. Baseline commit:
`84409c36b0261f6b4b5de3d02a06548abd912b16` (R7 plan merged).

## What it does

For each R7 lane NQ-01..NQ-10 it records source anchors (`path`, `line`,
`symbol`), existing test anchors, which R7 command flags are actually present in
the `src/main.rs` clap region, the observed (non-adopted) CLI surface, the
missing prerequisite, and a single derived readiness status. The validator
re-reads each cited line and fails if the symbol is not there.

Key observations (static): of 13 flag claims, only `--target` is in source, and
its value is a target name, not a triple. R7's `--emit-diagnostics`,
`--dump-hir`, `--emit-llvm-ir`, `--freestanding`, `--emit-obj` are not CLI
flags; observed alternatives (`compile --emit-ir`, `--object-only`, `check`) are
recorded as surface only. R7 also used `.lod`, while source requires `.ldx`.

## Layout

| Path | Role |
|---|---|
| `audit_data.py` | Static lane data, flag claims, anchors, findings, non-claims |
| `audit.py` | Builder, anchor/flag checker, validator, R7 cross-check (read-only) |
| `runner.py` | Build, validate, rerun-equality check, JSON output, exit code |
| `tests/test_audit.py` | `unittest` coverage (33 tests) |

## Status vocabulary

`OBSERVED_SOURCE_ANCHOR`, `COMMAND_CONTRACT_UNVERIFIED`,
`PARTIAL_HOST_EVIDENCE`, `BLOCKED_OWNER_DECISION`, `NOT_TESTED`. Derived from
`command_contract_status` by `audit.derive_status`. Current counts:
COMMAND_CONTRACT_UNVERIFIED 7, PARTIAL_HOST_EVIDENCE 2 (NQ-09, NQ-10),
BLOCKED_OWNER_DECISION 1 (NQ-08). These are readiness descriptions, not gate
results. PASS/FAIL-style tokens and ranking/selection-style keys are rejected.

## Run

```
python3 -B research/prototypes/native_readiness_audit/runner.py \
    --out /home/msastudio/.hermes/cache/scratch/r8-native-readiness-audit-20261201.json
python3 -B -m unittest discover -s research/prototypes/native_readiness_audit/tests \
    -t research/prototypes/native_readiness_audit
```

Without `--out` the JSON goes to stdout. Exit 1 if lane IDs are not exactly
NQ-01..NQ-10, a status is outside the vocabulary or inconsistent with its
contract, an anchor symbol is not on its cited line, a flag is marked verified
but is absent from the CLI source, a lane is marked executable, a forbidden
key/token appears, disposition non-claims change, proposed commands differ from
the R7 plan, or a rerun differs. Output is key-sorted JSON with no timestamps.
