# Work order: OPT-1, card O3

**Date:** 2027-01-02
**For:** the implementation agent (Awang)
**Authority:** `OD-COMPILER-INTERFACE-01` section 3, `OD-POST-LEX-PLAN-01` workstream B
**Commit as:** `docs/governance/opt-1-o3-work-order.md`, in the O3 PR

## 1. Goal

O2 is merged: native builds run `default<O2>`. O3 shows with numbers what that gives and what it costs, and closes OPT-1. It changes no compiler source. If a number shows a problem, report it; do not repair it here.

## 2. Result

1. `scripts/dev/opt_measure.py`: Python standard library only. It builds, runs, compares and writes the tables. Somebody else must be able to run it with one command.
2. `docs/governance/reviews/opt-1-report.md`: the report, at most about 150 lines.
3. Changelog and sequence.

## 3. What to measure

Use a **release** build of the compiler, and for each program a build with and one without `--no-optimize`.

| Group | Programs |
|---|---|
| Tools | `sort`, `count`, `tolerance`, `bytes` from `tools/ldx/`. Large input: 100,000 lines with 1,000 different lines for `count`, about 4 MB for `bytes`, the largest input that is allowed for `sort` and `tolerance` |
| Workloads | the five of `tests/lex_bc_workloads/en/`, with the input that their tests use |
| Examples | all native programs of `examples/`. Most end at once: report compile time and size only |
| Small loops | at most five own programs under `benches/o3/`: array loop, recursion, text building, struct copies, `match` in a loop |

For each: run time, compile time, and size of the executable.

Rules for the numbers:

- One warm-up run, then at least 15 runs of each build, in turns (A, B, A, B), on a machine that does nothing else. Report the median, and the smallest and largest value.
- A difference that is smaller than the spread of the two builds is "no difference". Do not write a factor for it.
- Each program checks its own result or prints it, so that LLVM cannot remove the work. Output, error text and exit code must be equal in both builds; the script stops if they are not.
- State the processor, the number of cores, the system, and the commit.
- Programs that became slower or larger go into the report like all others.

## 4. Limits

| Point | Limit |
|---|---|
| Compile time | at most 100 ms more per program, median, release compiler |
| Result of a program | equal |

The reviewer measured ten programs on a machine with two cores: 1 ms more for small examples, 24 to 68 ms more for tools and workloads, and every executable was a little smaller. Your machine may give other numbers. If a program is above 100 ms, finish the measurement, put it in the report and ask the Owner; do not choose other programs.

## 5. Deep recursion

`OD-COMPILER-INTERFACE-01` asks for a statement about deep recursion. Measure the largest depth that works, with and without the passes, for two functions: one that uses its stack frame after the call, and one that can become a loop. State the stack size of the test. Give the facts only: the repair is card F-09.

## 6. The report

1. The result in at most five sentences, also what did not improve.
2. Machine and method, and the one command that repeats it.
3. The tables of section 3.
4. Deep recursion.
5. Each fixed point and each proof of `OD-COMPILER-INTERFACE-01` section 3, one line each: the test that shows it, or "open".
6. Open points and residuals. An accepted residual needs a test or a measurement of its reason.

No sentence may promise more than the tables show. "Faster" needs a program and a number.

## 7. Out of scope

Any change in `src`, other LLVM levels or options, freestanding and wasm (O4), stack probes and F-09, comparisons with other languages, a limit in CI that depends on time.

## 8. Before the review

`cargo fmt`, `make integrity`, `make integrity-release`, MOD-01 `verify` on a clean tree (no record may change). One changelog line. This PR removes `O3` from the sequence and marks `F-09` `ACTIVE`. Draft PR from `main`. The reviewer repeats part of the measurement and runs the random-program comparison before the merge.

## 9. Stop and report

A different result of a program, a crash, or a build that fails only with the passes. Name the smallest program that shows it.
