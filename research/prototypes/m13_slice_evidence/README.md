# PR-27 Native Evidence — M13 slice / M00 baseline

Research-only evidence harness for the Stage B PR-27 card. It does not change
production compiler code, add a CLI flag, select a memory model, claim Stage B
closure, or make a general performance claim.

## Scope

The harness records, where the live toolchain permits it:

- q accounting from the requested historical PR commits;
- `STR[N]` and text-containing aggregate layout observations at 32/64-bit;
- static LLVM IR checks and F32/F64 bit-carry instruction counts;
- C0 corpus acceptance and false-rejection accounting;
- NQ-01..NQ-10 evidence lanes;
- LG-001 array aggregate IR/object and stack-frame observations;
- hosted peak RSS;
- freestanding runtime-ID 1001–1005 object/IR checks and execution under a
  minimal Linux x86_64 `_start` stub;
- deterministic reruns (minimum three).

Unavailable measurements are recorded as `NOT_YET_VERIFIED` or `BLOCKED` with a
reason and command contract. No value is fabricated.

## Run

Build the compiler outside the harness; the harness never runs Cargo:

```sh
cargo build --locked --bin logicodex
python3 research/prototypes/m13_slice_evidence/harness.py run \
  --repo-root "$PWD" \
  --compiler "$PWD/target/debug/logicodex" \
  --output-dir /absolute/path/outside/repository/pr27-run \
  --json-out /absolute/path/outside/repository/pr27-results.json
python3 research/prototypes/m13_slice_evidence/harness.py validate \
  /absolute/path/outside/repository/pr27-results.json
```

`--output-dir` must be empty and outside the repository. The default rerun count
is three and values below three are rejected. Results use schema
`logicodex.pr27.m13_slice_evidence.v1`.

## Evidence boundaries

- `baseline_sha` is the historical `f89a066` reference requested by the card;
  it is not silently substituted with the current `origin/main`.
- The C0 corpus is the repository's frozen manifest. A rejected valid case is
  counted as a false rejection unless a mechanical rewrite is recorded.
- Static IR counts are not dynamic operation counts or timing benchmarks.
- Freestanding execution is Linux x86_64 under a minimal entry stub, not QEMU;
  the failure observation is an LLVM trap and is kept separate from the hosted
  `logicodex-rt:<id>` record.
- `Option<T>` layout remains subject to the repository's transitional scalar
  ABI; the JSON records this caveat instead of presenting it as inline-text
  layout proof.

## Validation

The harness performs schema validation, requires all ten NQ lanes, requires the
five runtime IDs, and compares deterministic rerun views while excluding RSS
and scratch-path-dependent fields. The generated JSON belongs in scratch/output
storage, not in this repository directory.
