# Work order: OPT-1, card O2

**Date:** 2027-01-02
**For:** the implementation agent (Awang)
**Authority:** `OD-COMPILER-INTERFACE-01` section 3, `OD-POST-LEX-PLAN-01` workstream B
**Commit as:** `docs/governance/opt-1-o2-work-order.md`, in the O2 PR

## 1. Result

1. A native build runs `default<O2>` of the pinned LLVM. It is the default for `compile`, with and without `--object-only`, and for `test` and `tool`.
2. `compile --no-optimize` gives the build of today.
3. `--emit-ir` writes the same bytes as before this card, with and without `--no-optimize`.
4. Freestanding and WebAssembly builds do not change. `--no-optimize` is accepted there and has no effect; the help says "native builds".
5. Language, messages, exit codes and output of a program do not change.

Measurements belong to O3. Make no claim about speed in this card.

## 2. What a trial of the reviewer showed

The reviewer built a trial on `main` of 2027-01-02. 63 programs of the repository and 960 generated programs gave the same output and exit code with and without the passes. Four traps were found; each one needs a test.

**T1. The module must know its target before the passes run.** Today the triple and the data layout are first set by `write_to_file`, which is too late: without them LLVM uses a default layout, in which an `i64` in a struct can have another offset than in `LayoutEngine`. Set both from the target machine, directly before the passes.

**T2. `--emit-ir` must print the module that had no passes.** The printed text of today is the module **after** the backend ran on it. A clone gets other value names (`%field_01` in the place of `%field_010`), so never print the clone:

- clone the module; run the passes on the **clone** and write the object from the clone;
- only for `--emit-ir`, run the backend on the original with `write_to_memory_buffer`, and print the original as today.

With this order all 63 programs gave identical `.ll` files.

**T3. LLVM adds calls of `memcpy`, `memmove` and `memset`, and finds them by name.** A program function with the name `memset` was called in the place of the C function, and the result was wrong. `nobuiltin` does not prevent this.

- Linked program (`linked: true`): in the clone, give every function with internal linkage another name, for example `<name>.ldx`. `main` keeps its name.
- `--object-only`: names are visible to others and stay. If the program has its own function with the name of a C function that LLVM can add by itself (at least `memcpy`, `memmove`, `memset`, `memcmp`, `bcmp`, `strlen`), do not run the passes for that object.

**T4. Endless recursion can become an endless loop.** `down(n) = down(n + 1) + 1` uses no stack after the passes, so it does not end with signal 11. This is allowed. The diagnostic for a full stack stays with card F-09.

## 3. Tests of today that must change, and how

| Test | Change |
|---|---|
| `llvm23_target_contract::target_contract_routes_layout_to_layout_engine` | Set the data layout in one function of `src/os/target.rs`, and allow `set_data_layout` in that file only. Every other query stays forbidden |
| `opt_o1_llvm_promises` guard | One new row in `llvm-promises.md` for the target facts given to the passes, and its manifest entry |
| `lg001_array_by_value::hosted_objects_gain_no_memory_helper_symbols` | The rule was "no such symbol"; for native builds test it with `--no-optimize`. Freestanding stays strict |
| `native_test_framework::signal_termination_…` | Use a recursion that needs its stack frame after the call, for example an array that is changed and read after it |

These four are all that failed in the trial. If another test fails, find the reason first; do not change its expectation without naming the reason in the PR.

## 4. New tests

`tests/opt_o2_native.rs`:

1. Each program of `examples/`, `tools/ldx/`, `tests/lex_bc_workloads/` and the fixtures that compiles and ends by itself: output, error text and exit code equal with and without `--no-optimize`.
2. The same programs: the `.ll` files of both builds are identical.
3. T1: structs of mixed widths in an `Option`, returned, copied and read. Assert also that the target facts are set before the passes.
4. T3: own functions named `memcpy`, `memmove` and `memset` that are not inlined (recursive), beside code that copies and clears large arrays. Linked and `--object-only`.
5. All runtime failures 1001 to 1008: same record and exit code 70.
6. An endless loop without a side effect still runs at the time limit (row B12).
7. Freestanding and wasm objects are byte-identical with and without `--no-optimize`.

The O1 tests stay: they now guard the default build. Where a test sends the `.ll` through `opt`, keep it.

## 5. Text for users

`--no-optimize` needs a help text, and a failure of the passes needs a catalog message (an internal error, as for LLVM verification). Use existing messages where they fit. A new Malay text goes to the Owner with its review record before the merge.

MOD-01: only the `help` lane may change (`sub:compile`), with a successor `OPT-O2-HELP`. If the lane `ir`, `nm` or `run` changes, stop and report it. The lane `nm` uses `--object-only`, so a new `memcpy` symbol there is possible: if it is the only change, list the records and ask.

## 6. Out of scope

Measurements and limits (O3), other levels or options, LTO, new attributes as hints, stack probes and F-09, freestanding and wasm passes.

## 7. Stop and report

A wrong result, a memory error, a program that compiles only with `--no-optimize`, or a change of a MOD-01 lane other than `help`. Name the smallest program that shows it. A hard test is no reason to stop: leave it out, say so in the PR, and go on.

## 8. Before the review

`cargo fmt`, `make integrity`, `make integrity-release`, `make boot-evidence`, `make boot-e2e`, MOD-01 `verify` on a clean tree. One changelog line. This PR removes `O2` from the sequence and marks `O3` `ACTIVE`. Draft PR from `main`, label `size-exception` above 500 lines. Ask for a review before the merge.
