# C0 corpus — frozen baseline subset

Evidence class: `FROZEN_BASELINE_SUBSET`. Research artifact for the
[C1/C2 plan](../../../docs/architecture/stage-b-memory-c1-c2-native-execution-plan.md).
It validates the owner-directed M13 core + M00 freestanding policy; it does not
compare or select models.

**This is not a claim that M13 is implemented.** No candidate has been run, no
native benchmark data exists, and no production syntax or selector exists.

## Contents

| File | Role |
|---|---|
| `manifest.json` | 12 baseline cases (path, SHA-256, source category, baseline command, expected exit/stdout/stderr, memory-intent tags) and 8 deferred probes. Canonical sorted JSON |
| `validate_manifest.py` | Stdlib-only checker: exact case IDs and paths, hashes, sorted serialization, no secrets, 8 deferred cases, HG-7 `NOT_YET_EVALUATED` |

## Baseline subset

12 existing `examples/*.ldx` files, referenced in place (not copied). Expected
results were observed from a hosted Linux x86_64 build of the unmodified
compiler (compile exit 0, run exit 0, empty stderr). They record baseline
behavior only; e.g. `01c_boolean` prints `0` and `257`, recorded as observed,
not endorsed.

## Deferred cases

8 model-specific probes have status `DEFERRED_PENDING_M13_SYNTAX_OR_POLICY`:
move, use-after-move, maybe-moved branch/loop, nested region, temporary region
escape, scoped reference storage/return, string ownership/allocation,
array-capacity overflow. No source, hash, or result is invented for them.
String cases stay deferred and HG-7 stays `NOT_YET_EVALUATED` until the
candidate stage.

## Run

    python3 research/prototypes/c0_corpus/validate_manifest.py

Exit 0 = PASS. A changed example file or manifest hash exits 1. Any change to
the corpus after the first candidate run invalidates prior results.

Removal: delete this directory; only the plan references it.
