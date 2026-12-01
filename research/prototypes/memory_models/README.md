# Stage B memory models — host reference prototype (M13 / M14 / M15)

Evidence classes: `HOST_REFERENCE_EXPERIMENT`, `NOT_NATIVE_LOGICODEX_EXECUTION`.

Isolated, disposable, Python standard-library-only simulator. It is not
production code, not Logicodex execution, and not an HIR/`semantic_gate`/LLVM/
`LayoutEngine` artifact. Production memory-model selection and implementation
remain NOT AUTHORIZED. **This prototype does not claim that any model passes,
scores, ranks, or is selected.** Removal: delete this directory; nothing else
references it.

Baseline: research head `323c8798ef1ee005d6741c2731de2d97c50fe00d`. Hypotheses
come from `docs/architecture/stage-b-adaptive-memory-experimental-plan.md`
(Lane B/D).

## Layout

| Path | Role |
|---|---|
| `mmproto/contract.py` | Semantic contract only: operations, capabilities, failure categories, phases |
| `mmproto/mechanisms.py` | Storage/dynamic mechanisms: cells, access tokens, regions, generational `SlotTable`, `RcCell` |
| `mmproto/policies.py` | M13/M14/M15 as profiles over one machine (capability set + detection phase) |
| `mmproto/corpus.py` | Common scenarios with per-model expected outcomes |
| `mmproto/runner.py`, `run_comparison.py` | Identical execution for all models, JSON output, exit code |
| `tests/` | `unittest` coverage |

## Models as simulated

All three share value semantics (copy independence), affine move, regions, and
scoped mutable access. They differ by one added mechanism:

- **M13 (MVS+Affine+RA+SCR):** no dynamic mechanism. Escape of a non-escaping
  access token is rejected at the offending operation (`STATIC_ANALOG`).
- **M14 (MVS+Affine+RA+GR):** adds generational handles (fixed slots, LIFO
  reuse, generation bump on free). Escaped access tokens are caught at later use
  (`DYNAMIC_CHECK`).
- **M15 (MVS+Affine+RA+Optional RC):** adds shared *immutable* ownership with a
  count limit (default 4, deliberately small), balance check, and
  mutation rejection. Escaped access tokens are caught at later use.

An op outside a model's capability set fails `UNSUPPORTED_MECHANISM`. That is
a scenario-coverage outcome, not a defect or a verdict.

## Run

```
python3 research/prototypes/memory_models/run_comparison.py [--out results.json]
python3 -m unittest discover -s research/prototypes/memory_models/tests \
    -t research/prototypes/memory_models
```

Set `PYTHONDONTWRITEBYTECODE=1` to avoid `__pycache__` in the tree. The runner
exits 1 if any result differs from the corpus expectation, or if two runs in the
same process differ. Output has no timestamps and is key-sorted.

## Known limitations

- `STATIC_ANALOG` is a simulated early rejection, not a static analysis; whether
  M13's rules are statically decidable in canonical HIR is **not** tested.
- Which model detects an access-escape statically vs dynamically is a modeling
  choice made here, not a property established for M14/M15.
- No aliasing model for handles (no exclusive handle access), no cycles, no
  generic/aggregate types, no strings/arrays/bounds (HG-7 first slice untested).
- RC limit is a small constant; real counter width, atomicity, and header layout
  are untested. Slot reuse is single-threaded LIFO.
- Failure categories are prototype-local; they are not registered identities
  (OD-RFP-1) so DS-6/HG-6 is only exercised for determinism and distinctness.
- No performance, size, freestanding, or LLVM data. Lane C is out of scope.
- Expectations in `corpus.py` encode intended simulated behavior; a matching
  corpus shows the simulator is self-consistent, not that a design is sound.

## Mapping to DS/HG criteria (what the corpus touches)

Each scenario lists its tags in the JSON `criteria` field. Coverage is partial
and is evidence about this simulator only.

| Criterion | Touched by |
|---|---|
| DS-2 / HG-2 (no mandatory freestanding runtime) | `slot_exhaustion` (owner-provided fixed storage); runtime need itself untested |
| DS-3 / HG-3 (guarantee floor) | copy, move, access, region, stale-handle, shared scenarios |
| DS-4 / HG-4 (layout via `LayoutEngine`) | only `handle_roundtrip`, `shared_balanced` as stand-ins; layout untested |
| DS-6 / HG-6 (deterministic failure identity) | every negative scenario; determinism asserted by tests and runner |
| DS-1 / HG-1, DS-5 / HG-5, DS-7 / HG-7 | **not exercised** |

## Falsification experiments (to extend, not yet run)

1. M13: find a safe program (e.g. region value returned by value through nested
   scopes, or two sequential mutable accesses) that the simulated static rule
   rejects, or a program that needs a dynamic check M13 lacks. Evidence that
   SCR alone cannot cover stale-reference or shared-ownership cases falsifies
   "sufficient first foundation".
2. M14: show a use-after-free that generation checks miss (generation wrap at
   narrow width, slot reuse across regions), or aliased mutation through two
   live handles that needs a second rule.
3. M15: build a retain/release sequence that leaves counts balanced but frees
   early, a cycle that violates the section 4 floor rather than leaking, or a
   mode transition (owned -> shared -> owned) that breaks affine state.
4. Cross-model: add a scenario where all three must agree and any divergence
   is a bug; any scenario requiring a mechanism a model lacks should be
   recorded as `UNSUPPORTED_MECHANISM`, not skipped.
5. Replay the corpus through a second independent implementation (different
   language or the real compiler once authorized) and compare categories.
