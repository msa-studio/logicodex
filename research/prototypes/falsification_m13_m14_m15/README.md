# Stage B R3 — falsification experiments for M13 / M14 / M15 (host reference harness)

Evidence classes: `HOST_REFERENCE_EXPERIMENT`, `NOT_NATIVE_LOGICODEX_EXECUTION`.

Isolated, disposable, Python standard-library-only, deterministic. Not production
code, not Logicodex execution, and not an HIR, `semantic_gate`, `LayoutEngine`,
or LLVM artifact. Production memory-model selection and implementation, and
Stage B closure, remain NOT AUTHORIZED. **No result here ranks, scores,
selects, or eliminates any memory-model candidate.** Removal: delete this
directory; nothing else references it.

Baseline: `origin/main` `2139547fec2f4df6c2853f1340ef588baaef2231` (R2 common
controls and the M13/M14/M15 host prototype). This harness reuses their
concepts (scenario + literal expectation, JSON runner, determinism rerun) but
imports nothing from `memory_models/`, `common_controls/`, or `src/`.
Hypotheses follow the "Falsification experiments" list in
`research/prototypes/memory_models/README.md`.

## Layout

| Path | Role |
|---|---|
| `scenario.py` | Scenario record and evidence classes |
| `f1_mvs_copy.py` | F1 copy cost: naive deep copy, move, destination-style, copy elision; counters only |
| `f2_affine.py` | F2 affine state analysis over tiny control-flow cases (`HOST_MODEL_NOT_COMPILER_PROOF`) |
| `f3_refs.py` | F3 second-class reference rule, classified against a literal ground truth |
| `f5_generations.py` | F5 reduced-width generational slot table, wrap vs retire, bounded exhaustive search |
| `f6_refcount.py` | F6 reference counting with explicit op counts, safety vs leak oracle |
| `f8_boundaries.py` | F8 boundary transitions with ownership, copy/move, failure, profile dependency |
| `falsify_runner.py` | Runs all scenarios twice, emits key-sorted JSON, exit code |
| `tests/` | `unittest` coverage (45 tests) |

## Run

```
python3 research/prototypes/falsification_m13_m14_m15/falsify_runner.py [--out results.json]
python3 -m unittest discover -s research/prototypes/falsification_m13_m14_m15/tests \
    -t research/prototypes/falsification_m13_m14_m15
```

Set `PYTHONDONTWRITEBYTECODE=1` to avoid `__pycache__`. The runner exits 1 on
any actual/expected mismatch, duplicate scenario id, an experiment with no
scenarios, or a differing repeat run. Output has no timestamps. Current run:
104 scenarios (F1 20, F2 30, F3 11, F5 12, F6 10, F8 21), 0 mismatches.

## Falsification status (host simulation only)

| Exp | Status | Finding |
|---|---|---|
| F1 | `LIMITATION_DEMONSTRATED` | Naive cost is `n*k` element copies (`8*n*k` bytes). Move, destination-style, and elision remove copies only while the source is dead at each boundary; with all sources live elision equals naive. Counters only. |
| F2 | `LIMITATION_DEMONSTRATED` | Folding `{owned,moved}` into two states diverges from the three-state domain on branch joins and loops (a maybe-moved use is wrongly accepted or the drop obligation is wrong). `DROP_FLAG_REQUIRED` exists only in the three-state domain. |
| F3 | `FALSIFIED_FOR_PATTERN` | No accepted-unsafe case. Safe programs that store or return a borrow are rejected (`REJECT_SAFE_FALSE_POSITIVE`); whole-place granularity also rejects disjoint fields. Those patterns need another mechanism or a rule extension. |
| F5 | `FALSIFIED_FOR_PATTERN` | Naive wraparound admits a stale handle (counterexample trace recorded). Retirement admitted none within the stated bounds, at the cost of permanent slot loss and deterministic `EXHAUSTED`. |
| F6 | `LIMITATION_DEMONSTRATED` | Cycles leak with no safety violation. A missing counted retain frees early. Wrapping counters produce state/counter resurrection; the harness does not claim an observed use-after-free for underflow without a subsequent dereference. Rejecting overflow/underflow is safe. |
| F8 | `BOUNDARY_COSTS_RECORDED` | Each boundary yields a distinct copy/move/promote/resolve or failure outcome; region capacity and shared-cell storage depend on a profile label. |

"Falsified for pattern" means the simulated rule fails that pattern. It is not
a verdict on M13, M14, or M15 as candidates.

F5 "never accepts a stale handle" is a bounded exhaustive check: all alloc/free
sequences up to the stated depth for (1 slot, 1 bit, depth 7), (1, 2, 8) and
(2, 1, 6). It is not a general proof, and it concerns the simulated mechanism
only. F2 is a host model of a state analysis, not a compiler proof.

## Mapping to DS/HG criteria (what the corpus touches)

Each result lists its tags in `criteria`. Coverage is partial and is evidence
about this simulator only.

| Criterion | Touched by |
|---|---|
| DS-3 / HG-3 (guarantee floor) | F1 (value copies), F2 (use-after-move), F3 (aliasing, escape), F5 (stale handle), F6 (early free, leak), F8 (all boundaries) |
| DS-2 / HG-2 (no mandatory freestanding runtime) | F5 `capacity_cost`, F8 profile-dependent storage; runtime need itself untested |
| DS-6 / HG-6 (deterministic failure identity) | F5, F6, F8 failure categories (prototype-local, not registered; OD-RFP-1 unresolved); determinism asserted by tests and runner |
| DS-1 / HG-1 | F2 only as a stated host model; `semantic_gate`/HIR expressibility **not exercised** |
| DS-4 / HG-4 (layout via `LayoutEngine`) | F1 uses a fixed 8-byte leaf; layout **not exercised** |
| DS-5 / HG-5, DS-7 / HG-7 | **not exercised** |

## Limitations

- Counters and categories are prototype-local; they are not registered failure identities.
- F1 counts abstract element copies and bytes. No wall-clock, cache, allocator, or optimizer behavior is modeled; no benchmark is claimed.
- F2 uses a toy structured language (def/use/move/if/loop); no calls, closures, or partial moves.
- F3 expectations encode a chosen ground truth per scenario; the borrow rule is a sketch, not a specification.
- F5 uses single-threaded, lowest-index-first slot allocation; widths are 1–3 bits for tractability.
- F6 oracle holder tracking is host-side; real counter width and atomicity are not modeled.
- F8 profile names are labels, not defined Logicodex profiles.
- Expectations in each module are literals for intended simulated behavior; matching shows self-consistency, not that a design is sound.

## NOT_TESTED

- Concurrency, atomics, thread safety.
- Real counter/generation/handle widths and their layout through `LayoutEngine`.
- Generics, strings, arrays, and bounds interaction with these mechanisms.
- Real optimizer copy elision, LLVM `memcpy`, or any LLVM behavior.
- Weak references and cycle collection.
- Interprocedural affine analysis, closures, partial moves.
- Native Logicodex execution, compiler integration, and any production selection.

## Not claimed

Benchmarks or performance; native Logicodex execution; compiler integration;
LLVM proof; model selection, ranking, or elimination; Stage B closure. The
runner emits the same list in `not_claimed`.
