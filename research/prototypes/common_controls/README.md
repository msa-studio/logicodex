# Stage B R2 — common experimental controls (host reference harness)

Evidence classes: `HOST_REFERENCE_EXPERIMENT`, `TARGET_LAYOUT_TEST`,
`NOT_NATIVE_LOGICODEX_EXECUTION`.

Isolated, disposable, Python standard-library-only, deterministic. It is not
production code, not Logicodex execution, and not an HIR, `semantic_gate`,
`LayoutEngine`, or LLVM artifact. Production memory-model selection and
implementation, and Stage B closure, remain NOT AUTHORIZED. **No result here
ranks, scores, selects, or eliminates any memory-model candidate.**
Removal: delete this directory; nothing else references it.

## Source findings linkage

From `docs/architecture/stage-b-memory-common-foundation-audit.md` (R1,
`SOURCE_VERIFICATION`). This harness models the *concern*; it does not verify,
reproduce, or fix the source behavior.

| Finding | Concern modeled | Module |
|---|---|---|
| F-LO-001 `LayoutEngine::new` ignores supplied target | per-target descriptors that must propagate pointer size/alignment | `target_layout.py` |
| F-LO-002 saturating array size, unchecked `align_to` | checked add/mul/align; overflow is a category, never saturate/wrap | `target_layout.py` |
| F-ARR-001 `inbounds` GEP is not a bounds check | explicit index validation with no assume/inbounds input | `bounds.py` |
| F-LEG-001 legacy bounds check is not active evidence | nothing here counts as active-path evidence | all |
| F-REP-001 layout widths vs uniform i64 codegen | **not modeled** (see NOT_TESTED) | — |

## Layout

| Path | Role |
|---|---|
| `target_layout.py` | Synthetic `synthetic-ilp32` (i64 align 4), `synthetic-lp64`, `synthetic-wasm32` (i64 align 8) descriptors; checked size/align/struct/array arithmetic. Labeled `TARGET_LAYOUT_TEST` |
| `bounds.py` | Signed/unsigned index validation; fixed check order; index arithmetic overflow |
| `initialization.py` | Definite-initialization state machine (U/I/M sets, branch join, loop fixpoint, aggregate fields, move) |
| `failure.py` | Four separate layers: detection, identity, delivery profile, optional reporting. `PROVISIONAL_HYPOTHESIS_OD-RFP-1_UNRESOLVED` |
| `common_corpus.py` | Scenarios with literal expected results; one scenario list, run on every target |
| `runner.py` | Executes corpus twice, emits key-sorted JSON, exit code |
| `tests/` | `unittest` coverage (39 tests) |

## Run

```
python3 research/prototypes/common_controls/runner.py [--out results.json]
python3 -m unittest discover -s research/prototypes/common_controls/tests \
    -t research/prototypes/common_controls
```

Set `PYTHONDONTWRITEBYTECODE=1` to avoid `__pycache__`. The runner exits 1 if
any actual result differs from its expectation, scenario ids repeat, or two
runs in one process differ. Output has no timestamps.

## Behavior summary

- **Layout:** overflow beyond the target `usize` is `LAYOUT_USIZE_OVERFLOW`;
  within `usize` but above the synthetic object cap (`2^(bits-1)-1`) is
  `LAYOUT_OBJECT_TOO_LARGE`. Same scenario yields different outcomes on 32- vs
  64-bit descriptors (e.g. `[i32; 2^32]`).
- **Bounds:** order is length validity, index representable in declared type,
  negative, exceeds `usize`, empty array, out of range, then optional checked
  byte offset. All failures return a category; none are "assumed".
- **Initialization:** read is accepted only if the state set is exactly
  `{I}`. Joins are unions; loops are zero-or-more with fixpoint. Variables
  declared in one branch are out of scope after the join.
- **Failure:** identity depends on category only. Profile selects a
  placeholder action (`TRAP`/`ABORT`/`RAISE`). Reporter is optional, absent
  for freestanding, and its failure never changes identity or action. Unknown
  categories raise `UnregisteredCategory` (fail closed).

## DS/HG mapping (partial; evidence about this harness only)

| Criterion | Touched by |
|---|---|
| DS-4 / HG-4 (layout via `LayoutEngine`) | `layout.*`, `bounds.offset_overflow_*` as stand-ins; `LayoutEngine` itself untested |
| DS-3 / HG-3 (guarantee floor) | `bounds.*`, `init.*` (array bounds, uninitialized, use-after-move rows) |
| DS-6 / HG-6 (deterministic failure identity) | every negative scenario; `failure.*` for layer separation |
| DS-2 / HG-2 (no mandatory freestanding runtime) | `failure.reporting_is_optional` only shows reporting is not required; runtime need untested |
| OD-RFP-1 | **unresolved**; `failure.py` is a hypothesis, `PROV-nnnn` ids are not registry entries |
| DS-1/HG-1, DS-5/HG-5, DS-7/HG-7 | **not exercised** |

## Exact limitations

- Layout tables are hand-written and synthetic; "wasm32-like" and "ilp32" are
  labels, not qualified targets. No LLVM DataLayout or `LayoutEngine` comparison.
- Python integers are unbounded; 32-bit behavior is simulated by explicit
  range checks, not executed on 32-bit hardware or wasm.
- `PROV-nnnn` codes are assigned by sorted category order and shift if a
  category is added. Phase mapping (`BOUNDS_*` run time, others compile time)
  and action names are placeholders.
- Initialization has no loops with `break`, no function calls, no references,
  no field-of-moved-aggregate assignment rules, no partial moves of one field.
- Bounds covers integer index values only, not slices, multi-dimensional
  arrays, or constant-index compile-time rejection.
- Expectations in `common_corpus.py` encode intended synthetic behavior; a
  fully matching corpus shows self-consistency, not that a design is sound.

## NOT_TESTED

- Native Logicodex execution, HIR, `semantic_gate`, canonical compiler path.
- LLVM lowering, `inbounds` GEP codegen, DataLayout agreement.
- Actual 32-bit or wasm32 execution; real target ABI.
- F-REP-001 narrow-integer representation vs i64 codegen.
- Real trap/abort/exception behavior; diagnostic registry (OD-RFP-1).
- Concurrency, FFI/unsafe boundary, strings, allocation, performance, size.
- Any M13/M14/M15 interaction (the sibling `memory_models/` prototype is
  neither imported nor modified).
- Production qualification of any kind.
