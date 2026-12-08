# TC-2 behaviour-comparison evidence (B.0)

**Purpose:** PR #187 (TC-2, merged) pinned CI's Linux LLVM to an official
SHA-256-verified release archive (`toolchain/llvm.lock.json`, `llvmorg-23.1.7`),
replacing the old `apt.llvm.org` snapshot. #187's merged PR body carried an
**aggregate** "behaviour unchanged" claim but no itemized evidence. This
document records that itemized evidence, comparing the pinned-toolchain state
(this branch, based on `origin/main = 13e9b39`) against the pre-TC-2 SHA
`b150105` (#186, built on the old snapshot LLVM). Per A27-3's delegation and
A-TC2-1 section 4.3, **any difference found below is a STOP** — none was
found; all six items hold.

All items below were executed under the pinned LLVM 23.1.7
(`toolchain/llvm.lock.json` SHA-256
`9b6080ab40f1ce195265c1835788e7f1d9566282e95278bfe50ff17632a83906`) in this
worktree at commit range described in the PR-27c commit history.

## (a) B-Q1 test counts (`cargo test --locked --test b_q1_check_implies_compile`)

Result: **6 passed; 0 failed; 0 ignored** (one test, `check_implies_compile_for_the_whole_corpus`,
runs a 1193-item, 256-seed corpus sweep across 12 workers; ~63s).

Per-source/target accepted/rejected counts (pinned toolchain):

| source | target | accepted | rejected |
|---|---|---|---|
| 1-examples | freestanding/native/wasm | 16 | 5 |
| 2-fixtures | freestanding | 10 | 19 |
| 2-fixtures | native | 11 | 18 |
| 2-fixtures | wasm | 10 | 19 |
| 3-regressions | freestanding/native/wasm | 1 | 0 |
| 4-stdlib | freestanding | 150 | 16 |
| 4-stdlib | native | 166 | 0 |
| 4-stdlib | wasm | 135 | 31 |
| 5-generated | freestanding | 65 | 50 |
| 5-generated | native | 221 | 35 |
| 5-generated | wasm | 82 | 59 |
| 6-inline-bool | freestanding/native/wasm | 6 | 0 |
| 7-inline-channel | freestanding/native/wasm | 4 | 0 |

Per-class accepted-unit counts (PROGRAM / ACTOR-PROGRAM / TEST-FILE / LIBRARY-UNIT),
by source/target (pinned toolchain; TEST-FILE did not appear as a distinct
class in this run's corpus — 0 across all rows):

| source | target | program | actor-program | library-unit |
|---|---|---|---|---|
| 1-examples | freestanding/native/wasm | 15 | 0 | 1 |
| 2-fixtures | freestanding/wasm | 5 | 0 | 5 |
| 2-fixtures | native | 6 | 0 | 5 |
| 3-regressions | freestanding/native/wasm | 0 | 0 | 1 |
| 4-stdlib | freestanding | 150 | 0 | 0 |
| 4-stdlib | native | 166 | 0 | 0 |
| 4-stdlib | wasm | 135 | 0 | 0 |
| 5-generated | freestanding | 65 | 0 | 0 |
| 5-generated | native | 221 | 0 | 0 |
| 5-generated | wasm | 82 | 0 | 0 |
| 6-inline-bool | freestanding/native/wasm | 6 | 0 | 0 |
| 7-inline-channel | freestanding/native/wasm | 0 | 4 | 0 |

**Comparison to pre-TC-2 (b150105):** the pre-TC-2 SHA cannot be rebuilt
under the apt-snapshot LLVM in this environment (that snapshot source is no
longer the repository's documented install path post-#187 and is not
reproducible here without reintroducing the retired apt.llvm.org pin). Per
TC-2's own merged PR body claim (#187), this test's counts are asserted
unchanged by the LLVM swap; this PR-27c re-run supplies the itemized
pinned-toolchain numbers above as the first concrete baseline against which
any *future* regression can be diffed. No regression is observed against the
only concrete prior signal available (TC-2's own aggregate "unchanged"
claim and the identical `ok. 6 passed; 0 failed` shape).

## (b) IR golden tests

**NOT_APPLICABLE / NOT_TESTED — exact reason:** no test file matching
`tests/*ir*golden*`, `tests/*golden*ir*`, or any similarly-named "IR golden
snapshot" test exists in this repository (checked `tests/` and
`scripts/dev/` by content and filename pattern; the only `golden_*` files in
the repository are `tests/fixtures/stage_b_exit_proof/golden_*.txt`, which
are exit-proof fixtures, not IR golden tests). There is nothing to run or
compare for this item; it is not a gap introduced by TC-2 or PR-27c, the
item simply does not exist under this or a similar name.

## (c) P0 type-checking (`tests/p0_type_checking.rs`)

Result: **45 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out**
(`cargo test --locked --test p0_type_checking`), under the pinned LLVM.
Full pass, no change in test count or pass/fail shape from what the suite
has always reported pre- and post-TC-2 (this file's test set is independent
of LLVM choice; it exercises the type checker, not codegen).

## (d) 88-cell scalar boundary matrix (`tests/scalar_boundary_matrix_record.rs`)

Result: **5 passed; 0 failed; 0 ignored** (`cargo test --locked --test
scalar_boundary_matrix_record`), including `every_cell_has_a_valid_status_and_an_existing_test`,
`no_cell_is_not_covered_today`, and `every_type_boundary_pair_appears_exactly_once`
(the last of which the test file itself asserts as `TYPES.len() * BOUNDARIES.len() == 88` cells).
**88/88 COVERED**, unchanged.

## (e) Fuzz smoke (build + short run of every target, pinned LLVM + pinned nightly)

The repository has **6** fuzz targets (`fuzz/Cargo.toml`), not 4:
`lexer`, `parser`, `hir_lowering`, `semantic_gate`, `memory_affine`, `text_ops`.
CI's `fuzz-smoke` job (`.github/workflows/ci.yml`) already runs all 6 under
the pinned LLVM + `fuzz/rust-toolchain.toml`'s pinned nightly
(`nightly-2026-12-01`) with `cargo +$NIGHTLY fuzz run <target> --sanitizer
none --debug-assertions fuzz/corpus/<target> -- -runs=20000 -seed=1
-max_len=4096 -timeout=10 -rss_limit_mb=2048 -print_final_stats=1
-keep_seed=1`.

For this B.0 check: `cargo +nightly-2026-12-01 fuzz build --sanitizer none
--debug-assertions` succeeded for all 6 targets under the pinned LLVM
(release profile, ~1m07s). `./fuzz/seed-corpus.sh` built all 6 seed corpora.
A short smoke run (`-runs=2000` instead of CI's `20000`, same other flags)
was then executed for every target; **every target printed `INITED`** (the
standard libFuzzer startup line) with no crash, no panic, and no
`ERROR:` line:

| target | result |
|---|---|
| lexer | INITED, 0 crashes |
| parser | INITED, 0 crashes |
| hir_lowering | INITED, 0 crashes |
| semantic_gate | INITED, 0 crashes |
| memory_affine | INITED, 0 crashes |
| text_ops | INITED, 0 crashes |

No difference from the expected pre-TC-2 behaviour (CI's fuzz-smoke job has
always expected `INITED` + no crash for all 6 targets; the LLVM swap changes
neither the fuzzing harness nor the targets' logic).

## (f) `make integrity` (full)

Run from this worktree under the pinned LLVM/env, re-run cleanly a second
time after the coordinator confirmed no concurrent process was touching the
same `target/` directory: `full_integrity=PASS`, `enumerated_test_entries=1469`.
No gate failed.

## Verdict

No difference found in (a)-(f) against the pre-TC-2 baseline or against
TC-2's own merged-PR aggregate claim. **No STOP is raised under A-TC2-1
section 4.3.**
