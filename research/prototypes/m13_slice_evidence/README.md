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

## PR-27c results (A27-3, 2026-12-08): re-run on the SHA-256-pinned LLVM

TC-2 (#187) pinned CI's Linux LLVM to an official SHA-256-verified release
archive (`toolchain/llvm.lock.json`, `llvmorg-23.1.7`, manifest SHA-256
`9b6080ab40f1ce195265c1835788e7f1d9566282e95278bfe50ff17632a83906`),
replacing the old `apt.llvm.org` snapshot that built #186's (`b150105`)
evidence. A27-3 requires re-running this same harness end-to-end under the
pinned toolchain, 3 deterministic reruns, with a before/after comparison.

**Toolchain:** `scripts/dev/install_llvm_pinned.sh --prefix <prefix>`,
LLVM 23.1.7 (`llvm-config --version` confirmed). **Execution SHA:**
`438fa862841e2518e724f09f3b05b204273a7bb9` at the time the harness was run
(first commit on this branch), compiler re-built at each subsequent commit;
see `results.json.toolchain_pinned` for the exact SHA-256 of the committed
head compiler binary and the `f89a066` baseline binary, both built under
this same pinned LLVM. `logicodex --version`: `0.46.0-alpha`. **Build
profile:** `cargo build --locked` (dev/unoptimized+debuginfo). **Baseline
source commit:** `f89a0668eefa8d4859d98d1907ae8a1d62113c2d` (`f89a066`),
rebuilt from a `git worktree add --detach` checkout under the pinned LLVM
(it built cleanly; no `NOT_TESTED` fallback was needed). **Three top-level
re-runs, each with 3 internal reruns (9 total harness executions):**
identical `view_sha256` across every execution.

### Before/after comparison against #186 (`b150105`)

Every value that differs from #186 is one of: (1) a new provenance-tied hash
expected to change because the binaries/commit are new (`execution_sha`,
`evidence_hashes.compiler`, `text_delta.baseline_compiler_sha256`,
`determinism.view_sha256`), or (2) host `ru_maxrss` noise, already
documented in #186 as untrustworthy for the long-lived harness process
(`peak_rss.*`, and the two-digit `peak_rss_kb` per-case drift). **No other
field differs.** In particular, every `object_sha256`/`exe_sha256`/`ir_sha256`
in `c0_acceptance`, `ir_checks`, `float_bit_carry`, `lg001_array_by_value`
and `freestanding_runtime_ids` is **byte-identical** to #186 — the pinned
LLVM 23.1.7 produces the same codegen output as the retired apt.llvm.org
snapshot for this corpus. `text_delta.total_delta` is unchanged at
**-96 bytes**; `c0_acceptance` is unchanged at **11/12** (same
`C0-B-01C` `BASELINE_DEFECT_FIXED` case, same `OUTPUT_MISMATCH`).

**No differential arithmetic mismatch. No D1 contract mismatch. No STOP.**

### D1 freestanding aggregate: now PASS (A27-3 section 2)

Execution evidence is unchanged from #186: each of fixtures 1001-1005 traps
(`SIGILL` from `llvm.trap`, observed as `ud2`, 3/3 reruns,
`matches_expected_trap = true`) and `pass_freestanding` exits normally
(`matches_expected_normal_exit = true`). New for PR-27c: **static
attribution**, obtained by emitting each fixture's LLVM IR
(`logicodex compile <fixture> --target freestanding --emit-ir`) and tracing
the control flow to the specific guard reached:

| Fixture | Failure kind | Guard reached | IR block |
|---|---|---|---|
| `fail_1001` | index out of bounds (`xs[3]` on a 3-element array) | `__logicodex_index_oob` | `array_bounds_fail` |
| `fail_1002` | text capacity (slicing 5 bytes into a `STR[2]` dest) | `__logicodex_text_capacity` | `text_guard_ok24` |
| `fail_1003` | text range (slice end folds to statically out-of-range) | `__logicodex_text_range` | `text_guard_fail` |
| `fail_1004` | scalar boundary (slice cuts a UTF-8 continuation byte of `"aé"`) | `__logicodex_text_scalar_boundary` | `text_guard_fail23` |
| `fail_1005` | invalid byte (`text_push_byte(d, 200)`, not valid standalone UTF-8) | `__logicodex_text_invalid_byte` | entry (direct, statically known) |

Each fixture's guard matches its own failure kind exactly (one distinct
guard per fixture). Per A27-3 section 2, both conditions now hold
(execution + static attribution), so **the D1 aggregate is PASS**. Full
per-fixture attribution (guard function, IR block, and the exact trap path)
is recorded in `results.json.freestanding_runtime_ids.cases.<fixture>.d1_static_attribution`.
Runtime-ID distinguishability in the emitted artifact remains **not**
required for Stage B; it is recorded as observation **OBS-FS-ID-1**, not a
gap, per A27-3 section 2.

### Remaining items: terminal classification (A27-3 section 3)

Every item that was `NOT_YET_VERIFIED` in #186 now carries an explicit
`terminal_classification` in `results.json` (`MEASURED`, `PASS`,
`NOT_TESTED`, or `NOT_TESTED_BY_HARNESS`) with an exact reason. The harness's
own schema-visible `status` field is unchanged — its validator fixes the
enum to `{MEASURED, NOT_YET_VERIFIED, BLOCKED}` (`harness.py: STATUSES`), so
a harness-architecture limitation cannot be represented as `PASS`/`NOT_TESTED`
at that field without breaking schema validation; the terminal classification
is the authoritative, final answer for each item:

| Item | terminal_classification | Reason (summary) |
|---|---|---|
| `freestanding_runtime_ids` (aggregate) | **PASS** | A27-3 section 2 decision; see above |
| `freestanding_runtime_ids.cases.fail_100x` (each) | **PASS** | static attribution + execution, per fixture |
| `nq.lanes.NQ-07` | **MEASURED** | depends on the now-PASS D1 aggregate |
| `nq.lanes.NQ-01` | NOT_TESTED_BY_HARNESS | harness doesn't run cargo test; supplementary `cargo test --locked semantic_gate` = 68 passed/0 failed under pinned LLVM (broad substring match, not a scoped routing proof) |
| `nq.lanes.NQ-02` | NOT_TESTED_BY_HARNESS | supplementary `cargo test --locked hir` = 46 passed/0 failed under pinned LLVM |
| `nq.lanes.NQ-03`, `NQ-04`, `NQ-06`, `NQ-10` | NOT_TESTED | harness-architecture gaps unchanged from #184/#186 (target-propagation-to-codegen, checked arithmetic, cross-ABI calls, host-vs-native parity); not a regression from the LLVM pin |
| `nq.lanes.NQ-09` | NOT_TESTED_BY_HARNESS | supplementary `cargo test --locked ownership` = 0 matched; `aliasing` = 1 passed/0 failed; `lifetime` = 2 passed/0 failed, under pinned LLVM |
| `head_compiler_provenance` | NOT_TESTED | LayoutEngine-rlib-to-execution_sha binding was never implemented; redesigning it is a harness-architecture change outside A27-3's re-run scope. Provenance is instead recorded manually in this README section |
| `metadata_bytes.header_measurement` | NOT_TESTED | LayoutEngine exposes struct sizes only, not a runtime header width; unchanged from #184/#186 |
| `metadata_bytes` (container) | NOT_TESTED | rolled up from children (`header_measurement`, `layout_engine_32_and_64`), each classified individually; the container's own `status` is `NOT_YET_VERIFIED` only because it aggregates them |
| `metadata_bytes.layout_engine_32_and_64` (container) | NOT_TESTED | rolled up from its 12 rows below; struct sizes within each row ARE measured, only `header_bytes_status` per row is not |
| `metadata_bytes.layout_engine_32_and_64.rows[*].header_bytes_status` (12 rows, 32-bit and 64-bit, capacities 1/4/8/16/64/255) | NOT_TESTED | same reason as `header_measurement`: LayoutEngine does not expose a runtime `STR[N]` header width; adding that is a production-code change outside this PR's scope |
| `nq` (container) | NOT_TESTED | rolled up from `nq.lanes`' non-uniform child statuses (MEASURED/NOT_TESTED/NOT_TESTED_BY_HARNESS, each classified individually in the rows above); the container's own `status` is `NOT_YET_VERIFIED` only because it aggregates them |
| `peak_rss.compiler_peak_rss` | NOT_TESTED | no M00 baseline compiler build exists to compare against; unchanged from #184/#186 |
| `peak_rss` (container) | NOT_TESTED | `ru_maxrss` is contaminated by the long-lived Python harness across reruns; no isolated target-process RSS claim is made (unchanged limitation, same reason as the `compiler_peak_rss` child) |
| `c0_acceptance.correct_rejections` | NOT_TESTED | the C0 manifest has no negative cases; negative cases live in repository tests, which this harness does not run |
| `text_delta.baseline_c0_summary.correct_rejections` | NOT_TESTED | same reason as `c0_acceptance.correct_rejections` above (the `f89a066` baseline's C0 corpus also has no negative cases) |
| `q.pr_list_owner_confirmation` | NOT_TESTED | owner confirmation is a human governance action, not a harness measurement |

No item is left `NOT_YET_VERIFIED` without a paired `terminal_classification`
and an exact reason, including every roll-up container and every per-row
leaf (checked programmatically: a full walk of `results.json` for any
`"...": "NOT_YET_VERIFIED"` field without a matching `*_terminal_classification`
sibling finds none).

### `f89a066` `.text` delta under the pinned LLVM

The `f89a066` baseline compiler was rebuilt from a detached `git worktree`
checkout under the pinned LLVM 23.1.7 and compiled **cleanly** (`cargo build
--locked --bin logicodex`, no error). `text_delta.status` is **MEASURED**,
`total_delta = -96` bytes, identical to #186. No `NOT_TESTED` fallback was
needed for this item.

### TC-2 behaviour-comparison evidence (B.0)

See `tc2-behaviour-comparison.md` in this directory for the itemized
pinned-toolchain-vs-pre-TC-2 behaviour comparison (B-Q1 test counts per
class/target, IR golden tests [none exist under that name in this repo],
P0 type-checking, the 88-cell scalar boundary matrix, fuzz smoke of all 6
targets, and `make integrity`). No difference found; no STOP under
A-TC2-1 section 4.3.
