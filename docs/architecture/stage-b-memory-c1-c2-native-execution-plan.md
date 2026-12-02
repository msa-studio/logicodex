# Stage B Memory — C1/C2 Native Execution Plan (M00 and M13)

Status: PLAN ONLY — C1/C2 native execution `BLOCKED_PENDING_CANDIDATE_HARNESS` (not executed); D5–D9 direction `OWNER_ACCEPTED`, five-PR sequence at PR-1 (section 0)
Owner record: [`stage-b-memory-owner-selection-m13-m00.json`](../governance/stage-b-memory-owner-selection-m13-m00.json)
Direction record (D5–D9, `OWNER_ACCEPTED` 2026-12-02): [`stage-b-memory-owner-decisions-d5-d9.json`](../governance/stage-b-memory-owner-decisions-d5-d9.json)

## 0. D5–D9 direction and five-PR sequence (added 2026-12-02)

The owner accepted D5–D9 (Copy vs Affine classification, conditional
retroactive authorization of the #143 affine engine, SCR as parameter passing
modes, owned fixed-capacity `STR[N]`, regions deferred). The verbatim text,
findings F-AFF-001..004, F-SCR-001, F-PRM-001 and F-DIC-001, and stop
conditions are recorded in the direction record above, against baseline
`e87034c9cb4c203bd2f85965e60c5b8a91ff3d2a` (#146). Nothing below re-decides them.

| PR | Content | Status |
|---|---|---|
| PR-1 | Governance record, this plan, probe expectations (docs only) | this change; not merged |
| PR-2 | D5 classification in `semantic_gate` | not started; entry gate: PR-1 merged |
| PR-3 | D7 passing modes | not started; entry gate: PR-2 merged |
| PR-4 | D8 owned `STR[N]` | not started; entry gate: PR-3 merged |
| PR-5 | Native evidence rerun (research only) | not started; entry gate: PR-4 merged |

Probe expectations for this sequence:

- C0-D-01 and C0-D-02 in `research/prototypes/m13_affine_probes/manifest.json`
  record rejection observed against Stage 1 semantics, where every struct and
  array is affine (F-AFF-002/003). That evidence stays historical. They are
  marked pending re-evaluation after PR-2 and are expected to be accepted once
  D5 applies; this is an expectation, not a result.
- C0-D-03 stays evaluated only against current Stage 1 semantics; no claim is
  made that it holds after PR-2.
- C0-D-04 and C0-D-05 stay deferred (D9). Per the direction record, C0-D-06/07/08
  are evaluated in PR-4 and PR-5 evidence; they carry no result today.
- The D6 retroactive authorization of #143 is conditional on PR-2 and is not
  yet in force.

This sequence authorizes no merge, release, or Stage B closure. M13 is not
complete and no DS/HG cell passes. The baseline-only evidence (the frozen C0
baseline subset, section 5) and any later candidate evidence stay separate
classes; the unmodified `02fbd7a` baseline pin of sections 2–3 is unchanged and
PR-5 reports against its own named baseline commits.

## 1. Owner direction (recorded, not re-decided)

C1/C2 **validate** the owner-directed M13 core + M00 freestanding policy
against a frozen corpus. They do not compare candidates, rank models, or
select a model; the selection is already recorded in the owner record above.
A C1/C2 failure is evidence about the direction's fitness on the C0 corpus,
not a trigger to re-open selection inside this plan.

- **M13** (MVS + Affine + Region + SCR) is the core semantic direction.
- **M00** fixed-capacity is the freestanding storage policy.
- **M14** generational handles and **M15** reference counting are deferred
  selective extensions.
- No native performance evidence exists yet. The basis is host simulation and
  cost analysis, not benchmark.

## 2. Execution gate and live preflight

PR #137 (SIGPIPE/target-routing repair), PR #138 (this plan's direction
record), and PR #139 (C1/C2 preflight baseline reconciliation) are merged.
Pinned baseline:
`baseline_sha = 02fbd7a86ed86023be825f99ae06ef6e96ddc14f` (clean merged
`origin/main` baseline, includes #139). The current worktree carries one
intentional uncommitted documentation edit, this file, which is under review.

Live verified facts at the pinned baseline:

- `logicodex compile` supports `-o`, `--emit-ir`, `--object-only`,
  `--target native|host|freestanding|wasm`, and
  `--profile bare|std|safe|actor|service` (`src/main.rs` clap definitions).
- Toolchain: `rustc 1.100.0` (`rust-toolchain.toml` channel `1.100.0`; the
  active toolchain is overridden by that file); `llvm-config 18.1.3`.
- No M00/M13 candidate selector exists in the production CLI.
- A frozen C0 *baseline subset* (12 existing examples) is recorded in
  `research/prototypes/c0_corpus/` (section 5). It is not a candidate corpus.
- No `acceptance_rate`/metadata/check/`.text`/`q` harness exists.

Therefore C1/C2 native execution remains `BLOCKED_PENDING_CANDIDATE_HARNESS`.
It is **not executed**. The unblock steps are: define and freeze the C0 corpus
(section 5), provide a candidate selector or prototype patch on the pinned SHA
without adding an unauthorized CLI flag, and write the metrics harness
(section 6).

### Preflight table

| Item | Status | Evidence |
|---|---|---|
| Baseline pin (`02fbd7a86ed86023be825f99ae06ef6e96ddc14f`, contains #137, #138, and #139) | PASS | live `git rev-parse HEAD`; `02fbd7a` is the clean merged `origin/main` baseline |
| CLI contract (`-o`, `--emit-ir`, `--object-only`, `--target`, `--profile`) | PASS | `src/main.rs` clap definitions |
| Toolchain recorded (rustc 1.100.0, llvm-config 18.1.3) | PASS | live `rustc --version`, `llvm-config --version` |
| Command-contract probes (hosted, freestanding `--emit-ir`, default-target `--object-only`) | PASS | executed at `02fbd7a`; see section 7. Command-contract probes only, not M00/M13 evidence |
| M00/M13 candidate selector | NOT_YET_VERIFIED | none found in production CLI |
| C0 corpus | PARTIAL | baseline subset frozen in `research/prototypes/c0_corpus/manifest.json` (12 cases, validator PASS); 8 model-specific probes `DEFERRED_PENDING_M13_SYNTAX_OR_POLICY` |
| Metrics (`acceptance_rate`, metadata bytes, checks/op, `.text` delta, `q`) | NOT_YET_VERIFIED | no harness |
| Candidate execution (C1/C2) | BLOCKED | `BLOCKED_PENDING_CANDIDATE_HARNESS` |

No M00 or M13 native candidate has been executed. No performance is claimed.

### Validation notes

On the current worktree (baseline `02fbd7a` plus the single uncommitted edit
to this file, no source changes), `make fmt` and `git diff --check` were run
for this update; results are reported with the change, not asserted here. This
does not change the blocked C1/C2 conclusion.

## 3. Single pinned baseline

Baseline and candidate are built and measured from the same `baseline_sha`, same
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

One common corpus, frozen before any candidate run, run identically under the
candidate and the unmodified baseline.

- **Baseline subset (frozen).** 12 existing repository examples with SHA-256,
  expected baseline command and exit semantics, and memory-intent tags are
  recorded in `research/prototypes/c0_corpus/manifest.json` and checked by
  `validate_manifest.py`. Expected outputs were observed from a hosted build of
  the unmodified baseline; they are baseline behavior, not endorsement. This is
  a frozen baseline subset, **not** a claim that M13 is implemented.
- **Deferred model-specific probes.** 8 probes (move, use-after-move,
  maybe-moved branch/loop, nested region, temporary region escape, scoped
  reference storage/return, string ownership/allocation, array-capacity
  overflow) are listed with status `DEFERRED_PENDING_M13_SYNTAX_OR_POLICY`.
  No production syntax or selector exists, so no source, hash, or result is
  invented for them.
- Each program records expected result (exit code, stdout, stderr).
- Coverage must include: fixed-size aggregates, copy/move of aggregates, nested
  scopes, array indexing (in-range), region-bounded temporaries, and, for
  C0/HG-7, **string ownership, allocation policy, and array bounds**.
- **String cases are deferred and HG-7 is `NOT_YET_EVALUATED`.** The current
  compiler has no verified string-ownership candidate semantics, so string
  ownership/allocation cases carry no expected result and HG-7 stays
  `NOT_YET_EVALUATED` until the candidate stage. Array-bounds cases are
  likewise only the in-range baseline subset plus the deferred capacity probe.
- The corpus manifest (path, sha256, expected result) is committed before the
  first candidate run. Corpus changes after that invalidate prior results.

## 6. Metrics

| Metric | Definition | Tool |
|---|---|---|
| `acceptance_rate` | Fraction of C0 programs that compile and produce expected output under the candidate (acceptance quality). Report numerator and denominator; no rounding of small counts. | `NOT_YET_VERIFIED` harness |
| metadata bytes | Bytes of runtime-visible metadata per object and in total (counts, capacities, tags, generation fields). | `NOT_YET_VERIFIED` |
| checks per operation | Dynamic checks emitted per memory operation, counted from emitted IR/disassembly and cross-checked by execution counters where available. | `NOT_YET_VERIFIED` |
| `.text` delta | `.text` size of candidate object minus baseline object, per program and total. | `size`/`llvm-size` — `NOT_YET_VERIFIED` |
| rejection rate | Fraction of C0 programs the candidate rejects at compile time, split into correct rejections (negative cases) and false rejections (valid programs). | harness |
| deterministic reruns | Each program built and run N times (N fixed in manifest, minimum 3); object hashes and outputs must be identical. Any divergence is a recorded failure. | `NOT_YET_VERIFIED` |

`q` is **not** an acceptance metric. It is reserved for the D3-A size budget:
`q = max(gross_changed_source_lines / 600, changed_source_files / 8)`, with
threshold `q <= 1.5`. It is measured on the candidate patch against the pinned
baseline, with no harness yet (`NOT_YET_VERIFIED`).

Timing is not a metric of this plan. Wall-clock or cycle counts require a
separate, owner-approved benchmark protocol.

## 6a. Falsification predicates (fixed before any run)

Any one of these records a failure; none can be waived after results are seen.

1. Every valid C0 program rejected by M13 requires a mechanically recorded
   rewrite (the diff applied to reach acceptance); otherwise, or if no
   rewrite is recorded, it counts as a false rejection.
2. Candidate execution is invalid if the baseline and candidate corpus hashes
   differ (manifest SHA-256 values must match on both sides).
3. Any nondeterministic output or object hash across the fixed reruns is a
   failure.
4. `q > 1.5` is a budget failure.

## 7. Command contracts

Verified live at the pinned baseline `02fbd7a` by reading `src/main.rs`
(clap definitions):
`logicodex compile <FILE> [-o OUTPUT] [--emit-ir] [--object-only]
[--target native|host|freestanding|wasm] [--profile bare|std|safe|actor|service]`.
The D2 evidence README exercised `compile`, `-o`, `--target freestanding`, and
`--emit-ir` at `409d3a4`; those runs are not re-executed here.

| Contract | Status |
|---|---|
| CLI flag surface listed above | PASS (definitions verified at `02fbd7a`) |
| `logicodex compile examples/00_sanity.ldx -o OUT` (hosted build) | PASS — executed at `02fbd7a`: exit 0; `OUT` is an executable ELF x86-64 |
| `logicodex compile examples/freestanding/minimal.ldx --target freestanding --emit-ir -o OUT` | PASS — executed at `02fbd7a`: exit 0; `OUT` is LLVM IR |
| `logicodex compile examples/00_sanity.ldx --object-only -o OUT` | PASS — executed at `02fbd7a` with default native target: exit 0; `OUT` is an ELF x86-64 relocatable object. Not yet used for `.text` measurement |
| `--target` routing behavior after #137 | NOT_YET_VERIFIED by execution (#137 merged in baseline) |
| Selector for M00/M13 candidate mode (flag, profile, or patch) | NOT_YET_VERIFIED — none exists; no new CLI flag is authorized |
| `.text` extraction command | NOT_YET_VERIFIED |
| Harness / corpus runner | NOT_YET_VERIFIED — not written |

The three PASS rows above are command-contract probes only: they show that the
command surface runs at the pinned SHA. They are not M00/M13 evidence, do not
exercise any candidate, and do not make any `acceptance_rate`, `q`, metadata, check-count, or
`.text` claim.

Exact runnable command lines are added to this plan only after the contracts
above are verified by execution at the pinned SHA. None are listed here to avoid presenting
unverified commands as executable.

## 8. Negative cases

Each must be rejected (or fail deterministically) under the relevant candidate,
with the expected diagnostic recorded:

- M13: use after move; reference outliving its region; aliasing mutable
  reference; copy of an affine value.
- M00: capacity exceeded by constant initializer; constant out-of-range index;
  negative index; capacity overflow in arithmetic.
- M13/M00 string cases (ownership, allocation, bounds on string storage):
  deferred; no expected diagnostic is recorded because no verified string
  ownership candidate semantics exist. HG-7 stays `NOT_YET_EVALUATED`.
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

- claim native candidate execution or native performance today; native
  benchmark data still does not exist;
- claim M13 is implemented or that the frozen baseline subset exercises M13;
- evaluate HG-7 or any string-ownership result;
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
