# Stage B Memory — C1/C2 Native Execution Plan (M00 and M13)

Status: PLAN ONLY — execution BLOCKED
Owner record: [`stage-b-memory-owner-selection-m13-m00.json`](../governance/stage-b-memory-owner-selection-m13-m00.json)

## 1. Owner direction (recorded, not re-decided)

- **M13** (MVS + Affine + Region + SCR) is the core semantic direction.
- **M00** fixed-capacity is the freestanding storage policy.
- **M14** generational handles and **M15** reference counting are deferred
  selective extensions.
- No native performance evidence exists yet. The basis is host simulation and
  cost analysis, not benchmark.

## 2. Execution gate

Execution is **blocked until PR #137 is merged**. The baseline must include the
SIGPIPE/target-routing repair. At the time of writing PR #137 was observed
`OPEN` and `HEAD` is `fda7aa6`, which does not contain it.

Unblock steps (all required):

1. PR #137 is merged to `main`.
2. Pin one merged commit SHA on `main` that contains #137. Record it in the
   evidence manifest as `baseline_sha`. Value today: `NOT_YET_PINNED`.
3. Verify the command contracts in section 7 against that SHA.

No M00 or M13 native candidate has been executed. No performance is claimed.

## 3. Single pinned baseline

Both candidates are built and measured from the same `baseline_sha`, same
toolchain (rustc and LLVM versions recorded), same host, same C0 corpus. Any
candidate delta is a patch on that SHA; the SHA is never moved mid-experiment.

## 4. Candidate definitions for native execution

**M00 — fixed-capacity.** All storage has a compile-time capacity. No
allocation, no growth. Capacity overflow is a compile-time rejection where
provable, otherwise a checked failure under the D1 failure policy (trap on
freestanding; status 70 on hosted Linux x86_64). Metadata is capacity only.

**M13 — MVS + Affine + Region + SCR.** Value semantics for aggregates, affine
(use-at-most-once) moves, region-scoped lifetime, and scoped-reference
restrictions, all enforced statically in HIR/`semantic_gate`. Runtime metadata
is expected to be zero; runtime checks are expected only where static proof
fails.

The exact production HIR/ABI/storage encoding of either candidate is
**unresolved**. The experiment uses the minimal prototype delta needed for the
C0 corpus and does not constitute the production design.

## 5. C0 corpus

One common corpus, frozen before any candidate run, run identically under both
candidates and the unmodified baseline.

- Membership, file paths, and content hashes are `NOT_YET_DEFINED`. No C0
  corpus is present in the repository at the pinned-baseline candidate commit.
- Each program records expected result (exit code, stdout, stderr).
- Must include: fixed-size aggregates, copy/move of aggregates, nested scopes,
  array indexing (in-range), and region-bounded temporaries.
- The corpus manifest (path, sha256, expected result) is committed before the
  first candidate run. Corpus changes after that invalidate prior results.

## 6. Metrics

| Metric | Definition | Tool |
|---|---|---|
| `q` | Fraction of C0 programs that compile and produce expected output under the candidate (acceptance quality). Report numerator and denominator; no rounding of small counts. | `NOT_YET_VERIFIED` harness |
| metadata bytes | Bytes of runtime-visible metadata per object and in total (counts, capacities, tags, generation fields). | `NOT_YET_VERIFIED` |
| checks per operation | Dynamic checks emitted per memory operation, counted from emitted IR/disassembly and cross-checked by execution counters where available. | `NOT_YET_VERIFIED` |
| `.text` delta | `.text` size of candidate object minus baseline object, per program and total. | `size`/`llvm-size` — `NOT_YET_VERIFIED` |
| rejection rate | Fraction of C0 programs the candidate rejects at compile time, split into correct rejections (negative cases) and false rejections (valid programs). | harness |
| deterministic reruns | Each program built and run N times (N fixed in manifest, minimum 3); object hashes and outputs must be identical. Any divergence is a recorded failure. | `NOT_YET_VERIFIED` |

Timing is not a metric of this plan. Wall-clock or cycle counts require a
separate, owner-approved benchmark protocol.

## 7. Command contracts

Verified at `HEAD` `fda7aa6` by reading `src/main.rs` (clap definitions):
`logicodex compile <FILE> [-o OUTPUT] [--emit-ir] [--object-only]
[--target native|host|freestanding|wasm] [--profile bare|std|safe|actor|service]`.
The D2 evidence README exercised `compile`, `-o`, `--target freestanding`, and
`--emit-ir` at `409d3a4`. These are **not** re-verified at the future pinned
SHA, which must contain the target-routing repair.

| Contract | Status |
|---|---|
| `logicodex compile FILE -o OUT` (hosted build) | NOT_YET_VERIFIED at pinned SHA |
| `logicodex compile FILE --target freestanding --emit-ir -o OUT` | NOT_YET_VERIFIED at pinned SHA |
| `logicodex compile FILE --object-only -o OUT` for `.text` measurement | NOT_YET_VERIFIED |
| `--target` routing behavior after #137 | NOT_YET_VERIFIED (#137 unmerged) |
| Selector for M00/M13 candidate mode (flag, profile, or patch) | NOT_YET_VERIFIED — none exists; no new CLI flag is authorized |
| `.text` extraction command | NOT_YET_VERIFIED |
| Harness / corpus runner | NOT_YET_VERIFIED — not written |

Exact runnable command lines are added to this plan only after the contracts
above are verified at the pinned SHA. None are listed here to avoid presenting
unverified commands as executable.

## 8. Negative cases

Each must be rejected (or fail deterministically) under the relevant candidate,
with the expected diagnostic recorded:

- M13: use after move; reference outliving its region; aliasing mutable
  reference; copy of an affine value.
- M00: capacity exceeded by constant initializer; constant out-of-range index;
  negative index; capacity overflow in arithmetic.
- Both: a valid program must not be rejected (feeds false-rejection rate and
  F3 ergonomics evidence).

Hosted failures use exit 70 with `logicodex-rt:<id>`; freestanding failures are
verified by IR inspection only unless a freestanding execution environment is
separately defined.

## 9. Evidence classes

Use the D2 labels: *Hosted Linux x86_64 native execution observed*, and
*Freestanding LLVM IR inspection — not runtime execution*. Do not upgrade a
label. Results from other hosts or targets are separate rows.

## 10. No-claim boundaries

This plan and its eventual results do **not**:

- claim native candidate execution or native performance today;
- select a production memory model or authorize implementation;
- fix the production HIR/ABI/storage design;
- resolve F3 ergonomics false positives;
- define M14/M15 trigger criteria or reject M14/M15;
- choose a pool variant;
- close Stage B or any Stage B milestone;
- generalize beyond the C0 corpus, the one host, and the pinned SHA.

Observed `.text`, metadata, and check counts are evidence about the C0 corpus
only, not about Logicodex programs in general.

### Authority boundaries

- `semantic_gate` is the sole Meaning Authority.
- HIR is canonical.
- LLVM is the sole production backend.
- `LayoutEngine` is the layout authority.
- This package does not authorize production implementation, native execution,
  merge, release, or Stage B closure.
