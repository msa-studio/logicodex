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

## PR-27b results (A27-2, 2026-12-07)

Committed evidence: `results.json` in this directory (schema
`logicodex.pr27.m13_slice_evidence.v1`). Reproduce with:

```sh
# 1. Build HEAD
cargo build --locked --bin logicodex   # from the worktree root

# 2. Build the f89a066 baseline in a separate worktree under the approved
#    toolchain (git worktree add --detach <dir> f89a066; cargo build --locked)
#    and write a provenance file:
python3 -c "import json,hashlib; h=hashlib.sha256(open('<baseline>/target/debug/logicodex','rb').read()).hexdigest(); json.dump({'source_commit':'f89a0668eefa8d4859d98d1907ae8a1d62113c2d','compiler_sha256':h}, open('provenance.json','w'))"

# 3. Run the harness
python3 research/prototypes/m13_slice_evidence/harness.py run \
  --repo-root "$PWD" \
  --compiler "$PWD/target/debug/logicodex" \
  --baseline-compiler <baseline>/target/debug/logicodex \
  --baseline-root <baseline> \
  --baseline-provenance provenance.json \
  --output-dir /absolute/scratch/pr27b/work \
  --json-out /absolute/scratch/pr27b/results.json \
  --reruns 3
python3 research/prototypes/m13_slice_evidence/harness.py validate /absolute/scratch/pr27b/results.json
```

**Execution SHA:** `bf8e5a85740345688fe0d30b9edcb61804fa5acb` (this branch, the
commit that contains the harness fixes below — the results were regenerated
after committing the harness so the recorded SHA matches the code that
produced them). **`logicodex --version`:** `0.46.0-alpha`. **Build
profile:** `cargo build --locked` (dev/unoptimized+debuginfo). **Baseline
source commit:** `f89a0668eefa8d4859d98d1907ae8a1d62113c2d` (`f89a066`),
baseline compiler SHA-256 recorded in `results.json.text_delta.baseline_compiler_sha256`.
**Three deterministic reruns:** identical (`determinism.identical = true`,
`reruns = 3`, one `view_sha256` repeated three times).

| Measurement | Status | Note |
|---|---|---|
| q (historical PRs) | MEASURED | unchanged from #184 |
| metadata bytes / `STR[N]` layout (32/64-bit) | NOT_YET_VERIFIED | LayoutEngine rlib provenance to execution_sha is not authenticated (unchanged limitation from #184 review) |
| IR static checks | MEASURED | |
| float bit-carry (AUD4-05) | MEASURED | |
| `.text` delta vs `f89a066` | **MEASURED** (was NOT_YET_VERIFIED in #184) | total_delta = **-96 bytes**; fixed a harness defect (§ below): the baseline binary was loading the HEAD worktree's newer `dict/core_map.json` from cwd instead of its own, so it rejected every C0 source with `unknown dictionary token identity 'INOUT'` (a token the old binary's dictionary predates); `run_c0`/`compile_cmd` now accept an explicit `--dict` path and the baseline call passes `<baseline_root>/dict/core_map.json` |
| C0 acceptance | BLOCKED | 11/12; `C0-B-01C` is `OUTPUT_MISMATCH` against the frozen manifest (`0\n257\n`) — see **C0-B-01C** below: this is `BASELINE_DEFECT_FIXED`, not a current compiler defect |
| NQ-01..NQ-10 | see lanes | **NQ-08 changed from BLOCKED to MEASURED** per A27-2 section 2: OD-RFP-1/D1 is decided and IN_FORCE; NQ-08 (deterministic checked failure) is measured directly against the freestanding trap evidence below, which is identical across all 3 reruns |
| LG-001 array-by-value | MEASURED | |
| freestanding runtime IDs 1001-1005 (execution) | NOT_YET_VERIFIED (aggregate) | each of the 5 fixtures (1001-1005) independently and identically (3/3 reruns) produces the D1 freestanding contract: `SIGILL` from `llvm.trap` (observed as `ud2`), `matches_expected_trap = true`; `pass_freestanding` produces the expected normal exit (20), `matches_expected_normal_exit = true`. The aggregate stays `NOT_YET_VERIFIED` because this proves the trap occurs, not that the specific runtime ID 100X is distinguishable in the emitted artifact (a pre-existing, unchanged limitation from the #184 review) |
| isolated peak RSS per compile | NOT_YET_VERIFIED (harness aggregate); supplementary MEASURED | the harness's own `peak_rss` section stays `NOT_YET_VERIFIED` (the #184 review found its `ru_maxrss` collection untrustworthy across reruns for the long-lived harness process). A **supplementary, isolated** measurement outside the harness (`/usr/bin/time -v` around three standalone `logicodex compile examples/05_comprehensive.ldx` invocations) gives **51,384 / 52,072 / 52,468 KiB** maximum resident set size — small, consistent, and not subject to the harness's contamination pattern. This supplementary number is evidence only; it does not change the harness's own status |
| compiler provenance | NOT_YET_VERIFIED (harness aggregate: `head_compiler_provenance`) | the execution SHA, `logicodex --version` and build profile for every run are recorded above in this README (manually, outside the JSON schema); the harness's own LayoutEngine-rlib-to-execution_sha binding stays unauthenticated, unchanged from #184 |
| three deterministic reruns | **MEASURED** | 3/3 identical |

### C0-B-01C (A27-2 section 3)

HEAD (`85308bde9c479ab438c1dcb891eccc7774c7f815`) run of
`examples/01c_boolean.ldx` prints **`0\n1\n`**, exit 0. The frozen manifest
(`research/prototypes/c0_corpus/manifest.json`) still expects `0\n257\n` per
its own disclaimer ("observed hosted Linux x86_64 build of unmodified
baseline; not endorsement of semantics") and **is not changed**. Classified
**`BASELINE_DEFECT_FIXED`**: the old `257` for a `BOOL` `true` was a baseline
artifact, not current behavior; current HEAD prints the correct `1`.

### Harness defect fixed in this branch

`measure_text_delta`'s incomplete-delta return path (`status = NOT_YET_VERIFIED`
when not every C0 case has a `.text` pair) was missing `command_contract`,
which the recursive validator (added in #184) requires for every
`NOT_YET_VERIFIED`/`BLOCKED` node; this made any real `--baseline-compiler` run
(the first time one was actually supplied, since #184's review never had a
working baseline) exit 1 before writing JSON. Fixed by adding the existing
`cmd` string as `command_contract` on that return path.
