# Owner decision — placement and planning cards for read-only compiler queries

**Decision ID:** `OD-TOOL-QUERY-01`
**Date drafted:** 2026-12-25
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `c42175f` (`main` after PR #252)
**Amends:** `docs/architecture/master-roadmap.md`, as Addendum 04
**Commit this file verbatim as:** `docs/governance/compiler-query-owner-decision-20261225.md`

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: placement; no new stage or gate | **ACCEPT** |
| Section 3: rules for every query | **ACCEPT** |
| Section 4: the order the review starts from | **ACCEPT** |
| Section 5: preparation notes in existing LEX-BC cards | **ACCEPT** |
| Section 6: exact roadmap text | **ACCEPT** |
| Section 8: planning cards Q0 to Q4 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-25, 16:10 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to combine the two drafts and approve |
| Scope of signature | Placement, roadmap text and planning cards only. It does not merge any PR or authorize a query slice, Stage 2, Stage 3, P0-5 or NCL-BC. |

---

## 1. Purpose

The compiler already knows which modules, functions, types and errors exist. A user or a tool must read source code or examples to find the same facts. A **compiler query** is a read-only command that gives these facts in a form that people and programs can both read.

This decision sets the place for that work and records its planning cards. It does not authorize a command, a format or a source change.

---

## 2. Placement

| Work | Place |
|---|---|
| Current LEX-BC work | Unchanged. No new capability, card or closing condition |
| Read-only review of compiler queries | After LEX-BC closes, while the NCL-BC RFC is prepared |
| First query slice | After the review, only with its own owner approval |
| Module and function inspection | With NCL-BC, so that qualified libraries can be discovered |
| Editor support (LSP foundation) | Stage C, on the same diagnostic and module facts |
| Change-impact analysis and suggested corrections | Considered in Stage D, only if the first queries prove useful |
| Source and build identity in query output | No place yet; reconsidered after cards Q1 to Q3 |

The review and its slices are not a stage or a milestone. They are not an entry condition for NCL-BC or Stage C and must not delay either.

---

## 3. Rules for every query

- It reads the structures that compilation itself uses. No second grammar, symbol table, hand-written capability list or meaning rule.
- `semantic_gate` stays the sole Meaning Authority, and `LayoutEngine` the sole layout authority.
- It is optional. Normal compilation keeps the same result and output, with no measurable slowdown.
- It never changes source files and never runs the program.
- Its output is ordered, repeatable and has a version number.
- It separates **supported**, **not supported**, **deferred** and **unknown**. A keyword or a parser form alone does not prove support.
- It says "unknown" when the compiler does not have the fact.

---

## 4. Starting order for the review

The review may change this order when it has evidence.

| Order | Slice | What exists on the base | Main gap |
|---|---|---|---|
| 1 | Machine-readable diagnostics | `Diagnostic` in `src/span.rs` holds the code, catalog key, named fields and position; the catalog has 202 messages | Parser errors print no code, and they ignore `--lang` |
| 2 | Module and function inspection | The module graph from P0-2 | The export lists in `lib/**/*.std.toml` are written by hand and can differ from the source |
| 3 | Supported-feature list | The dictionary, the target list and the profile list | No single source says what each target and profile supports |

There is no query command today: the CLI has `logo`, `compile`, `check`, `test` and `tokens`. The only output to protect is the normal text output.

Slice 3 has the highest value but also the highest risk of a hand-written second list. The compiler version, targets and profiles are already known, so slice 1 may include them.

---

## 5. Notes for existing LEX-BC cards

These notes prevent rework. They add no output, test or closing condition.

| Card | Note |
|---|---|
| P0-8 | One dictionary stays the only list of words. Do not add a second table for tools |
| DF-7 | A fact used in a message, such as a type or a name, stays a named field and is not only written into the text |
| P0-3 and P0-6 | A new exported form is recorded in the module graph, not only in lowering |
| Stage 3 closure | The closure report lists what the review needs: open diagnostic gaps and export facts that are missing |

---

## 6. Roadmap text

Apply these edits exactly, in one documents-only PR.

**6.1** Header, after the line for Addendum 03:

> Amended: 2026-12-25 (Addendum 04, compiler queries placement, [`master-roadmap-addendum-04.md`](master-roadmap-addendum-04.md))

**6.2** Section 6.1, table row 2, status:

> Active in stages (`OD-LEX-BC-RFC-APPROVAL-01`); see `current-authority.md`

**6.3** Section 3, "Inter-stage placement", last sentence. Replace "neither is authorized" with:

> LEX-BC is active in stages under `current-authority.md`; NCL-BC is not authorized

**6.4** Section 6.1, at the end of the NCL-BC list:

> - **Priority:** small, reusable libraries chosen from real workloads (numbers, text and bytes, sort and search, bounded collections), without hidden copies or allocations. A production API is frozen only after a workload has used it.

**6.5** Section 6.1, after NCL-BC:

> **Compiler queries (planning window, not a milestone)**
>
> - **Goal:** people and tools can ask the compiler which diagnostics, modules, functions and features it really supports.
> - **Placement:** a read-only review after LEX-BC closes, beside preparation of the NCL-BC RFC. Each slice needs its own owner approval. This work is not an entry condition for NCL-BC or Stage C.
> - **Rules:** `OD-TOOL-QUERY-01` section 3. Queries are read-only and optional, and reuse compiler facts. They add no second grammar, catalogue or Meaning Authority.

**6.6** Stage C, at the end of the "Tooling moved forward from Stage D" item:

> The LSP foundation uses the compiler's own diagnostic and module facts and does not rebuild them.

**6.7** Stage D, after D6:

> Change-impact analysis and suggested corrections may be considered with D6 if earlier compiler queries have proved useful. They are not D6 exit conditions.

**6.8** Section 10, new decision 23:

> 23. Read-only compiler queries are placed in a planning window after LEX-BC (`OD-TOOL-QUERY-01`, 2026-12-25). Placement only: no stage, gate or implementation is authorized.

**6.9** Section 10.1, new rows:

> | Automatic source rewriting or repair by the compiler | Deferred | A suggestion is not proof of correctness; the user must validate the change |
> | A separate dialect, grammar or feature catalogue for tools | Not adopted | It would compete with the dictionary and `semantic_gate` |

`docs/architecture/master-roadmap-addendum-04.md` is a short provenance record in the form of Addendum 03. `CHANGELOG.md` gets one line.

---

## 7. When

Open the documents PR beside the Stage 1 report. It must not interrupt cards 2 and 3 of LEX-BC Stage 1.

---

## 8. Planning cards

The cards follow `OD-LEX-BC-CARD-01`. The planner completes the examples when each card opens, from the code as it is then. The order is Q0, Q1, Q2 beside NCL-BC, then Q3 if it has a real source. Q4 runs after the first useful slice. Each card needs its own owner approval.

### Q0: review

- **Result:** one report of at most three pages. For each slice: adopt, narrow, defer, reject or already done. It includes a "do nothing" option.
- **Fixed points:** `OD-TOOL-QUERY-01`; read-only; no code.
- **Check first:** the facts in section 4, because LEX-BC will have changed some of them.
- **Not in this card:** a command name, a format, or new roadmap text.

### Q1: machine-readable diagnostics

- **Result:** a user can ask `check` for its errors as data. Each error has the code, catalog key, severity, position, named fields and both texts. A header gives the compiler version, format version, target and profile.
- **Fixed points:** the same `Diagnostic` values as the text output; text output stays byte-identical; unknown positions are marked as unknown.
- **Examples to prepare:** a type error, an unknown name, an error in an imported module, two errors in one file, a parser error, a file that does not exist, and a correct program (empty list).
- **Baseline:** none expected.
- **Not in this card:** suggested corrections; new positions that the compiler does not have.

### Q2: module and function inspection

- **Result:** a user can ask what a module offers: public functions, types and constants, with parameters, modes, return types and generic parameters.
- **Fixed points:** read from the module graph after semantic checks; private items are not shown; no second symbol table.
- **Examples to prepare:** a `core` module, a user module, a private function, a generic function, a constant, an `INOUT` parameter, a module with an error, and a module that does not exist.
- **Useful side result:** a check that finds a hand-written export list that differs from the source.
- **Not in this card:** external C interfaces (Stage C).

### Q3: supported-feature list

- **Result:** a user can ask if a feature works on a target and profile, and gets supported, not supported, deferred or unknown.
- **Decision needed first:** which existing structure owns the answer. If the only possible source is a new hand-written list, stop and return the card to the owner.
- **Proof:** every "supported" answer has a program that compiles and runs. Every "not supported" answer has a program that is rejected with a clear error.

### Q4: measure the benefit

- **When:** after Q1 or Q2 exists.
- **Result:** a short report that says if the queries help a person or an AI agent to write correct Logicodex.
- **Method:** the same compiler build, tasks, model, tools and limits, with and without the query. About 10 to 15 tasks: ordinary, library discovery, unsupported feature, and ownership. Independent tests decide if a result is correct. Repeat each task in new sessions.
- **Measure:** first compile success, correct result, number of corrections, tokens, use of functions that do not exist, and wrong programs accepted.
- **Report:** all runs, including failed ones. A small pilot shows a direction, not a proof.
- **Stop rule:** if there is no useful gain, do not extend the queries.

---

**Not authorized:** any query command or output format, a source change, a change to LEX-BC scope or order, NCL-BC, or a release.

*End of decision.*
