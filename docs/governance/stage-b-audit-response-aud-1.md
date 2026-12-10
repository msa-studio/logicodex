# Logicodex Stage B — Response to the Stage B Engineering Audit (AUD-1)

**Date:** 2026-12-03
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `2ad6e41a7441d855dc6a0fc21a38129e3ad71d20` (#166)
**Input:** third-party Stage B audit delivered by the owner on 2026-12-03 (verdict GO; 8.5/10; five qualification gates B-Q1..B-Q5)
**Commit as:** `docs/governance/stage-b-audit-response-aud-1.md` (docs-only; may ride as the first commit of the next open PR)
**PR order:** unchanged. This document accepts the audit, verifies its findings against the code, and maps every action to an existing planned PR. One planned PR (PR-26) is delivered as two PRs, PR-26a and PR-26b, in the same position.
**Status:** OWNER DECISION — effective when committed or handed to the agents by the owner.

---

## 1. Verdict on the audit

The audit's direction verdict (GO, no redesign, no scope expansion, no Stage B closure yet) is **accepted**. Its findings were checked against the repository; results below. Where the audit and the master plan differ, the resolution is stated.

| # | Audit finding | Verified at `2ad6e41` | Resolution |
|---|---|---|---|
| A | PRs are getting large (#150, #161, #163, #165 > 1,000 changed lines) | Consistent with recorded size exceptions | Accept. Add review-depth rule (section 3.1); keep size as a signal, not a gate |
| B | `semantic_gate.rs` / `codegen.rs` concentration | Consistent | Accept; **no refactor now**. Record a post-closure modularization item (FUT-33) |
| C | F32/F64: literals and casts only; **arithmetic and comparison not implemented**, while the roadmap lists "F32/F64 literals **and arithmetic**" for Stage B | **Confirmed.** `master-roadmap.md:177` requires arithmetic; the F64 RFC is a typed-input foundation; master-plan NU-5 did not add arithmetic. Planning gap | New scope in **PR-26a** (section 2.1) |
| C2 | Floats carried as IEEE bits in the `i64` working value | Consistent with #165 | Accept as Stage B representation; add correctness tests (section 2.1) and cost measurement (PR-27). Representation review → FUT-34 |
| D | By-value array parameters pass `check` but fail in codegen | **Confirmed** (`tests/core_array_stage1.rs:110-120`) | Already assigned to PR-26 by A17-1 §6.1; now **PR-26b**. Add a general consistency gate (B-Q1, section 2.3) |
| E | Over-reliance on regression tests | Consistent | Accept. Add property/differential checks to existing PRs (section 2.3–2.4) |
| — | README still says "229 passing" | **Confirmed** (`README.md:65`) | PR-30 updates README maturity text (section 2.6) |
| — | Raw Linux syscalls: accept with monitoring | Consistent with D1/IO-6 | Monitoring = PR-17 syscall table test + FUT-13 |
| — | CPB-3 freeze only after integration and closure evidence | Consistent with plan (PR-30 last) | Accept; PR-30 entry gate strengthened (section 2.6) |

---

## 2. Actions mapped to planned PRs

### 2.1 PR-26a — Float arithmetic and comparison (new scope; position of PR-26)

**Decision NU-6.** Stage B implements for `F32` and `F64`: `+ - * /`, unary `-`, and comparisons `== != < <= > >=`, IEEE 754 semantics, no implicit conversions (NU-3 unchanged), no mixed `F32`/`F64` operands without a cast. Remainder `%` on floats, math functions and `NaN`/`Infinity` literals are out of scope (FUT-35).

- **Files:** `src/semantic_gate.rs` (operand typing), `src/codegen.rs` (bitcast to `float`/`double`, `fadd`/`fsub`/`fmul`/`fdiv`/`fneg`/`fcmp`, bitcast back), `dict/messages.json`, `tests/float_arithmetic.rs` (new).
- **Tests:** each operator for F32 and F64; `fcmp` ordered comparisons (`NaN != NaN` true, `NaN < x` false); signed zero preserved (`-0.0` bit pattern survives a round trip, `-0.0 == 0.0` true); division by zero gives `±inf` (no trap); bit patterns unchanged across `let`, parameters, returns and struct fields; mixed F32/F64 rejected; integer/float mixing rejected.
- **Cost evidence:** IR excerpt showing no more than one bitcast per operand per operation; record in PR body (feeds PR-27).
- **Entry gate:** PR-15 merged (met).

### 2.2 PR-26b — By-value array parameters + P0 type-checking evidence (former PR-26)

Unchanged from A17-1 §6.1 plus the original PR-26 evidence pack. Additional requirement from the audit: the P0 matrix includes the F32/F64 arithmetic rows from PR-26a. Entry gate: PR-26a merged.

### 2.3 B-Q1 — Acceptance/lowering consistency gate (added to PR-25 and PR-29/PR-30)

**Invariant:** every program accepted by `logicodex check` must compile, or be listed in a `known-lowering-gaps` file with a defect ID and its owning PR.

- **PR-25 (fuzz targets)** adds a property target: generated programs that pass `check` must pass `compile --emit-ir`; a failure is a crash-class finding.
- **PR-25** also adds `tests/b_q1_check_implies_compile.rs`: runs `check` and `compile` over `examples/`, `tests/fixtures/`, the C0 corpus and the V2 corpus; fails on any mismatch not listed in `docs/governance/stage-b-known-lowering-gaps.json`.
- The by-value array case is the first entry in that file (owner: PR-26b). The file must be **empty** for Stage B closure.
- **PR-29/PR-30** predicate: `stage-b-known-lowering-gaps.json` is empty.

### 2.4 Stronger evidence than regression tests (added to existing PRs)

| Evidence type | Where | What |
|---|---|---|
| Property-based | PR-25 | Affine engine: random move/branch/loop sequences never accept use-after-move; text intrinsics: random operation sequences keep length ≤ N and valid UTF-8 |
| Differential | PR-27 | Integer and float arithmetic results compared with a reference computed in Rust for the same inputs (bit-exact for floats) |
| Native execution | PR-27 | Freestanding execution for runtime IDs (already planned) |
| Fuzz | PR-24/25 | As planned + B-Q1 property |

### 2.5 B-Q2..B-Q5 — mapping

| Gate | Evidence | Owning PR(s) |
|---|---|---|
| B-Q2 Memory correctness (ownership, bounds, nested aggregates, aliasing, failure) | Soundness sweep (#156), F-TXT-001 (#163), PR-26b arrays, PR-25 property tests, PR-27 | PR-29 checks |
| B-Q3 Numeric correctness (integer boundaries, overflow, division, casts, F32/F64 arithmetic) | #162, #164, #165, PR-26a, PR-27 differential | PR-26b P0 matrix |
| B-Q4 Native usability | PR-28 exit proof **plus** integration suite (section 2.5.1) | PR-28 |
| B-Q5 Architecture integrity (single authority, no mandatory runtime, no hidden allocator) | `nm -u` checks per codegen PR; B-Q1 gate; reviewer audit | PR-29, PR-30 |

#### 2.5.1 PR-28 gains a cross-feature integration suite

`tests/stage_b_integration.rs` (new, in PR-28): at least 12 native programs combining features: generics × text (`Option<STR[N]>` through functions), `Result<I64, IoError>` × file I/O × text processing, arrays of integers × casts × float arithmetic, structs containing text passed and returned, passing modes × generics, Malay and English spellings of each program giving identical output. Each program has a golden stdout and exit code.

#### 2.5.2 PR-17 gains explicit I/O edge tests

In addition to A17-1 §5: partial write handling (write loop continues until all bytes are written or an error occurs; tested with a pipe whose reader consumes in small chunks), interrupted syscall retry (unit test of the retry loop with an injected `EINTR` result), open failure for a directory path, a non-existent path and a permission-denied path, capacity exhaustion exactly at N and N+1, EOF on an empty stdin.

#### 2.5.3 PR-27 gains memory-cost metrics

Beyond the planned metrics: stack frame size per function for the C0 corpus (LLVM stack-size section or `llc -stack-size-section`), bytes copied per by-value move of `STR[N]` and aggregates, `.text` size, and peak RSS of hosted runs (`/usr/bin/time -v` or `getrusage`). Reported for M13 and the M00 baseline.

### 2.6 PR-30 strengthened

- Entry gate adds: B-Q1..B-Q5 evidence table complete; `stage-b-known-lowering-gaps.json` empty; one **consolidated independent technical audit** (not an implementing agent) with separate MEM-B and Stage B / CPB-3 conclusions at one frozen candidate.
- Files add: `README.md` maturity section (test counts generated from the actual run, not typed by hand).

---

## 3. Process rules added

### 3.1 Review depth for large PRs

- PRs with more than **1,000 changed lines** (tests and docs included) need **two** independent reviews, and the PR body must state: the single responsibility of the change, any duplicated logic found and removed, and any temporary workaround with its defect ID and owning PR.
- A workaround without a defect ID and owning PR is a review BLOCK.

### 3.2 Defect pins are not feature evidence

A test that pins a known defect (SR-3) never counts as evidence that the feature works. Closure records (PR-29, PR-30) list every remaining defect pin; the list must be empty for closure unless the item is moved to the future register by owner decision.

### 3.3 Effort split until closure

Coordinator schedules remaining work so that integration testing, soundness audit and documentation are not left to the end: after PR-17, alternate implementation PRs with evidence PRs (PR-24/25, PR-26b, PR-27) instead of finishing all features first.

---

## 4. Future register additions

| ID | Item | Trigger | Target |
|---|---|---|---|
| FUT-33 | Split `semantic_gate.rs` and `codegen.rs` into cohesive internal modules (ownership, numerics, generics, text, arrays, FFI) under one authority | After Stage B closure, before Stage C features; only where maintainability problems are measured | C (start) |
| FUT-34 | Native float representation (`float`/`double` values instead of bits in `i64`), SIMD readiness, C ABI float passing | Stage C FFI/ABI work or PR-27 cost data | C |
| FUT-35 | Float `%`, math library, `NaN`/`Infinity` literals, exponent literals | Numeric Stage C | C |

---

## 5. Summary for agents

1. Continue the plan; no redesign, no new Stage C/D features.
2. PR-17 proceeds under A17-1, with the extra I/O edge tests in 2.5.2.
3. PR-26 becomes PR-26a (float arithmetic/comparison) then PR-26b (by-value arrays + P0 evidence).
4. PR-25 adds the B-Q1 property and corpus test; `stage-b-known-lowering-gaps.json` is created there with the by-value array entry.
5. PR-27 and PR-28 gain the metrics and integration suite above.
6. PR-30 requires the consolidated independent technical closure audit and a generated README maturity section.
