# Stage B V1 Fuzzing (PR-24)

Authority: `docs/governance/stage-b-pr24-amendment-a24-1.md` (A24-1) and the PR-24 card in
`docs/governance/stage-b-remaining-work-replan-r2.md`. This file is the operating guide; the
amendment is the decision record.

## Purpose and D18 boundary

`fuzz/` is a standalone cargo-fuzz crate (`logicodex-fuzz`) that feeds arbitrary bytes through the
front end: lexer, parser, HIR lowering and `semantic_gate`. It is never a dependency of the compiler
(D18): `fuzz/Cargo.toml` declares its own `[workspace]`, depends on `logicodex = { path = ".." }`
only, and the root `Cargo.toml`, root `Cargo.lock` and root `rust-toolchain.toml` are unchanged.
Production builds stay on stable `1.100.0`.

**Errors are not findings.** Only panics, aborts, stack overflow, timeouts and OOM are.

## Pins

| Item | Value | Where |
|---|---|---|
| Nightly | `nightly-2026-12-01` | `fuzz/rust-toolchain.toml` (single source) |
| cargo-fuzz | `0.13.2` | `CARGO_FUZZ_VERSION` in the `ci.yml` `fuzz-smoke` job (CI is authoritative) |
| libfuzzer-sys | `=0.4.13` | `fuzz/Cargo.toml` |

CI reads the nightly channel from `fuzz/rust-toolchain.toml` and never repeats the date. If the
pinned nightly cannot be installed or cannot build `logicodex`, use the newest earlier dated nightly
that works (at most 14 days back, never an undated `nightly`) and record the date and reason in the PR
body and here. Fallback used: none.

## Layout

- `fuzz/src/pipeline.rs`: one function per stage (`lex`, `parse`, `lower`, `check`); each reuses the
  previous one. Uses only `logicodex::...` and `std`. `fuzz/src/lib.rs` is `pub mod pipeline;`.
- `fuzz/fuzz_targets/{lexer,parser,hir_lowering,semantic_gate}.rs`: at most 20 lines each. They
  convert bytes with `std::str::from_utf8` (invalid UTF-8 returns, as `read_to_string` would fail),
  call their stage and ignore `Ok`/`Err`.
- `fuzz/seed-corpus.sh`: builds seeds at run time (see Seeds).
- `tests/fuzz_pipeline_parity.rs`: includes `fuzz/src/pipeline.rs` with `#[path]` and asserts, for
  every no-import seed, that `pipeline::check(src).is_ok()` equals the exit status of
  `logicodex check <file>` (no `--grant`, no manifest).
- `fuzz/Cargo.lock` is committed, created from the root lock plus only the new packages.
  `scripts/dev/verify_fuzz_lock_parity.py` (with `--self-test`) checks that shared packages keep the
  same version and checksum. Never run `generate-lockfile` or `cargo update` for it.

## Run locally

From the repository root, with LLVM 23 as in `ci.yml`
(`LLVM_SYS_231_PREFIX`, `RUSTFLAGS=-L/usr/lib/llvm-23/lib`, `RAYLIB_NO_LINK=1`):

```bash
NIGHTLY=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' fuzz/rust-toolchain.toml)
cargo +"$NIGHTLY" install cargo-fuzz --version 0.13.2 --locked
cargo +"$NIGHTLY" metadata --locked --manifest-path fuzz/Cargo.toml --format-version 1 > /dev/null
./fuzz/seed-corpus.sh
for t in lexer parser hir_lowering semantic_gate; do
  cargo +"$NIGHTLY" fuzz run "$t" --sanitizer none --debug-assertions "fuzz/corpus/$t" -- \
    -runs=20000 -seed=1 -max_len=4096 -timeout=10 -rss_limit_mb=2048 -print_final_stats=1 -keep_seed=1
done
```

To check determinism (D24-4.2 rev, `docs/governance/stage-b-pr24-decision-a24-2.md`), do two
consecutive runs at the same head. Recreate the seed corpus before **each** run: libFuzzer writes new
inputs into the first corpus directory, so a run that starts from the previous run's corpus is not
comparable. Keep each run's log and report, per target, the `INITED` line (loaded inputs and corpus
bytes), the file count of `fuzz/corpus/<target>/` right before the run, and the final `cov:` / `ft:`
counts:

```bash
for run in 1 2; do
  ./fuzz/seed-corpus.sh
  for t in lexer parser hir_lowering semantic_gate; do
    cargo +"$NIGHTLY" fuzz run "$t" --sanitizer none --debug-assertions "fuzz/corpus/$t" -- \
      -runs=20000 -seed=1 -max_len=4096 -timeout=10 -rss_limit_mb=2048 -print_final_stats=1 -keep_seed=1 \
      2>&1 | tee "/tmp/fuzz-$t-run$run.log" | grep -E 'INITED|DONE|stat::number_of_executed_units'
  done
done
```

AddressSanitizer is not used in CI (the targeted code is safe Rust, and ASan with statically linked
LLVM 23 C++ is a link and runtime risk). It stays available locally: replace
`--sanitizer none --debug-assertions` with `-s address`.

## CI bounds

Job `fuzz-smoke` (`Fuzz smoke (V1)`) in `ci.yml`, triggered like the rest of `ci.yml` (pull request
to `main` and push to `main`). `timeout-minutes: 30`. It is blocking: a crash, timeout or RSS excess
fails CI. Every target runs with
`-runs=20000 -seed=1 -max_len=4096 -timeout=10 -rss_limit_mb=2048 -print_final_stats=1 -keep_seed=1`. On failure
`fuzz/artifacts/**` is uploaded as `fuzz-crashes` (14 days). The owner adds the job to required
checks after the first green run on `main` (D24-4.1).

### Determinism (D24-4.2 rev, A24-2)

Two consecutive runs at the same head, each starting from a freshly recreated corpus, must satisfy:

1. every target executes exactly 20000 units with return code 0 and no files in `fuzz/artifacts/`;
2. the libFuzzer `INITED` line of each target is identical in both runs (same number of loaded inputs,
   same corpus byte total). `-keep_seed=1` preserves the freshly generated seed corpus, so libFuzzer does
   not minimize it away and carry-over from earlier runs cannot change what is loaded;
3. the final `cov:` / `ft:` counts are reported, **not required to be equal**.
   The recorded A24-3 runs do differ; record the line `coverage variance: HashMap RandomState (diagnosed)`.

If (2) fails, the seed procedure is defective and is fixed in PR-24. Equal final coverage is not a pass
condition: the compiler uses `std::collections::HashMap`/`HashSet` with a per-process random seed, so
covered paths can differ between runs even with `-seed=1`. If `INITED` is equal and the final coverage
still differs, record both counts and the line `coverage variance: HashMap RandomState (diagnosed)`.
Do not set `RUSTFLAGS`, environment hooks or code changes to force hash determinism. Whether compiler
output is deterministic is a separate question (MOD-BC / Stage C input), not PR-24 scope.

## Seeds

No seed corpus is committed. `fuzz/seed-corpus.sh` copies every `examples/**/*.ldx` and
`tests/fixtures/**/*.ldx` of at most 4096 bytes, in sorted order, into `fuzz/corpus/<target>/`
(git-ignored, recreated each run). All targets use the same set. Regression reproducers live in
`fuzz/regressions/<target>/<id>.ldx` (at most 4096 bytes, minimized with `cargo fuzz tmin`); the
script copies them into the corpus too.

## Crash triage

Reproduce, minimize (`cargo fuzz tmin`), then classify. Record each as `F-FUZZ-NNN` in the PR body.

| Class | Meaning | Policy |
|---|---|---|
| C1 | Panic in `lexer.rs`, `parser.rs`, `hir.rs`, `semantic_gate.rs` | Fix in PR-24 only if the change stays in the panicking function or a direct helper, the input becomes an existing diagnostic (or the existing ICE path), no new diagnostic identity or catalog key, the suite stays green, and a regression reproducer plus a root test through the binary are added |
| C2 | Stack overflow from nesting | Parser limits `MAX_NESTING_DEPTH = 128` for expressions, blocks and types, and `MAX_CHAIN_HEIGHT = 4096` for one operator or postfix chain; key `parser.nesting_too_deep`; the compiler runs on its own 512 MiB stack (tests: `tests/parser_nesting_limit.rs`, `tests/aud_compiler_inputs.rs`) |
| C3 | Timeout / OOM | Do not fix; stop and report with reproducer and profile |
| C4 | Crash in codegen, layout, `lib/**` or outside C1 | Stop and report; a finding about the target composition |

Recorded: F-FUZZ-001 (C1; root cause `Parser::previous` underflow at `current == 0`;
reproducer `fuzz/regressions/parser/f-fuzz-001.ldx`, test `tests/fuzz_f001_empty_source.rs`).
Fix (A24-3): `previous()` and `previous_statement_end()` use `saturating_sub(1)`, so the
first token stands in before the first consume. The `Parser::parse` guard added earlier
was removed (A24-3 D24-3.3); one mechanism, at the root. Guard outcome comparison:
with the guard an empty source exits 1 with "expected program text"; without it the same
source exits 0 (`semantic validation succeeded`). The outcomes differ, so the guard is not
retained; the outcome is reported to the owner, not adjusted.

CPB-3 API freeze input: `Parser::new(Vec::new())` (no `Eof`) is a library-API precondition
that the lexer always meets; it is unchanged and not reachable from any fuzz target.

## Divergences from `logicodex check` (MOD-BC input)

`pipeline.rs` mirrors `validate_file` in `src/main.rs`. It differs on purpose:

1. no module loading (no filesystem access from fuzz input; programs with imports return early);
2. no `validate_capabilities` (CLI-level, AST-only);
3. no manifest discovery;
4. the default `IoGate` (no `--grant`): hosted Linux x86_64 with console only.

This duplicated composition is **MOD-BC input**: MOD-BC (single module graph / `ValidatedHir`) will
replace it with the one library entry point. It is not fixed here.

## Policy-gate fix (A17-1 section 6.2, D24-8)

`gatekeeper.yml` had four defects, all fixed in PR-24:

- stale labels: three gates read the event payload, which "Re-run jobs" replays; all gates now read
  labels live (`gh api repos/$REPO/issues/$PR/labels`, via `env:`);
- label race: `concurrency` group `gatekeeper-<pr>` with `cancel-in-progress`;
- shell quoting: label data is never interpolated into a `run:` body;
- dead exclusion filter: the size filter matched anchored paths against `numstat` lines that start
  with counts, so lockfiles and `.github/workflows/` were counted. The decision now lives in
  `scripts/dev/evaluate_size_gate.py`, which matches exclusions on the path column only.

`scripts/dev/evaluate_policy_summary.py` was verified, no defect. The three evaluator self-tests run
in `make quick`/`make integrity` (through `verify_architecture_change_control.sh`) and in the
`Verify policy evaluators` step of the `ci.yml` `check` job.
