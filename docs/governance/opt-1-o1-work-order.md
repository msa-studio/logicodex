# Work order: OPT-1, card O1

**Date:** 2027-01-01
**For:** the implementation agent (Awang)
**Authority:** `OD-COMPILER-INTERFACE-01` section 3, `OD-POST-LEX-PLAN-01` workstream B, `OD-DGO-BC-CLOSE-01` section 4
**Commit as:** `docs/governance/opt-1-o1-work-order.md`, in the O1 PR

## 1. Goal

LLVM believes everything that code generation tells it. Without passes, a wrong promise is often harmless. With `default<O2>` it can give a wrong result. O1 finds each promise, and proves it or removes it, **before** O2 switches the passes on.

O1 does not switch on any pass, adds no option, and does not change the language.

## 2. Result

1. `docs/architecture/llvm-promises.md`: the table.
2. `tests/opt_o1_llvm_promises.rs`: at least one test for each class, and a guard for new promises.
3. Repairs, only where a promise has no reason.

## 3. The table

One row for each place, or for one helper that all callers use: file and function, class, the promise, why it is true, the check that makes it true, the test, and the result: **KEEP**, **REPAIR** or **REMOVE**. Use function names, not line numbers.

"It has always worked" and "the tests pass" are not reasons. A good reason names the check before the operation, or the rule of the gate that refuses the other case.

### Promises that are written in the code

| Class | Ask |
|---|---|
| `inbounds` address | Is the index checked first, in every path? Zero length, one past the end, a part `[x..y]`, an index wider than 32 bits |
| `unreachable` | Which call before it never returns, on every target? |
| Function attributes `nounwind`, `noreturn`, `nobuiltin`, `cold` | True for each function that has it, `extern` functions included? Is `nobuiltin` on every own function that needs it, also on functions that the compiler generates? |
| Constant globals | Can any path write to one? Does the program depend on its address? |
| Volatile access | Each device access has it, and only the count and order that the source says |
| Inline assembly | Inputs, outputs, clobbers, flags, memory and stack alignment; can a side effect be removed? |
| `nsw`, `nuw`, `exact`, parameter attributes, `align` on a load or store | State that there are none, or list them |

### Promises that nobody wrote

These are not in section 3 of `OD-COMPILER-INTERFACE-01`. They are as important, because LLVM assumes them in silence.

| Class | LLVM assumes |
|---|---|
| Division and remainder | The divisor is not zero, and not `MIN / -1` |
| Shifts | The amount is smaller than the width |
| Float to integer | The value fits the integer type |
| Memory copy | The two areas do not overlap. Look at struct assignment to itself, `INOUT`, and the copy function for large structs |
| Load | The memory was written before. Look at `Option` and enum payloads, padding, partly filled arrays and text buffers |
| Bool and enum tags | The stored value is a valid one, also when it comes from `extern`, a file or a device address |
| Alignment | An access without `align` has the natural alignment of its type. Look at addresses made from integers, device memory, and the argument words of an actor |
| Integer to pointer and back | The address still belongs to the same object. Look at `[]T` and `STR[]` views |
| Calls | The declared signature equals the real one, for the C library, the runtime in assembly and `runtime_actor.c` |
| Threads | No data race. Look at the running counter of an actor, channels, and globals |
| Stack memory | No address is used after its function returns |
| Endless loops | No `mustprogress` is given, so an endless loop stays |

If a search finds another class, add it.

## 4. Tests

- Each class has a test that would fail if the promise were false. Prefer a program at the limit: the last index, the largest shift, `MIN / -1`, a copy onto itself.
- Run each of them twice: as built today, and with the emitted IR sent through `opt -passes='default<O2>'` and `llc` of the pinned LLVM. Output and exit code must be equal. This use of `opt` is for tests only and is not part of the compiler. If the tools are missing, the test says so and fails; it does not pass in silence.
- Run the pinned `opt -passes='verify,lint'` over the IR of the examples and the corpus. Explain each finding in the table.
- Where AddressSanitizer or UndefinedBehaviorSanitizer can instrument the emitted IR or the C runtime, use it. State what was not possible.
- **Guard:** one test counts each written promise by class and file in the emitted IR or in `src/codegen`, and fails when a new one appears without a row in the table. Show red and green.

## 5. Repairs

- **A wrong result or a memory error in today's build:** stop. Report it with a small program. It gets a PR of its own before O1 continues.
- **Wrong only under O2, or without a reason:** repair it in this PR, one commit for each class, with the red and green test.
- A repair may change lane `ir`. Then use `scripts/dev/mod_bc_successor.py write OPT-O1 ...` in a separate commit. Only the lanes `ir` and `help` may change; a changed `run` or `check` record: stop.
- Freestanding and WebAssembly objects stay byte-identical, unless a repair needs the change. Then report it in the PR and run `make boot-evidence` and `make boot-e2e`.
- Do not remove a check to gain speed. O1 makes nothing faster.

## 6. Not in this card

Passes in the compiler, `--no-optimize`, a change of the order of `--emit-ir` (O2); measurements (O3); stack probes and F-09; a new attribute added as a hint to the optimizer.

## 7. Gates

Format, clippy, `make integrity`, `make integrity-release`, `boot-evidence`, `boot-e2e`, MOD-01 `verify`. One changelog line. The status rule: this PR removes `O1` from the sequence and marks `O2` `ACTIVE`, with `O3` in its own `NEXT` line. Label `size-exception` above 500 lines. Ask for a review before the merge.

There is no size limit that may force a weak table. If the repairs grow beyond about 300 source lines, stop and report, so that they can be divided.

## 8. Stop and report if

- today's build gives a wrong result;
- a promise cannot be proven and its removal changes the language or the public behavior;
- a `run` or `check` record changes;
- a class needs a decision of the Owner.

---

*End of work order.*
