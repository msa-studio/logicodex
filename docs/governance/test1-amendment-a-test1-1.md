# Logicodex — TEST-1 Owner Amendment (A-TEST1-1): faster full validation without losing coverage

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/test1-amendment-a-test1-1.md`.
**Base:** `origin/main = e151c6d` (DOC-1 #181 merged). Static reading; timings must be measured (§2).

## 0. Problem

`make integrity` now takes about 30 minutes. A static reading of `scripts/dev/verify_full_integrity.sh`, `Makefile`, `Cargo.toml` and `ci.yml` finds **repetition, not excess coverage**:

| # | Repetition | Where |
|---|---|---|
| R1 | `cargo check --all-targets` runs after `cargo clippy --all-targets`, but clippy already type-checks every target | integrity gates `clippy` → `check` |
| R2 | `cargo test --test semantic_authority_boundary` runs again after the full `cargo test` already ran it | integrity gate after `cargo test --quiet` |
| R3 | `verify_stdlib_stage0.sh` runs `cargo build` plus seven `stdlib_core_*` test binaries already run by the full `cargo test` | `stdlib_stage0` gate |
| R4 | `cargo build --release` (`lto = "fat"`, `codegen-units = 1`, the slowest build in the repo) is used locally only to run the stdlib contract cases. The CI `test` job also does a release build **and** a debug build in one job | integrity `release` gate; CI `test` job |
| R5 | 85 integration-test binaries; 38 link the `logicodex` crate, so LLVM is linked statically into each | `tests/*.rs` |
| R6 | Process: a standalone full `cargo test` was run after `make integrity`, which already runs it | agent practice |

## 1. Principles (non-negotiable)

1. **Every `#[test]` runs exactly once per full run.** No test is deleted, ignored or skipped, and no assertion is weakened.
2. **No reduction of Stage B gate strength.** That covers B-Q1 (3 targets, A25-3/A25-4 classes), `no_unknown_after_gate`, the property tests and fuzz determinism (A25-1 defaults, including 256 cases), the P0 rows, the matrix, contract cases, and both QEMU boots.
3. **CI stays the authority.** Local tiers may be faster, but CI runs everything in §3 Tier 2 on every PR.
4. **Measure before and after**, on the same host and toolchain, and report honestly.

## 2. Baseline measurement (first, before any change)

On the evidence host, from a clean `target/`:

1. `make integrity` with per-gate wall time (the existing logs plus `time`).
2. `cargo test --no-run --timings`: build time per unit, and **link time per test binary** (keep the HTML report).
3. Run time per test binary: run each `target/debug/deps/<test>-*` with `time`, and list the top 15.
4. CI: per-job wall time on the last green `main` run.

Report a table: gate or binary → build s → link s → run s.

## 3. Target design: three tiers

| Tier | Command | Purpose | Contents | Target time (local) |
|---|---|---|---|---|
| **0 — quick** | `make quick` | dev loop | unchanged | unchanged |
| **1 — full** | `make integrity` | pre-push / pre-merge | all governance checks; fmt; clippy (**no** separate check); **one** debug `cargo test` (every test once); contract validate + hashes + `--run-cases` on the **debug** binary; stdlib-stage0 doc/file checks **without** re-running tests; CPB runway; both QEMU boots; freestanding validator | **≤ 15 min** after Phase 1 |
| **2 — release** | `make integrity-release` (new) | CI and pre-release | `cargo build --release` + contract `--run-cases` on the release binary | CI only by default |

**CI layout:**

- move the release build and the release contract cases out of the `test` job into a **new parallel job, `release-build`**, so the `test` job does one debug build only;
- the other jobs stay as they are;
- update the `check` job's integrity-runner contract greps (`ci.yml` "Verify integrity runner contracts") to the new script content. Keep a grep for every gate that remains, and add greps for `integrity-release` and `release-build`.

## 4. Phase 1 (this PR): remove repetition R1–R4, R6

1. **R1:** drop the `cargo check --all-targets` gate from the **full** integrity script. `verify_quick_integrity.sh` keeps its `check`.
2. **R2:** drop the standalone `semantic_authority_boundary` re-run. Keep a named gate that **greps the full `cargo test` log** for that binary's result line and fails unless it shows `test result: ok` with the expected count. Visibility stays the same with no re-run.
3. **R3:** add `SKIP_CARGO=1` support to `verify_stdlib_stage0.sh`, which skips its `cargo build` and `cargo test` and keeps every doc and file check. Full integrity calls it with `SKIP_CARGO=1`; standalone use is unchanged.
4. **R4:** in full integrity, run contract cases with `--bin target/debug/logicodex`. Move `cargo build --release` and the release contract cases to the new `make integrity-release` target and the new CI `release-build` job.
5. **R6:** add to `AGENTS.md` (process note): "`make integrity` already runs the full `cargo test`; do not run it again afterwards unless asked."
6. Re-measure (§2) and report before and after. **Acceptance:**
   - `enumerated_test_entries` is identical before and after, with no test lost;
   - every remaining gate name appears in the summary;
   - CI green, with the job layout as in §3;
   - local full integrity ≤ 15 min, or the measured reason why not.

## 5. Phase 2 (separate PR, owner window): reduce link cost R5

Proposed only. **Not authorized here.** Decide from Phase 1 data.

- **Option A: consolidate integration tests** into a few binaries (for example `tests/it_semantic/`, `tests/it_codegen/`, `tests/it_native/`, `tests/it_governance/`, each a `main.rs` with `mod` files). Same tests, fewer LLVM links. This touches every `tests/*.rs` path, so it must run in a window with **no open PR that changes `tests/**`**. Recommended window: right after PR-29, or after Stage B closure (as part of MOD-BC).
- **Option B: faster linker or less debuginfo** (`lld`/`mold`; `[profile.dev] debug = "line-tables-only"` or `[profile.test]`). This changes the toolchain or `Cargo.toml` policy and needs its own owner record.
- **Option C: parallel test-binary runner** (for example `cargo-nextest`). This is new tooling and needs its own owner record.

## 6. File scope (Phase 1)

- **Allowed:**
  - `scripts/dev/verify_full_integrity.sh`;
  - `scripts/dev/verify_stdlib_stage0.sh` (the `SKIP_CARGO` switch only);
  - `Makefile` (new `integrity-release` target);
  - `.github/workflows/ci.yml` (the `test` job split, the new `release-build` job, and the integrity-runner contract greps);
  - `AGENTS.md` (the process note);
  - `CHANGELOG.md`; this record.
- **Protected:** `src/**`, `tests/**`, `Cargo.*`, `rust-toolchain.toml`, `fuzz/**`, `lib/**`, `examples/**`, LLVM/toolchain pins, all Stage B amendments, and authority and roadmap documents.

## 7. Sequencing and stop conditions

**Sequencing:** TEST-1 Phase 1 touches no `tests/**` or `src/**`, so it can run in parallel with PR-26b-4 and PR-27 without conflict. Merge it when ready; the other branches merge `origin/main` afterwards.

**Stop conditions:**

1. Any test count or gate disappears.
2. Any test result changes.
3. Phase 1 needs a change outside §6.
4. Measured savings are under 20% (report the data and wait).
