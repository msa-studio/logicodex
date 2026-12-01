# Stage B R4 — multi-mechanism compatibility matrix (host reference artifact)

Evidence classes: `D9` research evidence, `HOST_REFERENCE_EXPERIMENT`,
`NOT_NATIVE_LOGICODEX_EXECUTION`.

Python standard-library-only, deterministic. This is D9 research evidence only:
not Logicodex execution, and not an HIR, `semantic_gate`, `LayoutEngine`, or
LLVM artifact. Those boundaries are preserved; nothing here defines meaning,
layout, or lowering. Every compatibility result below is a **host-simulation
finding** about the R3 F8 simulator. No row is production-compatible, and no
mechanism or model is selected, ranked, scored, or eliminated. Production
memory-model selection and Stage B closure remain NOT AUTHORIZED.
Removal: delete this directory; nothing references it.

Baseline: `origin/main` `e6976ec7ecd2169d059771a8390a96ee27c69c39` (merged
M13/M14/M15 host reference, R2 common controls, R3 falsification harness).

## Layout

| Path | Role |
|---|---|
| `semantics.py` | 8 semantic dimensions and 7 mechanisms, defined separately (`serves` links are definitional, not evidence) |
| `matrix.py` | Matrix rows plus snapshots of the F8 scenario outcomes they cite |
| `runner.py` | Builds key-sorted JSON; validates schema, ids, fields, statuses, live F8 outcomes, rerun equality |
| `tests/` | `unittest` coverage (29 tests) |

## Run

```
PYTHONDONTWRITEBYTECODE=1 python3 research/prototypes/compatibility_matrix/runner.py [--out matrix.json]
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s research/prototypes/compatibility_matrix/tests -t research/prototypes/compatibility_matrix
```

The runner exits 1 on a schema or field error, duplicate row id, status not
derivable from the cited scenarios, a cited F8 scenario that is missing or whose
outcome differs from the snapshot (it imports the merged R3 `f8_boundaries.py`
read-only), unsorted output, or a differing rerun. Output has no timestamps.

## Row fields

`semantic_contract` (dimension ids), `mechanisms` (mechanism ids), `boundary`,
`observed_host_status`, `evidence_source`, `safety_condition`,
`failure_condition`, `profile_restriction`, `hidden_authority_risk`,
`native_status` (always `NOT_NATIVE_LOGICODEX_EXECUTION`), `disposition`, plus
`observed_scenarios` (exact F8 ids, outcome, `ALLOWED`/`REJECTED`) and
`related_rows`.

`observed_host_status` is derived only from the F8 scenarios a row cites:
`HOST_OBSERVED_COMPATIBLE` (all allowed), `HOST_OBSERVED_BLOCKED` (all
rejected), `HOST_OBSERVED_MIXED` (both), else `HYPOTHESIS_NOT_TESTED`. The R3
README is cited for context and limitations only; it adds no status.

## Matrix (12 rows: 6 `HOST_OBSERVED_MIXED`, 6 `HYPOTHESIS_NOT_TESTED`)

| Row | Status | F8 scenarios |
|---|---|---|
| `CM.M13`, `CM.M14`, `CM.M15` | `HYPOTHESIS_NOT_TESTED` | none (F8 tests boundaries, not composed models) |
| `CM.M13_GR` | `HOST_OBSERVED_MIXED` | `F8.handle_resolve.*`, `F8.handle_take.*` |
| `CM.M13_OPTIONAL_RC` | `HOST_OBSERVED_MIXED` | `F8.owned_to_shared.*`, `F8.shared_to_owned.*`, `F8.round_trip.*` |
| `CM.M14_RA`, `CM.M15_RA` | `HYPOTHESIS_NOT_TESTED` | none |
| `CM.STACK_REGION` | `HOST_OBSERVED_MIXED` | `F8.stack_to_region.*` |
| `CM.REGION_VALUE` | `HOST_OBSERVED_MIXED` | `F8.region_to_value.*` |
| `CM.OWNED_SHARED` | `HOST_OBSERVED_MIXED` | `F8.owned_to_shared.*`, `F8.shared_to_owned.*`, `F8.round_trip.*` |
| `CM.HANDLE_BORROW` | `HOST_OBSERVED_MIXED` | `F8.handle_resolve.*` |
| `CM.POOL_HANDLE` | `HYPOTHESIS_NOT_TESTED` | none |

Exact scenario ids are in the JSON. "Mixed" means the boundary works under
stated conditions and is rejected under others; it is not a partial score.

## Incompatible / blocked boundaries observed (F8, host simulation)

- `F8.stack_to_region.full.freestanding`, `F8.stack_to_region.unbounded.freestanding`: `REGION_FULL`.
- `F8.region_to_value.region_ref_escape`: `REGION_ESCAPE`; `F8.region_to_value.after_reset`: `REGION_RESET_STALE`.
- `F8.owned_to_shared.freestanding`: `PROFILE_NO_ALLOCATOR`; `F8.owned_to_shared.second_promotion`: `USE_AFTER_MOVE`.
- `F8.shared_to_owned.not_unique`, `F8.round_trip.second_holder`: `NOT_UNIQUE` (owned<->shared blocked while a second holder exists).
- `F8.handle_resolve.stale`, `F8.handle_take.stale`: `STALE_HANDLE`; `F8.handle_resolve.alias_conflict`: `ALIAS_CONFLICT` (handle<->borrow blocked while a mutable borrow is outstanding).

Failure categories and profile names (`FREESTANDING_OWNER_STORAGE`,
`HOSTED_ALLOCATOR`) are prototype-local labels, not registered failure
identities or defined Logicodex profiles.

## NOT_TESTED

- Composed M13, M14, M15 models; M13 with GR or optional RC as whole programs.
- Generational handles over region storage (`CM.M14_RA`) and shared cells in a region (`CM.M15_RA`).
- Fixed-capacity pool exhaustion behind handle slots (`CM.POOL_HANDLE`).
- Second-class references against region, shared, or pool boundaries.
- Concurrency and atomics; real handle, counter, and generation widths; layout via `LayoutEngine`.
- Weak references, cycle collection, generics, strings, arrays.
- Any LLVM, optimizer, compiler, or native Logicodex behavior.

## Limitations

- Statuses reflect only the scenarios F8 happens to contain; absence of a blocked scenario is not evidence of compatibility.
- F8 expectations are literals for intended simulated behavior; matching shows self-consistency, not soundness.
- The `serves` links in `semantics.py` are design statements, not evidence.
- `hidden_authority_risk` records where adopting a result would silently create authority (failure identities, profiles, layout) that this artifact does not hold.
- No benchmark, ranking, or aggregate score is produced; `status_counts` is a tally of row statuses only.
