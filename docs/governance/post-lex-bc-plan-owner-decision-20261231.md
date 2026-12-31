# Owner decision: work after LEX-BC and before Stage C

**Decision ID:** `OD-POST-LEX-PLAN-01`
**Date:** 2026-12-31
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Builds on:** `OD-COMPILER-INTERFACE-01`, `OD-TOOL-QUERY-01`, `OD-LEX-BC-01`
**Commit this file verbatim as:** `docs/governance/post-lex-bc-plan-owner-decision-20261231.md`, in the PR that closes LEX-BC (`OD-LEX-BC-CLOSE-01`)

## Owner approval

| Item | Owner entry |
|---|---|
| Plan "Logicodex: kerja selepas LEX-BC, sebelum Stage C", Rev. 1, with five corrections | **APPROVED**, 2026-12-31, 19:29 MYT (UTC+08:00) |
| Answers K1 to K6 (section 2) | **APPROVED**, at the same time |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written instruction |
| In force | When LEX-BC is closed by its own Owner decision. This file does not accept Stage 3 and does not close LEX-BC |

## 1. What this decision allows

| Work | State after LEX-BC closes |
|---|---|
| DGO-BC, card D1 | Waits for the Owner's words "start DGO-BC" |
| DGO-BC, cards D2 to D4 | Wait for the Owner's choice from the D1 report |
| OPT-1 (O1 to O3) | Authorized by `OD-COMPILER-INTERFACE-01`; order in K1 |
| OPT-2 (O4) | Review only |
| Q1, Q4, Q3-A, EXPLAIN-1 (C1 to C4) | Authorized by `OD-COMPILER-INTERFACE-01`; the Owner approves the EXPLAIN-1 texts |
| ARG-1 and IO-1 (C5) | RFC only |
| ARG-1 and IO-1 code (C6, C7) | **Not authorized.** Placed after the Owner approves the C5 RFC |
| NCL-BC inventory and RFC (N0, N1) | **Authorized by this decision.** Documents only; may run beside a code card |
| NCL-BC code (N2 to N11) | **Not authorized.** Waits for the Owner's approval of the N1 RFC |
| FFI RFC draft | May be prepared during N9 to N11. No FFI code |
| Stage C, a release | **Not authorized** |

One code card is active at a time. The 27 cards are a plan, not 27 required PRs. Workstreams A, B and C are not entry conditions for NCL-BC or Stage C.

A wrong result, an unsound optimization or a memory-safety defect does not wait for this order. Report it with a reproducer and repair it in a small PR with a regression test.

## 2. Answers K1 to K6

| ID | Decision |
|---|---|
| K1 | DGO-BC comes before OPT-1. If the D1 report shows that the selected work needs more than three PRs, OPT-1 goes first |
| K2 | C6 and C7 come before only those parts of N9 that need them. They are not hidden gates for the rest of NCL-BC |
| K3 | The native core has no heap. Collections have a fixed capacity. A heap needs an approved allocator policy |
| K4 | A module without a contract and without a user is archived, after N0 has checked its callers |
| K5 | Library function names are English. Keywords and messages stay bilingual |
| K6 | The N11 proof program is a calibration report on synthetic data: `F64`, mean, **sample** standard deviation (divide by n − 1), tolerance check, text input. A binary record is added only if C7 is ready |

## 3. Cards

### Workstream A: DGO-BC

Work order: `dgo-bc-work-order.md`, revision of 2026-12-31. D1 is one report PR. The limit of three PRs applies to D2 to D4. D1 measures time and tokens for one fixed orientation task, before and after. Historical records are not rewritten. A saving that is not material is not implemented.

### Workstream B: OPT-1 and OPT-2

`OD-COMPILER-INTERFACE-01` sections 3 and 4 stay in force without change.

| Card | Result |
|---|---|
| O1 | The table of every promise given to LLVM, with a test for each class. A promise without a reason is removed |
| O2 | `default<O2>` for native builds and `--no-optimize`. `--emit-ir` shows the IR before the passes and stays byte-identical. Freestanding and WebAssembly do not change |
| O3 | Comparison with and without O2: output, error and exit code equal; median, noise, run time, compile time and binary size. The limit stays at 100 ms more compile time per program |
| O4 | OPT-2 report. No source change |

### Workstream C: compiler interface

| Card | Result | Points added by this plan |
|---|---|---|
| C1 | Q1: diagnostics as JSON | The unit of each position is stated |
| C2 | Q4: 10 to 15 equal tasks, with and without JSON | If there is no useful gain, no further query card starts. Q1 stays |
| C3 | Q3-A: `logicodex capabilities` | Facts from the compiler only; no "partial" or "experimental" feature list |
| C4 | EXPLAIN-1: 15 to 20 codes, two languages | Existing codes only |
| C5 | RFC for ARG-1 and IO-1 | Contract, profiles, limits, failures and the real number of bytes moved |
| C6 | Program arguments | No argument, invalid UTF-8, capacity, error |
| C7 | Part of a file into `UBAH []U8`; write from `[]U8` | Empty, exact fit, too large, NUL, `0xFF`, end of file, short read and write, grants. No silent truncation |

### Workstream D: NCL-BC

| Card | Result | Depends on |
|---|---|---|
| N0 | Inventory of modules and tool modules: users, profile, contract, evidence; keep, change or archive | LEX-BC closed |
| N1 | RFC: needed API, profiles, stability policy, contracts, integer and float scope, selected `std`. **STOP for the Owner** | N0 |
| N2 | Only the compiler gaps that block the RFC, each with a reproducer. None: skip the card | N1; O3 advised |
| N3 | `core.math`, `core.bits`: needed integer widths, checked arithmetic, checked conversions, and **`F64` square root written in Logicodex** | N1, N2 |
| N4 | Generic `core.option`, `core.result`, `core.compare`, `core.range` | N1, N2 |
| N5 | `core.text`, `core.bytes`: find, split, trim, binary decode | N3, N4 |
| N6 | Numbers to text and text to numbers | N3, N5 |
| N7 | Generic `core.sort` and search. Stability only if promised | N4 |
| N8 | `core.vec` with fixed capacity and owned text; map and ring if a workload needs them | N4 |
| N9 | Selected `std.path`, `std.file`, `std.args` | N5; C6 for arguments, C7 for binary files |
| N10 | Default tools use the libraries; import and contract tests on every declared profile; controlled archiving | N3 to N9 |
| N11 | Proof program, handbook, frozen API, one evidence pack. **STOP for the Owner** | N10 |

**N2.** First candidate: a `UBAH STR[]` parameter cannot ask for its capacity. For an enum with text in `match`, and an owned record in `Option`, first design a safer API; do not weaken ownership. `text_eq` with a literal and an array literal outside `let` enter only if a workload needs them.

**N3, square root.** The library has none today. The result must be correctly rounded, or the RFC states the largest error and proves it. Test zero, `-0.0`, negative input, subnormal values, infinity, NaN and the largest value against an independent model. No C function stands in for it.

**N6.** Integers first: overflow, limits and invalid input. **Exact `F32` and `F64` printing is required**: the Owner placed it in NCL-BC on 2026-12-22, with the rules in section 9 of `lex-00-report-20261222.md` (shortest decimal that reads back to the same bits, fixed spelling of NaN, infinities and `-0.0`, no locale). N1 sets the scope for reading a decimal text into a float; the proof program needs at least readings in plain decimal form.

**Every stable API** has a contract, error and bounds cases, examples in English and Malay, tests through the normal import path on each declared profile, and a comparison with an independent model. No hidden allocation or copy. Tests run without the optimizer, and again with O2 when O2 is active. Only an API that a workload uses is frozen; others stay provisional.

**N11, proof program.** Test empty and damaged input, one reading (a sample standard deviation does not exist), values on the tolerance limit, extreme values, and results from an independent reference. Record binary size, time and memory. Make no claim about energy or certification.

After the N1 RFC is approved, the closing scope of NCL-BC changes only by an Owner decision.

## 4. Entry to Stage C

Unchanged from the master roadmap: Stage B, MOD-BC, LEX-BC and NCL-BC are closed, and the FFI RFC is approved.

## 5. Records

This decision does not edit the master roadmap. `current-authority.md` changes only when a card starts. `CHANGELOG.md` gets one line in the PR that commits this file. Commit `dgo-bc-work-order.md` with card D1, not before.

---

*End of decision.*
