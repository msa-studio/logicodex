# Owner decision: work after card 7 — optimization and compiler interface

**Decision ID:** `OD-COMPILER-INTERFACE-01`
**Date:** 2026-12-29
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `2c6a5d8` (PR #286, card 7a), Linux x86_64, LLVM 23.1.7
**Amends:** `docs/architecture/master-roadmap.md`, as Addendum 05
**Builds on:** `OD-TOOL-QUERY-01`
**Commit this file verbatim as:** `docs/governance/compiler-interface-owner-decision-20261229.md`, in the LEX-HF-9 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Direction | The Owner asked on 2026-12-29 at 23:30 MYT (UTC+08:00) for instructions to carry out the compiler interface proposal at a suitable place after card 7 |
| Order, cards and limits in sections 1 to 8 | Prepared by the drafting assistant at that request. In force when the Owner gives this file to the agent |
| P0-5, NCL-BC, Stage C, release | **NOT AUTHORIZED** here |
| Owner | Mohamad Supardi Abdul, GitHub account `msa-studio` |

---

## 1. Order

| Step | Work | Starts when | State |
|---|---|---|---|
| 0 | **LEX-HF-9**: functions named like C library functions | Now, as its own PR beside card 7b | Authorized |
| 1 | Cards 7b and 7c, then STOP | As already decided | Unchanged |
| 2 | Owner decides P0-5; LEX-BC closes | After 7c | Owner |
| 3 | DGO-BC, under its own work order | After LEX-BC closes | Owner opens it |
| 4 | **OPT-1**: optimization for native builds | LEX-BC is closed, and DGO-BC is closed or the Owner moves OPT-1 ahead of it | Authorized |
| 5 | **OPT-2**: freestanding and WebAssembly | OPT-1 merged | Review only |
| 6 | **Q1**: diagnostics as JSON | OPT-1 merged | Authorized |
| 7 | **Q3-A**: compiler facts | Q1 merged | Authorized |
| 8 | **EXPLAIN-1**: first explanations | Q1 merged | Authorized; the Owner approves the texts |
| 9 | **ARG-1**: program arguments | OPT-1 merged | RFC only |
| — | Build manifest (CLI-05) | Stage C, with `ldx-pkg` | Deferred |
| — | HIR output (CLI-04) | After the public HIR specification | Deferred |

"Authorized" means: start when the condition in the third column is met, without a new request. Open each card as a **draft** PR and wait for the reviewer. Work on one step at a time; step 0 is the only one that runs beside card 7.

Steps 4 to 9 are not part of LEX-BC. They add no condition to its closure and are not entry conditions for NCL-BC. For Q1 and Q3-A this file is the slice approval that `OD-TOOL-QUERY-01` requires, and it stands in place of the separate review.

---

## 2. LEX-HF-9 — a confirmed defect on `main`

LLVM recognizes C library functions by name. A program that defines its own `sqrt` therefore gets the machine square root:

```text
function sqrt(x: F64) -> F64 begin return x + 1.0; end
```

`sqrt(4.0)` gives `2.0`. The correct result is `5.0`. There is no error message. With optimization passes, `abs`, `labs`, `llabs`, `floor`, `pow` and `fmax` also become wrong, so this repair must come before OPT-1.

**Repair:** every function that Logicodex defines gets the LLVM attribute `nobuiltin` in `declare_hir_function`. Checked: all ten names in the reviewer's test are correct with and without passes, and the speed of `count` after O2 does not change.

**Patch:** `lex-hf9-library-names.patch` (one source change, one test file, one changelog line). Full test set: 2,284 passed, 0 failed.

**Baseline:** 34 of 659 MOD-01 records change, all in lane `ir` and only in `stdout`: 30 native, 3 freestanding, 1 WebAssembly. Make a successor baseline in `research/mod_bc/baseline-history/LEX-HF-9/` under `OD-MOD-BC-LEX-ALIGN-01` section B3. Stop if any other lane changes, or if an `ir` record differs in more than this attribute and the attribute-group numbers that follow from it.

**Still to run:** boot evidence and `make boot-e2e`. The reviewer did not run them for this patch.

If card 7b merges first, build the successor on its baseline. If LEX-HF-9 merges first, card 7b does the same.

---

## 3. OPT-1 — optimization for native builds

**Why:** the compiler runs no LLVM passes today. The reviewer measured the emitted IR with and without `default<O2>`:

| Program | Today | O2 |
|---|---|---|
| `count`, 100,000 lines, 1,000 keys | 4.91 s | 0.63 s |
| `bytes`, 4.4 MB | 0.058 s | 0.029 s |
| Loop and recursion | 0.201 s | 0.106 s |

The passes themselves took about 10 to 60 ms per program.

**Result:** `compile` for the native target runs one fixed LLVM pipeline, `default<O2>`, by default.

**Fixed points**

1. One switch, `--no-optimize`, gives the build of today. No `-O` levels, no settings in `logicodex.toml`, no fast-math flags and no link-time optimization.
2. The passes run in process, after `module.verify()` and before the object is written. Verify the module again after the passes. A failure is a compiler defect and uses the existing ICE path.
3. `--emit-ir` shows the IR **before** the passes. Today it is printed after the object is written, so the order must change. Lane `ir` must stay byte-identical.
4. Freestanding and WebAssembly keep their present path. Their objects stay byte-identical.
5. The meaning of a program does not depend on the switch.
6. No new crate and no external `opt` or `llc`.

**First commit: a table of every promise that code generation gives to LLVM.** Passes use each promise, and a wrong one that is harmless today can give a wrong result. For every use of `inbounds`, `nsw`, `nuw`, `exact`, `unreachable`, alignment, volatile access, inline assembly, function attributes and parameter attributes, state the place, why it is true, and the test that would find it false. Remove a promise that cannot be justified. If this shows wrong results in today's build, stop and report it as a separate defect.

**Proof**

- The full test set and every `run` record pass with and without `--no-optimize`, with the same output and exit code.
- Every run-time stop is tested both ways: index, division by zero, integer overflow rules, shifts, conversions, text range and capacity. A stop is not removed, and output written before it is still visible.
- Volatile memory access and inline assembly stay in number and order.
- Actors, channels, `spawn`, `sleep`, and file and terminal I/O give the same results both ways.
- Own functions named like C library functions run as written, including `memcpy`, `memset` and `strlen`.
- Endless loops and deep recursion: state what happens both ways. A different depth limit is allowed and must be written down.
- Two builds in different folders are byte-identical.
- The reviewer runs the random-program comparison on both builds.
- Report run time, compile time and binary size for `sort`, `count`, `tolerance`, `bytes` and the examples. Compile time may grow by at most 100 ms per program of this size, in a release build of the compiler. If it grows more, stop and report.

**Baseline:** none expected, except help records for the new switch.

**Size:** about 60 to 150 source lines and 200 to 300 test lines. This is an estimate, not a limit.

---

## 4. OPT-2 — freestanding and WebAssembly: review only

Report, without a source change: what could go wrong for boot code, interrupts, port access and memory without a C library; which calls to `memcpy` or `memset` the passes may add and who provides them; results of `make boot-e2e` in a local trial; the gain in size and speed. Give one recommendation for each target. The Owner decides afterwards.

---

## 5. Q1 — diagnostics as JSON

Use card Q1 of `OD-TOOL-QUERY-01`, its examples and its rules, with these points settled:

- Command: `logicodex check FILE --diagnostic-format json`. The default stays `text`, byte-identical to today.
- JSON goes to stdout as one document. The exit code is the same as for text.
- Header: format version `1`, compiler version, LLVM version, target and profile.
- Each diagnostic: code, catalogue key, severity, file, start and end position, named fields, notes, and both texts. Use `null` for a position that is unknown.
- The compiler stops after the first phase that fails. The document says which phase stopped and that later phases did not run. A tool must not read a short list as complete.
- Parser errors have a code too. If one has none, list it; do not invent one in the JSON layer.
- Text from source files is escaped correctly, including quotes, control characters and Malay letters. A parser in the test reads every document.

Then do card Q4 with this output. **If it shows no useful gain, stop; do not start further query cards.** Q3-A and EXPLAIN-1 may already be merged by then.

---

## 6. Q3-A — compiler facts

**Result:** `logicodex capabilities`, as text, and `--format json`.

**Contents, and nothing else:** compiler and LLVM version, commands and options, targets, profiles, I/O grants, dictionary words in both languages, and diagnostic codes.

Each value comes from the structure that compilation itself uses, and a test fails when they differ. **Do not add** a list of language features with "partial" or "experimental": no structure in the compiler owns that answer. If a value needs a second hand-written list, leave it out and report it.

---

## 7. EXPLAIN-1 and ARG-1

**EXPLAIN-1:** `logicodex explain LDX-0079`. Start with 15 to 20 codes, chosen from the errors met most in cards 1 to 7 and in Q4. Each has a cause, one wrong program and one corrected program, in English and Malay. A test compiles each corrected program and checks that each wrong one gives that code. For another existing code, say that no explanation exists yet. For a code that does not exist, give an error. Send all texts in one file for the Owner's approval before the final commit.

**ARG-1, RFC only, at most three pages:** two built-in functions, one for the number of arguments and one that copies argument *i* into a caller's `STR[N]` with a `Result` (missing, too long, not UTF-8). No pointer, no heap and no new type. It must answer: how both forms of `main` receive arguments without a change to the user's function; what a freestanding program gets; the names in both languages; and how `logicodex tool` changes from standard input to real arguments. No source change before the Owner approves the RFC.

---

## 8. Roadmap text

Apply this in one documents-only PR **after card 7c is merged**. It does not start any step.

**8.1** Header, after the line for Addendum 04:

> Amended: 2026-12-29 (Addendum 05, optimization and compiler interface placement, [`master-roadmap-addendum-05.md`](master-roadmap-addendum-05.md))

**8.2** Section 6.1, "Compiler queries", replace the sentence "Each slice needs its own owner approval." with:

> Slices Q1 and Q3-A are approved in `OD-COMPILER-INTERFACE-01`; every other slice needs its own owner approval.

**8.3** Section 6.1, after "Compiler queries":

> **Optimization and compiler interface (bounded cards, not a milestone)**
>
> - **Goal:** native programs use the LLVM optimizer without a change of meaning, and tools can read compiler results as data.
> - **Placement:** after LEX-BC closes, in the order of `OD-COMPILER-INTERFACE-01`. These cards are not an entry condition for NCL-BC or Stage C.
> - **Deferred:** the build manifest goes to Stage C with `ldx-pkg`; HIR output waits for the public HIR specification.

**8.4** Section 10, new decision 24:

> 24. Optimization for native builds, JSON diagnostics, compiler facts and first explanations are placed after LEX-BC (`OD-COMPILER-INTERFACE-01`, 2026-12-29). Program arguments need an approved RFC. No stage or gate is added.

`docs/architecture/master-roadmap-addendum-05.md` is a short provenance record in the form of Addendum 04. `current-authority.md` changes only when a step starts. `CHANGELOG.md` gets one line.

---

*End of decision.*
