# Logicodex Stage B — PR-24 Amendment A24-1 (Owner Decisions) — rev 2, includes Erratum E1

**Date:** 2026-12-04
**Answers:** `pr24-clarification-request-20261204.md`
**Verified base:** `origin/main` = `0cc01c5` (PR-23 merged as #173)
**PR order:** unchanged. PR-24 stays **one PR**. No split into PR-24a/24b.
**Status:** PR-24 implementation is **UNBLOCKED** by this amendment.
**Revision:** rev 2 merges Erratum A24-1-E1 (§13). Rev 1 was committed as `8f87c6e`. The only content change from rev 1 is the F12 row in §0; everything else is identical apart from this header and §13.

This amendment makes technical decisions. The owner grants governance exceptions for the non-technical points (see §9).

---

## 0. Repository findings this amendment relies on

These were checked against `0cc01c5`. Re-verify them at PR start and record the result in the PR body.

| # | Finding | Location |
|---|---|---|
| F1 | Root `Cargo.toml` has an empty `[workspace]`. A crate in `fuzz/` without its own `[workspace]` fails to build ("not a member"). | `Cargo.toml` (end of file) |
| F2 | Root `rust-toolchain.toml` pins `1.100.0`. Any command run under the repo root resolves to stable unless overridden. | `rust-toolchain.toml` |
| F3 | The `logicodex` library always links `inkwell` (`llvm23-1`). The fuzz build therefore needs LLVM 23 and the same `LLVM_SYS_231_PREFIX`/`RUSTFLAGS`/`RAYLIB_NO_LINK` environment as `ci.yml`. | `Cargo.toml` `[dependencies]` |
| F4 | The `check` pipeline is composed in the **binary** (`v130_validate_file`, `src/main.rs` ~1290–1360), not in the library. Every struct it uses is `pub` in the library (`Lexer`, `Parser`, `TypeRegistry`, `ffi::raylib::*`, `hir::SymbolTable`, `hir::LoweringContext`, `ffi::CallableRegistry`, `ffi::CapabilityPolicy`, `semantic_gate::{SemanticContext, IoGate}`). | `src/main.rs`, `src/lib.rs` |
| F5 | Imports go through `lower_with_modules`, which reads files from disk. The no-import fast path is `module_loader::imports_of(&program).is_empty()` → `lower_program_with_tests`. | `src/main.rs` ~829–842 |
| F6 | The parser has **no nesting-depth limit**. Expressions, unary operators and blocks recurse without a bound. Deeply nested input can overflow the stack; this is a likely first fuzz finding. | `src/parser.rs` (`block`, `unary`, `primary`) |
| F7 | **Gatekeeper size exclusions are partly dead.** The filter is `grep -vE '^(Cargo\.lock\|.*\.lock\|…\|target/\|vendor/\|\.git/\|\.github/workflows/)'` applied to `git diff --numstat` lines. Those lines start with the counts (`12<TAB>3<TAB>path`). The anchored alternatives (`Cargo\.lock`, `target/`, `vendor/`, `\.git/`, `\.github/workflows/`) therefore **never match**. The `.*\.ext` alternatives match the extension text **anywhere** in the line, not only at the end of the path. Reproduced: `.github/workflows/ci.yml` **is counted** today. The clarification request's assumption that workflows are excluded is wrong. | `gatekeeper.yml` `check_size` |
| F8 | **Stale labels.** Size Check, Documentation Gate and Architecture Change Control read labels from `github.event.pull_request.labels`. That is the payload captured when the run started. "Re-run jobs" replays the old payload, so a label added afterwards is never seen. Only Phase Compliance fetches labels live. This is the most likely cause of PR #165 merging with Size/Summary FAIL after `size-exception` was added. | `gatekeeper.yml` |
| F9 | **Shell quoting.** Label JSON is pasted into shell inside single quotes: `LABELS_JSON='${{ toJson(github.event.pull_request.labels) }}'`, and also `'${{ steps.fetch_labels.outputs.result }}'`. Label objects include the free-text `description`. A `'` in any description breaks the script, and the description text is injected into the shell. | `gatekeeper.yml` (4 places) |
| F10 | `evaluate_policy_summary.py` maps job results correctly; its existing `--self-test` covers the mapping. No defect found. It runs locally (`verify_architecture_change_control.sh` ← `make quick`) but **not in CI**. | `scripts/dev/` |
| F11 | The master plan card already names the doc file `docs/architecture/stage-b-fuzzing.md`. | master plan §PR-24/25 |
| F12 | Dated nightly channel `nightly-2026-12-01` exists (manifest published 2026-11-30). `cargo-fuzz` latest is `0.13.2`. `libfuzzer-sys` latest is `0.4.13`. The approved stable Rust `1.100.0` dates from 2026-11-12. The nightly's own compiler version number is deliberately not recorded; the dated channel is the pin (A24-1-E1). | static.rust-lang.org, crates.io index |

---

## 1. Fuzz toolchain — **YES, separate pinned nightly**

- **D24-1.1.** PR-24 may introduce a nightly toolchain **only** for `fuzz/` and the fuzz CI job. All existing jobs and the compiler build stay on stable `1.100.0`. The root `rust-toolchain.toml` is unchanged.
- **D24-1.2.** The single source of the pin is `fuzz/rust-toolchain.toml`:
  ```toml
  [toolchain]
  channel = "nightly-2026-12-01"
  profile = "minimal"
  ```
  In CI, read the channel from that file and invoke `cargo +"$NIGHTLY" fuzz …` from the repo root. Never hard-code the date a second time in `ci.yml`.
- **D24-1.3.** If `nightly-2026-12-01` fails to install, or fails to build `logicodex` for a toolchain reason, use the newest earlier dated nightly that works, going back at most 14 days. Record the date and the reason in the PR body and in `stage-b-fuzzing.md`. Do not use an undated `nightly`.

**Why:** cargo-fuzz needs `-Zsanitizer`/sancov flags that exist only on nightly. Keeping it in its own file and crate means it cannot leak into the production build (D18).

## 2. Smoke runner — **A, cargo-fuzz/libFuzzer** (mandatory)

- **D24-2.1.** Use the cargo-fuzz layout with libFuzzer. Option B (a stable driver) is not chosen.
- **D24-2.2.** The CI smoke runs with `--sanitizer none` and `--debug-assertions`:
  - Coverage-guided mutation (sancov) stays active.
  - Debug assertions turn integer overflow and `debug_assert!` into panics, matching the dev/test profile the compiler suite already uses.
  - ASan is not used in CI. The targeted code is safe Rust, and ASan with statically linked LLVM 23 C++ is a link and runtime risk with little benefit. ASan stays available locally (`-s address`). Document this.

**Why:** coverage guidance is the value of V1 fuzzing. A fixed-input driver would only re-test the corpus.

## 3. Tool versions

| Item | Decision |
|---|---|
| Nightly | `nightly-2026-12-01` (D24-1.3 fallback rule) |
| cargo-fuzz | `0.13.2` |
| Install | `cargo +"$NIGHTLY" install cargo-fuzz --version 0.13.2 --locked`; cache `~/.cargo/bin/cargo-fuzz` keyed by version + nightly |
| libfuzzer-sys | `=0.4.13` in `fuzz/Cargo.toml` |
| Where pins live | nightly: `fuzz/rust-toolchain.toml`. cargo-fuzz: `CARGO_FUZZ_VERSION: "0.13.2"` in the `ci.yml` fuzz job `env`. Both are restated in `stage-b-fuzzing.md`. CI is authoritative for cargo-fuzz. |

Do not use any prebuilt third-party action for cargo-fuzz. All other actions use the same pinned versions the existing `ci.yml` jobs already use.

## 4. Deterministic bounds and CI status

Every target runs with these libFuzzer flags:

```
-runs=20000 -seed=1 -max_len=4096 -timeout=10 -rss_limit_mb=2048 -print_final_stats=1
```

| Item | Value |
|---|---|
| `-runs` | 20000 per target |
| `-seed` | 1 |
| `-max_len` | 4096 bytes |
| `-timeout` | 10 s per input |
| `-rss_limit_mb` | 2048 |
| Job `timeout-minutes` | 30 (covers LLVM install, cold nightly build and the four runs) |
| Status | **Blocking.** The job fails CI when any target crashes, times out or exceeds RSS. |
| Trigger | Same as `ci.yml`: `pull_request` to `main` **and** `push` to `main`. The job goes in `ci.yml` (job id `fuzz-smoke`, name `Fuzz smoke (V1)`), not in a new workflow. |
| On failure | Upload `fuzz/artifacts/**` as a workflow artifact (`fuzz-crashes`, retention 14 days). |

- **D24-4.1 (owner action, outside the PR):** after the first green run on `main`, the owner adds `Fuzz smoke (V1)` to the required checks in branch protection.
- **D24-4.2 (determinism):** record the four `stat::number_of_executed_units` lines and the final coverage counts from two consecutive runs at the same head in the PR body. Equal counts are expected. If they differ, report it; do not loosen the bounds.

## 5. Targets and corpus

- **D24-5.1.** There are exactly four targets: `lexer`, `parser`, `hir_lowering`, `semantic_gate`. Memory and text targets, property tests and B-Q1 stay in PR-25. The master-plan line "text intrinsics end-to-end" belongs to PR-25 per R2.
- **D24-5.2. Shared pipeline module.** Create `fuzz/src/lib.rs`, a private fuzz-crate library (`logicodex-fuzz`). It holds one function per stage, and each stage reuses the previous one:
  1. `lex(&str)` uses the **embedded default lexicon**, the same as `load_lexicon(None)`.
  2. `parse` uses `Parser::new(tokens).with_pipeline(CompilerPipeline::V130)`.
  3. `lower`:
     - If `module_loader::imports_of(&program)` is non-empty, it **returns early** (the input is ignored).
     - Otherwise it does exactly what `v130_validate_file` does: `TypeRegistry::new()`, then `ffi::raylib::register_raylib_types`, then a fresh `SymbolTable` and `LoweringContext`, then `lower_program_with_tests(program, TestSelection::All)`.
  4. `check` runs `register_raylib_functions` into a fresh `CallableRegistry`, then `CapabilityPolicy::with_runtime_builtins()`. It builds the native `IoGate` the way `io_gate_for` does on CI's host with no `--grant` and no manifest: `IoGate { target: TargetClass::HostedLinuxX86_64, grants }`, where `grants` is the default with `console = true` only. Then it builds the `SemanticContext` with the same field values as `main.rs` and calls `check_lowered_module`.
  - Each target file under `fuzz/fuzz_targets/` is ≤ 20 lines. It converts the bytes with `std::str::from_utf8` (invalid UTF-8 → return, the same as `read_to_string`), calls its stage, and ignores `Ok`/`Err`.
  - **Errors are not findings. Only panics, aborts, stack overflow, timeouts and OOM are findings.**
- **D24-5.3. Divergences.** The fuzz pipeline intentionally differs from `check` in four ways. List them at the top of `fuzz/src/lib.rs` and in `stage-b-fuzzing.md`:
  - no module loading (no filesystem access from fuzz input);
  - no `validate_capabilities` (CLI-level, AST-only);
  - no manifest discovery;
  - the default `IoGate` (no `--grant`).
  - Cite the `main.rs` function the composition mirrors. MOD-BC (single module graph / `ValidatedHir`) will replace this copy with the one library entry point. Record it as **MOD-BC input** in the doc; do not fix it now.
- **D24-5.4. Corpus.**
  - **No copied seed corpus is committed.** A script `fuzz/seed-corpus.sh` builds the seeds at run time. It copies every `examples/**/*.ldx` and `tests/fixtures/**/*.ldx` that is ≤ 4096 bytes, in sorted order, into `fuzz/corpus/<target>/` (git-ignored, recreated each run). All four targets use the same seed set.
  - **Committed inputs are allowed only as regression reproducers**, in `fuzz/regressions/<target>/<id>.ldx`, each ≤ 4096 bytes and minimized with `cargo fuzz tmin`. The seed script also copies them into the corpus.
  - **Why:** zero duplication and no drift; the seeds always match the commit under test.
- **D24-5.5. Fuzz tests.** The fuzz crate is not run by `cargo test` at the root. To check that the shared pipeline module is wired the same way as production, add `tests/fuzz_pipeline_parity.rs` at the root. It must not depend on the fuzz crate. Instead:
  - put the composition in `fuzz/src/pipeline.rs`. It uses only `logicodex::…` and `std`, with no `libfuzzer-sys`. `fuzz/src/lib.rs` is just `pub mod pipeline;`;
  - the root test includes that same file with `#[path = "../fuzz/src/pipeline.rs"] mod pipeline;`, so the test and the fuzz targets exercise one source file;
  - for every no-import seed, assert that `pipeline::check(src).is_ok()` equals the exit status of `logicodex check <file>` (binary via `CARGO_BIN_EXE_logicodex`, no `--grant`, run in a temp directory without a manifest).
  - This is the one root-level test file PR-24 adds.

## 6. First-run crash policy

Triage every crash with a minimized reproducer. Never fix silently. Handle each class as below and record each one in the PR body as `F-FUZZ-NNN` (input, class, fix or deferral).

| Class | Policy |
|---|---|
| **C1. Panic** (unwrap, index, slice, overflow, `unreachable!`) in `src/lexer.rs`, `src/parser.rs`, `src/hir.rs` or `src/semantic_gate.rs` | **Fix in PR-24** if all of these hold: (a) the change stays inside the panicking function or its direct helper; (b) the input becomes an existing diagnostic, or an ICE through the existing `cli.internal_compiler_error` path; (c) no new diagnostic identity or catalog key; (d) the full suite stays green, so no previously accepted program changes outcome; (e) regression reproducer committed (D24-5.4) plus a root test that runs it through the binary. |
| **C2. Stack overflow from nesting** (F6) | **Pre-approved fix, D24-6.1 below.** |
| **C3. Timeout / OOM** (super-linear behaviour on ≤ 4 KB input) | Do not fix in PR-24. Stop and report with the reproducer and a profile. Owner decides in a short amendment. |
| **C4. Crash in codegen, layout, `lib/**` or anything outside C1 conditions** | Stop and report. Not reachable from these four targets in principle. If it happens, it is a finding about the target composition. |

- **D24-6.1. Parser nesting limit (C2).** Do this whether or not the fuzzer finds it in 20000 runs, because F6 is a known reachable crash.
  - **Probe first.** Run `logicodex check` (debug build, main thread) on three generated files:
    - 2000 nested parentheses `((((…1…))))`;
    - 2000 unary minus operators;
    - 2000 nested `IF` blocks in a function.
    Record the results.
  - **Fix.** If any probe crashes:
    - add `const MAX_NESTING_DEPTH: usize = 128;` to `src/parser.rs`;
    - use one depth counter. Increment it on entry to `expression()`, to `unary()` when it recurses, and to `block()`, and decrement it on every exit path (guard pattern);
    - exceeding the limit returns a `ParseError` with the new catalog key `parser.nesting_too_deep`:
      - en: `Nesting depth exceeds the limit of {limit}.`
      - ms: `Kedalaman bersarang melebihi had {limit}.`
    - In the same PR, update `dict/messages.json`, `dict/lang/ms.json`, `ms.review.json` (owner-reviewed by this amendment; record it in the PR-24 Malay review note), `nr2-message-classification.json` (class U) and the registry `catalog.keys`/`key_count`. Per the R2 §5.1 rule, this is a catalog key and does **not** add an entry to `identities[]`.
  - **Tests** go in a new root file `tests/parser_nesting_limit.rs` and run through the binary. Cargo test threads have only a 2 MB stack, so do not test this in-thread.
    - depth 128 is accepted by `check`;
    - depth 129 is rejected with the key;
    - each 2000-deep probe exits with a diagnostic and does not crash;
    - the English and Malay keyword spellings give the same result.
  - **Limit.** 128 is far above any real program (record the deepest nesting in `examples/` in the PR body). It leaves room for the HIR and gate recursion over the same tree in the 8 MB main-thread stack, including under debug builds.
- **D24-6.2.** Allowlist additions for the fixes above are pre-approved: `src/parser.rs`, `src/lexer.rs`, `src/hir.rs`, `src/semantic_gate.rs` (C1 only), the dict/registry/classification files listed in D24-6.1, and new root test files named after the finding.

## 7. Workspace and dependency boundary — all **confirmed**

- `fuzz/Cargo.toml` declares its own `[workspace]` (with `members = ["."]`) and `[package.metadata] cargo-fuzz = true`.
- Root `Cargo.toml` and root `Cargo.lock` are **unchanged**. Do not add `exclude`.
- `fuzz/Cargo.lock` is committed.
  - **Lock parity rule:** create it by copying root `Cargo.lock` and letting cargo add only the new packages (`libfuzzer-sys`, `arbitrary`, `cc`, …). Do not run `generate-lockfile` or `cargo update`.
  - Add `scripts/dev/verify_fuzz_lock_parity.py`. It checks that every package present in both lockfiles has the same version and checksum, and has a `--self-test`. The fuzz job runs it, and so does `verify_architecture_change_control.sh` or the quick-integrity runner, whichever already hosts script self-tests.
- `fuzz` depends on `logicodex = { path = ".." }` only. There are no feature changes to `logicodex`. The compiler never depends on `fuzz`. Apply the master-plan stop condition: if the compiler crate would need any new dependency or feature, stop.
- In CI, before building, run `cargo +"$NIGHTLY" metadata --locked --manifest-path fuzz/Cargo.toml --format-version 1 > /dev/null`. It fails if the lockfile is stale.

## 8. CI policy check (A17-1 §6.2) — defects confirmed; fix in PR-24

- **D24-8.1. Evidence.** The deterministic fixture is the authoritative evidence. Live history of PR #165 may be cited as background if accessible, but it is not required.
  - **Live proof** on PR-24 itself: PR-24 changes `gatekeeper.yml`, and `pull_request` runs use the head's workflow. If PR-24 counts > 500 lines, record this sequence with run URLs:
    1. a run without `size-exception` fails;
    2. after the label is added, the run passes;
    3. **"Re-run all jobs" on the earlier failed run now passes.** This proves F8 is fixed.
  - If PR-24 counts ≤ 500 lines, the fixture alone is sufficient; say so in the PR body.
- **D24-8.2. Scope.** In scope: **all four classes**:
  - stale event payload (F8);
  - label race;
  - shell quoting (F9);
  - policy-summary mapping (F10: verify only; no change expected);
  - plus the **dead exclusion filter** (F7).
- **D24-8.3. Fix design.**
  1. **Live labels everywhere.** Each of the four gate jobs gets labels with:
     ```bash
     gh api "repos/$REPO/issues/$PR/labels" --jq '.[].name'
     ```
     `GH_TOKEN: ${{ github.token }}`, `REPO`, and `PR: ${{ github.event.pull_request.number || inputs.pr_number }}` all come from `env:`. Write the result to a file or a newline-separated env value. Never interpolate `${{ … }}` label data into a `run:` script body. Phase Compliance keeps its github-script fetch but passes the result through `env:`.
  2. **Size decision extracted.** Create `scripts/dev/evaluate_size_gate.py`.
     - **Inputs:** base ref, `git diff --numstat -z` output (path-exact, NUL-separated, handles renames), the label list, and the limit.
     - **Exclusions are matched on the path column only:**
       - whole-name: `Cargo.lock`, any file named `*.lock`;
       - suffix: `.snap .bin .wasm .so .dylib .dll`;
       - prefix: `target/`, `vendor/`, `.git/`, `.github/workflows/`.
     - **Output:** `PASS` / `LARGE_WITH_EXCEPTION` / `FAIL` / `SKIP`, plus the counted total, written to `$GITHUB_OUTPUT`.
     - **`--self-test` fixtures:**
       - workflow-only diff counts 0;
       - lockfile-only diff counts 0;
       - `src/x.so_helper.rs` and `docs/a.lock.md` **are counted**;
       - `> 500` without the label → FAIL;
       - `> 500` with `size-exception` → pass;
       - a label whose description contains `'`, `$(…)` and a newline does not break anything;
       - a non-main base → SKIP;
       - a rename;
       - a binary file (`-\t-`).
     - The Size Check job calls this script. Posting the comment on failure stays.
  3. **Race.** Add to `gatekeeper.yml`:
     ```yaml
     concurrency:
       group: gatekeeper-${{ github.event.pull_request.number || inputs.pr_number || github.run_id }}
       cancel-in-progress: true
     ```
     With live labels, a superseded run cannot report stale labels. The newest run's checks are the ones that count.
  4. **Exclusion policy is unchanged in intent.** Lockfiles and `.github/workflows/` stay excluded, as the workflow already documents. PR-24 only makes the stated intent actually work. This changes no governance policy.
- **D24-8.4. Files.** PR-24 may edit `.github/workflows/gatekeeper.yml` and `scripts/dev/evaluate_policy_summary.py` (tests only, unless a defect is found). No separate PR.
  - Update `verify_architecture_change_control.sh` so its static contract checks match the new workflow. It must also:
    - assert that no `toJson(github.event.pull_request.labels)` and no `${{ steps.*.outputs.* }}` label data appear inside any `run:` body;
    - assert that Size Check calls `evaluate_size_gate.py`;
    - run `evaluate_size_gate.py --self-test`.
  - Keep every existing assertion that is still true. If an existing assertion encodes the old pattern, change it in place and list it in the PR body.
- **D24-8.5. Blocking locally and in CI.**
  - **Locally:** `make quick` and `make integrity` run both self-tests (through `verify_architecture_change_control.sh`).
  - **CI:** add a step `Verify policy evaluators` to the `ci.yml` `check` job. It runs `evaluate_policy_summary.py --self-test`, `evaluate_size_gate.py --self-test` and `verify_fuzz_lock_parity.py --self-test`. Add the matching `grep -Fq` contract lines.
- **D24-8.6. Interim waiver rule ends.** Once PR-24 merges, the A17-1 §6.2 "Check waivers" line is needed only for a genuinely red check. **PR-24 itself must merge with Size Check and Policy Summary green, without a waiver.**

## 9. Scope, split and documentation

- **D24-9.1.** One PR-24, with no split. The blanket Stage B `size-exception` covers it. The PR body records the counted total under the **fixed** counter, the split rationale ("one card; fuzz + policy fix share the CI change"), and validation evidence. If the counted diff exceeds 1,000 lines, the two-review rule applies.
- **D24-9.2. Documentation.**
  - `docs/architecture/stage-b-fuzzing.md`, new and **required** (F11). It covers: purpose and D18 boundary; toolchain and cargo-fuzz pins; how to run locally (one command per target, plus ASan variant); CI bounds; seed policy; crash triage classes and the reproducer workflow; D24-5.3 divergences as MOD-BC input; and the policy-gate fix summary.
  - `CHANGELOG.md`: one SR-4 entry.
  - No `CONTRIBUTING.md` change; the doc is linked from the CHANGELOG entry.
- **D24-9.3.** `CODEOWNERS` is out of scope; the global `*` rule covers `fuzz/`.
- **D24-9.4. Governance exceptions (owner).**
  - Live-history evidence is optional (fixture is authoritative).
  - Adding `Fuzz smoke (V1)` to branch protection is an owner action after merge, not a PR deliverable.
  - The Malay review for `parser.nesting_too_deep` is approved here, so no separate review round is needed if the text is used unchanged.

## 10. Final allowlist

**Create**
- `fuzz/Cargo.toml`, `fuzz/Cargo.lock`, `fuzz/rust-toolchain.toml`, `fuzz/.gitignore` (`target/ corpus/ artifacts/ coverage/`)
- `fuzz/src/lib.rs`, `fuzz/src/pipeline.rs`
- `fuzz/fuzz_targets/{lexer,parser,hir_lowering,semantic_gate}.rs`
- `fuzz/seed-corpus.sh`
- `fuzz/regressions/<target>/*.ldx` (only if findings)
- `tests/fuzz_pipeline_parity.rs`
- `tests/parser_nesting_limit.rs` (if D24-6.1 applies)
- `scripts/dev/evaluate_size_gate.py`, `scripts/dev/verify_fuzz_lock_parity.py`
- `docs/architecture/stage-b-fuzzing.md`

**Edit**
- `.github/workflows/ci.yml`: `fuzz-smoke` job; policy self-test step plus grep contracts
- `.github/workflows/gatekeeper.yml`: D24-8.3
- `scripts/dev/verify_architecture_change_control.sh`: D24-8.4
- `scripts/dev/evaluate_policy_summary.py`: test cases only, unless a defect is found
- `CHANGELOG.md`
- **Conditional (§6):** `src/parser.rs`, `src/lexer.rs`, `src/hir.rs`, `src/semantic_gate.rs` (C1/C2 only); `dict/messages.json`, `dict/lang/ms.json`, `dict/lang/ms.review.json`, `docs/governance/nr2-message-classification.json`, `docs/governance/stage-b-diagnostic-identities.json` (catalog section only)

**Protected**
- `src/codegen.rs`, `src/layout.rs`, `lib/**`, root `Cargo.toml`/`Cargo.lock`, `rust-toolchain.toml`
- `current-authority.md`, master roadmap/plan, R2, MOD-BC/LMAMS files
- the registry's `identities[]`

## 11. Acceptance (PR body checklist)

1. Entry gate line: `PR-22 merged (#172): MET`.
2. Four targets build with the pinned nightly; each runs 20000 units under §4 bounds with no finding. The final-stats lines are pasted.
3. A second run at the same head gives identical executed-unit counts (D24-4.2).
4. `tests/fuzz_pipeline_parity.rs` is green; the root suite, `make quick` and `make integrity` are green on stable `1.100.0`.
5. `git diff 0cc01c5 -- Cargo.toml Cargo.lock rust-toolchain.toml` is empty. Lock parity is green.
6. Size gate self-test is green. The counted total is reported under the fixed counter. Size Check and Policy Summary are green **without a waiver**. If the PR is large, the live re-run proof (D24-8.1) is attached.
7. The nesting probes and their result are recorded. If the fix was applied, its tests are listed.
8. Every `F-FUZZ-NNN` is listed with its class and outcome; or the line `F-FUZZ: none`.
9. The CHANGELOG entry and `stage-b-fuzzing.md` are present.

---

## 12. Remaining Stage B plan after PR-23 (R2 order kept; status update only)

| Wave | PR | Status / entry gate | Note |
|---|---|---|---|
| 1 | PR-22 | MERGED #172 | — |
| 2 | PR-23 | MERGED #173 | TF-1 done, including the review fix (non-zero exit → FAIL, suite continues) |
| 2 | **PR-24** | **Ready now** (PR-22 MET) | This amendment |
| 2 | **PR-26a** | Ready now (PR-22 MET) | Runs in parallel with PR-24 |
| 3 | PR-26b-1 | PR-26a + PR-23 merged | D14, `LiteralOutOfRange`/`InvalidCast`, F-DIAG-001 residual |
| 4 | PR-26b-2 | PR-26b-1 merged | LG-001..007, by-value arrays, verifier, boundary matrix, P0 pack |
| 5 | PR-25 | PR-24 + PR-26b-2 merged | Memory/text targets reuse `fuzz/src/pipeline.rs` and the PR-24 bounds; B-Q1 gates |
| 6 | PR-27 ∥ PR-28 | PR-26b-2 merged | Evidence / exit proof + integration |
| 7 | PR-29 → PR-30 | as R2 | Closure |
| after | MOD-BC (MOD-00..13) | Stage B closed | Receives D24-5.3 (duplicate pipeline composition) as input |

**Overlap rule for wave 2.** PR-24 and PR-26a share files only in the conditional case (D24-6.1/C1 touching `semantic_gate.rs` or `dict/*`). The PR that merges second rebases. The catalog files are append-only key additions, so expect a mechanical conflict only.

---

## 13. Erratum A24-1-E1 (merged into rev 2)

**Date:** 2026-12-04
**Answers:** `pr24-clarification-request-v2-20261204.md`
**Corrects:** `docs/governance/stage-b-pr24-amendment-a24-1.md`, as committed in `8f87c6e`
**Decision:** a variant of **Option B**: the owner authorizes an **in-place correction of one line**. Options A and C are rejected.

### 13.1 Cause

The scanner (`scripts/dev/version_reference_hygiene_runtime.py`, the `rust(?:c|up)?` pattern) rejects any Rust `1.x` version in toolchain context other than the approved `1.100`. Line 30 of A24-1 (F12) recorded the nightly's internal compiler version (`rustc` followed by its `1.x`-nightly number).

I ran the real scanner patterns against every line of A24-1. **Line 30 is the only failing line.** The pins themselves pass:
- `channel = "nightly-2026-12-01"`;
- `cargo-fuzz 0.13.2`;
- `libfuzzer-sys =0.4.13`.

The amendment was wrong to record that number. The pin is the **dated channel**; the nightly's internal version is noise and plays no part in any decision.

### 13.2 Why not A or C

- **Option A** (exception for this line) would permanently record a non-approved Rust version as an allowed exception. Exceptions are for pre-existing historical lines (`TOOLCHAIN_HISTORICAL_EXCEPTIONS`), not for new text we control.
- **Option C** (marker) changes a governance scanner contract to work around one line we can simply fix.
- **Plain Option B** (a separate erratum file only) does not work: the committed A24-1 would still contain the failing line, so `make quick` would still fail.

### 13.3 Authorized change (exact)

The F12 row (§0, line 30 in rev 1) now reads exactly:

```
| F12 | Dated nightly channel `nightly-2026-12-01` exists (manifest published 2026-11-30). `cargo-fuzz` latest is `0.13.2`. `libfuzzer-sys` latest is `0.4.13`. The approved stable Rust `1.100.0` dates from 2026-11-12. The nightly's own compiler version number is deliberately not recorded; the dated channel is the pin (A24-1-E1). | static.rust-lang.org, crates.io index |
```

I verified this line, and every line of this rev 2 file, against `_is_unapproved()`: all pass. No decision changes. §0 of this file already contains the corrected row.

- **Apply it by replacing the whole committed file `docs/governance/stage-b-pr24-amendment-a24-1.md` with this rev 2 file.** Use one commit with the message `docs: A24-1 rev 2 with owner erratum E1 (F12 wording)`. Do not add a separate erratum file. Afterwards, `git diff 8f87c6e -- docs/governance/stage-b-pr24-amendment-a24-1.md` must show only the header lines, the F12 row and this §13.
- The original line stays in git history at `8f87c6e`. That commit is the provenance; nothing is lost.
- `version_reference_hygiene` and its scanner, patterns and exceptions stay **unchanged**.

### 13.4 Standing rule for the rest of PR-24 (prevents a repeat)

These rules cover `docs/architecture/stage-b-fuzzing.md`, the PR body, comments, `fuzz/**` and the CI job:

1. Name the nightly **only** by its dated channel (`nightly-YYYY-MM-DD`). Never write the nightly's `1.x` compiler version next to `rust`, `rustc`, `rustup`, `toolchain`, `channel =` or `+`.
2. Do not set `rust-version` in `fuzz/Cargo.toml`. The scanner reads `rust-version = "1.x"` in toolchain context, and the dated channel already pins the compiler.
3. Do not paste `rustc -V` or `cargo +nightly -V` output into committed files. If you need it as evidence, put it in the PR body as `nightly-2026-12-01 (rustc -V output in CI log, run <url>)`.
4. If the D24-1.3 fallback picks another date, record only the new dated channel.

### 13.5 Gate

- After this fix, `make quick` must pass **unchanged**. Report its full output in the PR body.
- If any other hygiene failure appears, stop and report it; do not work around it.
- PR-24 then continues under A24-1 as written. The entry gate is unchanged.
