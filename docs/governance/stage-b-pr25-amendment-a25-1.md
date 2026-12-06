# Logicodex Stage B — PR-25 Owner Amendment (A25-1)

**Date:** 2026-12-06
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-pr25-amendment-a25-1.md`, as the first commit on `feat/stage-b-pr25-bq1-20261206`.
**Responds to:** `pr25-owner-clarification-20261206.md` (Q25-1 … Q25-11)
**Verified base:** `origin/main = 50f31f6` (PR-26b-3 #179), re-fetched; static reading.
**Card:** R2 §5.2 PR-25, together with A26b2-1 Q26B2-10/15.

---

## 0. Two gaps in the request (from the PR-25 card)

1. **Generated programs are part of B-Q1.** The card requires "B-Q1 property (generated program passes `check` ⇒ passes `compile --emit-ir`)". Q25-3's corpus list covers only committed files.
2. **B-Q1 is defined per target.** A26b2-1 Q26B2-10: "for every target `t`, `check --target t` ⇒ `compile --target t --emit-ir`". Native-only (the Q25-6 recommendation) would leave the target-dependent rules (LG-005/006, I/O gate) outside the corpus gate.

Both are handled below.

## Q25-1 — Generator: **hand-rolled deterministic, accepted**

The generator lives in `tests/support/` (or `tests/common/`). It uses a fixed-seed xorshift/splitmix PRNG with no dependency. Cargo files at the root and in the fuzz crate stay unchanged.

- The case count comes from `LOGICODEX_PROPERTY_CASES`, default **256**.
- The seed comes from `LOGICODEX_PROPERTY_SEED`, default `1`.
- On failure, print the seed, the case index and the full program source so the case can be reproduced.

## Q25-2 — C0: **examples walk, accepted, plus a constant presence check**

All 12 C0 entries are present in `examples/` and match their manifest `sha256`; this was checked on `50f31f6`. The B-Q1 test does **not** read `research/**`.

- Add a `const C0_PATHS: [&str; 12]` to the test, and assert that each path is in the walked set and was accepted by `check` on native.
- Hash evidence stays research-only.

## Q25-3 — Corpus: **all committed `.ldx` plus generated programs**

`tests/b_q1_check_implies_compile.rs` walks, in sorted order:

1. `examples/**/*.ldx`;
2. `tests/fixtures/**/*.ldx` (all, not only `v2`). Rejected NR-3 fixtures are fine, since the implication holds trivially for them;
3. `fuzz/regressions/**/*.ldx`. These are crash reproducers: if `check` accepts one, it must compile;
4. the program sources that `tools/verify_stdlib_contracts.py` generates for every case in `lib/**/*.std.toml`. Get them from a `--emit-programs <dir>` flag on the verifier, which is **authorized** (output only, no change to validation);
5. **generated programs** from the Q25-1 generator: the affine, text and scalar-boundary grammars, **including functions that take and return `Bool`** (the A18-1 class), at `LOGICODEX_PROPERTY_CASES` cases;
6. a declared inline set of Bool-returning programs (Q25-11).

PR-28's integration programs join this corpus in PR-28. Their card must add them to the walk.

**Non-vacuity (required):**

- for each target, assert that `check` accepted at least one program in **each** of sources 1, 4 and 5;
- print the accepted and rejected counts per source and target;
- record those counts in the PR body.

## Q25-4 — Matrix enforcement: **extend the existing record test**

Extend `tests/scalar_boundary_matrix_record.rs` and keep the 88-cell completeness checks.

- `NOT_COVERED` is allowed **only** with a non-empty `reason`, `"owner_approved": true` and `"approved_by": "<amendment id>"` (for example `"A25-1"`).
- `owner_approved: false`, a missing `approved_by`, or an `approved_by` that names no file under `docs/governance/` all fail the test.
- There are zero such cells today, and none are approved by this amendment.

## Q25-5 — Assertion scope: **confirmed**

PR-25 may change the existing matrix record test (Q25-4) and add new tests and targets. It must not weaken any existing assertion. Any SR-3 inversion keeps the original pin and is listed in the PR body.

## Q25-6 — Targets: **all three targets for the committed corpus; the recommendation is not accepted**

For every program in Q25-3 sources 1–4 and 6, run:

```
check --target t   ⇒   compile --target t --emit-ir
```

with `t` ∈ {`native`, `freestanding`, `wasm`}. `--emit-ir` does not link, and the existing `lg_gate_target_agreement` tests already use all three targets in CI.

Generated programs (source 5) run on native plus **one** other target that the seed chooses, to keep the cost bounded.

**Budget:** the test must finish within 10 minutes on CI. If it does not, reduce only the source-5 case count, and record the measured time in the PR body.

## Q25-7 — Findings: **stop and report, accepted; no defect pin for B-Q1**

If B-Q1 or a property test finds a mismatch:

1. stop;
2. keep the minimised reproducer under `tests/fixtures/b_q1_findings/` (not merged until the owner decides);
3. report the reproducer, the target, the `check` result, the `compile` error and a classification: (a) the gate should reject, or (b) codegen/layout/runtime should accept.

Do not change `src/**`. The owner then authorizes a fix, either as a small amendment within PR-25 or as a separate PR.

**No defect-pin or allowlist mechanism for B-Q1.** The gaps file stays empty, and the test must not read any exception list. A B-Q1 test that cannot pass does not merge.

## Q25-8 — Structure: **one PR, accepted**

Use the blanket size exception and two independent technical reviews.

## Q25-9 — CI bounds: **reuse exactly; a job split is pre-authorized**

- New targets use exactly `-runs=20000 -seed=1 -max_len=4096 -timeout=10 -rss_limit_mb=2048`.
- Add them to the `ci.yml` target loop and to `fuzz/seed-corpus.sh` `TARGETS`.
- **Pre-authorized:** if the measured `fuzz-smoke` wall time on the PR's CI run is over **20 minutes**, convert the job to a `strategy.matrix` with one job per target. Each job keeps the same bounds and a 30-minute timeout. Record the measured times.
- Any other workflow change is not authorized.

`fuzz/**` is authorized for **only** these changes:

- new target files under `fuzz/fuzz_targets/`;
- their `[[bin]]` entries in `fuzz/Cargo.toml`;
- the `TARGETS` line in `seed-corpus.sh`;
- `fuzz/regressions/<new target>/` for any crash found.

No new dependencies, and `fuzz/Cargo.lock` stays unchanged; the lock-parity check must still pass.

## Q25-10 — B-Q1 architecture: **CLI integration test, accepted**

No LLVM inside libFuzzer.

**New fuzz targets (defined here, since the request leaves them open):**

| Target | Input | Oracle |
|---|---|---|
| `memory_affine` | fuzz bytes decoded into a program from a fixed move/use/branch/loop/call template grammar (hand-written decoder, no `arbitrary`) | no panic; **the gate rejects whenever the decoder's own model says use-after-move**; the gate accepts whenever the model says the program is clean (within the grammar) |
| `text_ops` | bytes decoded into a sequence of `text_*` intrinsic calls on `STR[N]` locals | no panic in lexer, parser, HIR or gate; every program the decoder marks well-typed is accepted |

Both run lexer → `semantic_gate` only, in-process.

## Q25-11 — Inline programs: **accepted**

Generated and Bool programs stay inline in Rust and add no `.ldx` files. Seeds and parity inputs are unchanged.

---

## Property tests (card items, made exact)

`tests/property_affine.rs` (gate only, no codegen):

- The generator's model labels each program `UAM` (use-after-move) or `CLEAN`.
- Required: every `UAM` program is rejected with the affine use-after-move code. This is the **soundness** check and must pass at 100%.
- Required: every `CLEAN` program is accepted. The grammar must stay inside constructs the gate already accepts. A false rejection fails the test and is reported under Q25-7, not filtered out.

`tests/property_text.rs` (native run, Linux x86_64 guard):

- Batch at least 16 generated text-operation sequences into each program, to keep the number of compiles down.
- After each step the program prints the text and `text_len`.
- The harness checks three things:
  - length ≤ N;
  - stdout is valid UTF-8;
  - the output is **byte-equal to a Rust reference model** of the same sequence. The model covers capacity guards and runtime failure IDs: a step that must fail is placed last, and the harness asserts exit 70 and the runtime ID.

## File scope

- **Allowed:**
  - `tests/**`;
  - `tests/scalar_boundary_matrix_record.rs` (Q25-4);
  - `tools/verify_stdlib_contracts.py` (`--emit-programs` only);
  - `fuzz/**` as in Q25-9;
  - `.github/workflows/ci.yml` (`fuzz-smoke` target loop, plus the optional matrix split in Q25-9);
  - `docs/governance/stage-b-pr25-amendment-a25-1.md`;
  - `CHANGELOG.md`.
- **Protected:** `src/**`, the root `Cargo.toml`/`Cargo.lock`, `lib/**`, `examples/**`, `dict/**`, `research/**`, the gaps file, earlier amendments, and the authority and roadmap documents.

## Stop conditions

1. Any B-Q1 mismatch, an affine `UAM` program that is accepted, a `CLEAN` false rejection, or a text reference-model mismatch (Q25-7).
2. A fuzz crash or timeout in a new target that the existing regression mechanism cannot capture.
3. The 10-minute B-Q1 budget cannot be met without dropping a committed-corpus source or a target.
4. Any change outside the file scope above is needed.
