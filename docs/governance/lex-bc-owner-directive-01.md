# LEX-BC Owner Directive 01: Permanent roadmap placement, critical defect triage and read-only preparation

**Decision ID:** `OD-LEX-BC-01`
**Date:** 2026-12-17
**Addressed to:** implementation agent (Awang)
**Repository:** `msa-studio/logicodex`
**Reference baseline:** `main` at `32eae370e4f06d2c075a11eebcc19345e0fd7d4a` (MOD-02a, #202). Use the current `main` when each PR opens.
**Commit this file as:** `docs/governance/lex-bc-owner-directive-01.md`, verbatim, in PR LEX-R1 (section 2).

**Inputs** (owner copies, sent with this directive; SHA-256 of the files as sent):

| Input | SHA-256 |
|---|---|
| LEX-BC proposal rev 0.1 (`LEX-BC-RFC-PROPOSAL-01`) | `fb7436ae5d338531a7c65d57f6b05292307a4e260f252d9ad105b34d1b4d2c96` |
| LEX-BC Technical Review, 2026-12-17 | `714b767af56c5159d54c3c7559e9a78ca4302357ba08215f754678d7235c04d7` |
| Probe archive `lexbc-review-probes.tar.gz` (54 probes) | `25d1cdb0fa67ccdbfe9b8fb02d102ab3371f90dd9e8242968f0c0acf8830383e` |
| LEX-BC revised direction and owner decision proposal rev 0.2 | `888c93ea7286e60536edf9a7d1ad3aae81724ee01c14acf7fad23443ca37926d` |

---

## Owner approval

I, `adyabd79`, owner of Logicodex, approve this directive:

1. **MOD-BC continues without interruption** under `OD-MOD-BC-A-MOD-1`. The only exception is a confirmed critical defect under section 3.4, and even then MOD-BC pauses only for the bounded hotfix I separately authorize.
2. **LEX-BC is placed permanently in the master roadmap** as a named milestone between MOD-BC and Stage C, together with the native core library milestone that follows it. This goes through docs-only PR LEX-R1 under roadmap section 11 change control. Placement is direction, not authorization to implement.
3. **Read-only defect triage** of DF-1 to DF-7 (section 3) and **read-only LEX-00 preparation** (section 4) may start now in an isolated workspace.
4. **Decision status** for LEX-D1 to LEX-D10 is as recorded in section 6.

This directive does **not** authorize any change to `src/`, `tests/`, `dict/`, `lib/`, `Cargo.*` or workflows. It also does not authorize a hotfix, any LEX implementation, any change to the active sequence in `current-authority.md`, a release, or any reopening of the Stage B audit.

**Signed:** adyabd79 — **ACCEPT** — 2026-12-17

---

## 0. Summary: three tracks, MOD-BC first

| Track | What | Repository effect | Relation to MOD-BC |
|---|---|---|---|
| **M** | MOD-BC, unchanged | As its work order says | Active; has priority on every conflict |
| **R** | PR LEX-R1: add LEX-BC to the roadmap permanently | Docs only (section 2.1 file list) | Runs in parallel as a limited owner exception to MOD-BC's one-PR-at-a-time rule; MOD PRs merge first on conflict |
| **T/P** | Defect triage (T) and LEX-00 preparation (P) | None. Isolated workspace, reports to the owner. | Never blocks MOD-BC, except for a confirmed critical defect (section 3.4) |

---

## 1. MOD-BC continues

- Follow `docs/governance/mod-bc-work-order-a-mod-1.md` exactly: same order, same cards, same stop conditions.
- Do not delay, reorder, merge or split any MOD PR because of LEX-BC.
- Do not change any file a MOD PR is moving or editing, except `CHANGELOG.md` in LEX-R1 (section 2.5).
- MOD-BC stays behaviour-neutral. LEX work must never be carried inside a MOD PR, and no MOD PR may be widened to fix a defect.
- The **only** reason to stop MOD-BC work is section 3.4. Even then:
  - Bring the MOD PR currently in progress to "ready for owner review" first, unless the defect makes its own evidence invalid.
  - Report to the owner.
  - Wait. The owner decides whether a hotfix goes in between two MOD PRs.

---

## 2. Track R: PR LEX-R1, permanent roadmap placement (docs only)

### 2.1 Files

**Allowed:**

| File | Change |
|---|---|
| `docs/architecture/master-roadmap-addendum-02.md` | **New.** Provenance record of the LEX-BC placement, in the same pattern as Addendum 01: status "Approved amendment — folded into master-roadmap.md", with no independent authority after folding. |
| `docs/architecture/master-roadmap.md` | Fold the amendment in (section 2.2). |
| `docs/governance/lex-bc-owner-directive-01.md` | This file, verbatim. |
| `CHANGELOG.md` | One entry for the roadmap amendment. |
| `docs/architecture/master-roadmap-adoption-report.md` | Only if it tracks addenda or recorded decisions; traceability rows only. |
| `docs/architecture/current-authority.md` | **At most one status note** stating that LEX-BC is placed in the roadmap and not authorized, and that MOD-BC remains the active milestone. Do **not** change the `Active owner-locked sequence` heading or its contents. Do not add that heading anywhere else. |

**Not allowed:** anything under `src/`, `tests/`, `dict/`, `lib/`, `stdlib/`, `research/`, `Cargo.*`, `.github/workflows/`, the MOD-BC work order, MOD-BC baselines, and Stage B governance records.

### 2.2 Roadmap changes (fold into `master-roadmap.md`)

1. **Header:** add `Amended: 2026-12-17 (Addendum 02, LEX-BC placement)`.
2. **Section 3, Current position:** add one bullet. MOD-BC is the active milestone under `current-authority.md`. LEX-BC and NCL-BC are placed after it (section 6.1) and are not authorized.
3. **Section 6:** keep Stages A to H as they are. Do not rename or renumber any stage. Insert a new subsection **"6.1 Inter-stage milestones between Stage B and Stage C"** after the Stage B block, using the text in section 2.3 below. Editorial wording may be tightened. Meaning may not change.
4. **Stage C entry gate:** replace it with: *"Stage B closed; MOD-BC, LEX-BC and NCL-BC closed (section 6.1); FFI RFC approved."* Add one sentence: *"FFI-C1 has no technical dependency on LEX-BC; running it earlier requires a separate explicit owner decision."*
5. **Stage D:** add one note. Selected D2 to D5 obligations may transfer to LEX-BC, but only through the crosswalk in the approved LEX-BC RFC. Until that RFC is approved, D1 to D6 scope is unchanged. A transferred obligation is qualified once, in its owning milestone, and recorded as satisfied by that evidence.
6. **Section 9, Target capability:** add a note under the table. LEX-BC and NCL-BC deliverables are qualified at their own closure and count as available from Stage C onward. The exact capability rows are added by the LEX-BC RFC after LEX-00, not by this amendment.
7. **Section 10, Recorded decisions:** append:
   - **19.** LEX-BC (language expressiveness) is a permanent inter-stage milestone after MOD-BC and before NCL-BC and Stage C. Its P0 scope is hard-capped and selected after LEX-00 on the post-MOD-14 tree. Scope candidates are drawn from the FUT register, not from a parallel catalogue.
   - **20.** NCL-BC (native core library qualification) follows LEX-BC and precedes Stage C. Small native libraries written during LEX-BC are reference workloads, not frozen production APIs.
   - **21.** Confirmed correctness defects in closed stages are repaired through bounded owner-authorized fixes with targeted revalidation. Stage B stays closed, and its general audit is not reopened.
8. **Section 10.1, Considered and not adopted:** add these rows, rationale only:

   | Proposal | Decision | Reason |
   |---|---|---|
   | First-class view or reference types with lifetimes in LEX-BC | Not adopted | Conflicts with M13 (D7, D12). Parameter-only views are the design direction. |
   | Traits as mandatory P0 | Not adopted as stated | Trigger-gated P1 |
   | Capturing closures and allocator interfaces in LEX-BC | Deferred | Escape and lifetime problems; FUT-04 |
   | Moving all Stage D features before Stage C | Not adopted | Unbounded scope; Beta delay |

### 2.3 Text for the new section 6.1

> ### 6.1 Inter-stage milestones between Stage B and Stage C
>
> These milestones keep the Alpha 2 version convention (`0.x.y-alpha.n`). They close under section 8. Each starts only when `current-authority.md` names it and its RFC or work order is approved.
>
> | Order | Milestone | Status |
> |---|---|---|
> | 1 | MOD-BC: compiler modularization | Active (`OD-MOD-BC-A-MOD-1`) |
> | 2 | LEX-BC: language expressiveness | Placed (`OD-LEX-BC-01`); not authorized |
> | 3 | NCL-BC: native core library qualification | Placed (`OD-LEX-BC-01`); not authorized |
>
> **LEX-BC — Language Expressiveness**
>
> - **Goal:** reusable, memory-aware native libraries and compiler-shaped programs can be written in Logicodex without type-specific duplication, capacity-specific APIs or avoidable copying.
> - **Scope (candidates; the exact P0 cut is set by the LEX-BC RFC after LEX-00):**
>   - repair of confirmed defects and surface hygiene (single dictionary source, contextual keywords, Malay spellings for existing forms);
>   - module completeness: exported types, constants and generic functions; one monomorphization over the module graph;
>   - generic structs and typed integer parameters, extending GN-1..GN-6;
>   - algebraic data types with `LayoutEngine`-owned tagged-union layout, exhaustive matching and typed error propagation;
>   - parameter-only array and text views (no first-class references), element places and replace/swap;
>   - non-capturing, mode-aware function references;
>   - defined integer operation semantics;
>   - bounded constant expressions.
> - **Entry gate:** MOD-BC closed (MOD-14). LEX-00 inventory complete on the post-MOD-14 tree. LEX-BC RFC approved with the selected P0 scope, the D7/D12/AR-1 amendment for parameter-only views, the frozen-API evolution decision (LEX-D8) and the logical/arithmetic semantics decision (LEX-D9).
> - **Exit proof:** native modular workloads built through the normal module path: the CPB-4 token classifier, module path normalizer and diagnostic formatter; generic sort and search with unsigned and user-type comparators; a fixed-capacity vector and map with owned text; a binary record decoder on in-memory fixtures. Each has negative cases and bilingual equivalents.
> - **Assurance:** reuse the MOD-01 equivalence and performance harness, V2 identity, D18 fuzzing, the CPB-3 freeze test or an approved versioned successor, and the integrity gates. Performance budgets are fixed from measured baseline noise before implementation.
> - **Non-goals:** first-class references or lifetimes; capturing closures; dynamic dispatch; heap allocators and growable collections; regions, RC or generational handles; general compile-time evaluation, macros or reflection; SIMD; mutable statics; foreign ABI expansion or FFI callbacks; recursive value types and destructors. Static traits enter only as P1 with an owner-approved evidence trigger.
>
> **NCL-BC — Native Core Library Qualification**
>
> - **Goal:** a bounded set of `core.*` (and selected `std.*`) libraries in Logicodex, built on LEX-BC features, qualified as production APIs.
> - **Entry gate:** LEX-BC closed. NCL-BC RFC approved with library inventory, API stability policy and profile availability.
> - **Exit proof:** the qualified libraries pass contract tests through the normal import path on every declared profile, with no external C implementation standing in for a library function.
> - **Non-goals:** external C ecosystem (Stage C); heap collections unless separately approved by an allocator-policy RFC.

### 2.4 Validation for LEX-R1

Docs only, so use targeted validation:

- documentation, governance and authority-document checks;
- version-reference hygiene;
- `make quick`;
- the CPB-3 and identity freeze tests, to show nothing outside the docs changed.

Report the exact commands and results. A full `make integrity` is required only if the gates demand it for a docs change. Label the PR `size-exception` if it exceeds 500 changed lines.

### 2.5 Parallel-PR rule (limited exception)

- The owner authorizes LEX-R1 to be open at the same time as the current MOD PR. This exception covers LEX-R1 only.
- If both touch `CHANGELOG.md`, the MOD PR merges first and LEX-R1 rebases.
- LEX-R1 must not wait on MOD-BC, and MOD-BC must not wait on LEX-R1.
- Stop LEX-R1 and report if any change outside section 2.1 seems necessary.

---

## 3. Track T: defect triage (read-only)

### 3.1 Isolation

- Work in a separate clone or worktree outside the main tree.
- No commits to `main` and no production edits.
- Put probes, manifests and logs outside the repository tree. Keep hashes and a retrieval or backup location.
- Commit no generated binaries or raw logs.

### 3.2 Method

For each defect:

- Reproduce at the **current `main`** and at the **accepted Stage B baseline** (`5c6dc80aa1e18f594fd3180379ec20bff1fcb40c`, PR #194).
- Pin the toolchain: LLVM 23.1.x from `toolchain/llvm.lock.json` and Rust 1.100.0. Record exact versions.
- Use clean output directories. Record full exit status, stdout and stderr.
- Keep a machine-readable manifest (`expected-results.json`) with source hash, command, expected result, observed result and classification.
- Check debug execution and release or optimized IR.
- Cover both constant and runtime paths.

### 3.3 Scope (from proposal rev 0.2 section 2)

| ID | What to establish |
|---|---|
| **DF-1** (critical candidate) | Unsigned division, remainder, comparisons and right shift follow operand types for **every** integer width, at boundary values, through casts, and on constant and runtime paths. Probes G05 to G07 are a starting point, not the full test set. |
| **DF-3** (critical candidate) | Zero divisor, signed `MIN / -1` (division **and** remainder), and invalid shift counts (`>=` width, and negative counts if expressible). Record whether UB or poison reaches LLVM in safe code. |
| **DF-5** (critical candidate) | Every catch-all in type, expression and statement lowering (`lower_type_ast`, `lower_stmt_ast`, `lower_expr_ast`, and the unary-operator mapping). Record which inputs reach a silent `Unit` and whether any produces an accepted program or binary. Dormant AST forms must not be activated by removing a rejection. |
| DF-2 | Find the existing normative contract for `&&` and `||` (docs, dictionary, tests). Classify the current behaviour as a defect or as historical behaviour needing an approved change. Include side-effect and trap-avoidance cases. |
| DF-4 | Generic enums over user structs and user enums. Separate unsupported combinations from implementation defects. |
| DF-6 | Non-exhaustive `match` over closed enums. List currently valid programs that would be rejected. |
| DF-7 | Diagnostics showing internal representations, mangled names, `0:0` spans, or missing generic-instance context. |

Classify each as one of: `CONFIRMED_DEFECT`, `POLICY_DECISION`, `INTENTIONAL_REJECTION`, `DIAGNOSTIC_QUALITY` or `UNCONFIRMED`. If reproduction fails, record the item as `UNCONFIRMED`. Never manufacture a finding.

### 3.4 Critical escalation: the only MOD-BC exception

A finding is **critical** only if it is confirmed **and** it is one of:

- silent miscompilation, meaning a wrong result with no diagnostic (DF-1);
- UB or poison reachable from safe code (DF-3);
- invalid acceptance, meaning an unsupported construct produces an accepted program or binary (DF-5).

When a finding is critical:

1. Report to the owner at once: manifest, minimal reproductions, affected widths and paths, and the files involved.
2. Propose a bounded hotfix. Include:
   - the exact files and the defined semantics. For DF-3 this means a deterministic failure with proposed new runtime IDs under D1 and the D17 registry policy; wrapping `+ - *` stays as NU-4.
   - the tests;
   - the MOD-01 baseline rows affected;
   - the compatibility delta.
3. **Wait for explicit owner authorization.** If authorized, the hotfix is **one separate PR** (`LEX-HF-<n>`) placed **between** two MOD PRs:
   - after the current MOD PR merges, before the next one starts;
   - never inside a move-only MOD PR;
   - before the MOD PR that moves the affected file (`codegen.rs`: MOD-10/11; `hir.rs`: MOD-08a/08b; `semantic_gate.rs`: MOD-09), or after it against the new location.
4. A hotfix:
   - keeps the historical MOD-01 baseline;
   - issues a successor baseline **only for the affected rows**;
   - records the change as an approved compatibility delta, never as equivalence;
   - revalidates the affected Stage B predicates and current MOD fitness only, with no new D19 audit;
   - contains no feature work.

Non-critical items (DF-2, DF-4, DF-6, DF-7, and any confirmed defect the owner does not hotfix) go to **LEX-01**. MOD-BC does not stop for them.

---

## 4. Track P: LEX-00 preparation (read-only)

Prepare now, then rebase onto the post-MOD-14 tree before the inventory is finalized. Nothing here selects scope; the owner selects P0 after LEX-00.

1. **Inventory method:**
   - Record each candidate feature under the proposal rev 0.1 section 5 fields.
   - States: SUPPORTED / PARTIAL / DORMANT / MISSING / INTENTIONALLY_REJECTED / DEFECT / UNKNOWN.
   - Evidence for each: post-MOD module path, probe, negative case and profile.
2. **FUT mapping:** map every candidate to the FUT register (FUT-01..FUT-25, FUT-29, FUT-30) and to the D2 to D5 and C obligations. Do not create a parallel catalogue.
3. **Dependency DAG** at feature level, consistent with the review's section 7. Mark where slices LEX-03 and LEX-05 may interleave.
4. **Compatibility-evolution strategy (LEX-D8):**
   - List every frozen AST and HIR enum (`ast::Stmt`, `ast::Expr`, `ast::Type`, `ast::BinaryOp`, `hir::ExprAst`, `hir::StmtAst`, `hir::TypeAst`) and the known consumers.
   - Compare a versioned extension API with a one-time owner-approved breaking evolution after MOD-14. Include migration-guide and downstream compile-fixture costs.
   - Recommend one. Neither option is source-compatible for existing exhaustive matches, so state that.
5. **Semantics proposal (LEX-D9):** short-circuit `&&` and `||`, and invalid division or shift behaviour on hosted and freestanding targets, with exact compatibility deltas.
6. **Performance budget plan:** which MOD-01 perf corpus members and workloads to measure, how to measure noise, and the proposed regression budget.
7. **Aspirational library files:** classify `lib/core/{ring_buffer,sync,memori,scheduler,capability,thread,gate,shard_manifest,io_error}.ldx` and `lib/std/net.ldx` as target workload, archive candidate or out of scope.

---

## 5. Deliverables to the owner

Return these as concise reports. Only LEX-R1 is a pull request.

| # | Deliverable | Form |
|---|---|---|
| 1 | **PR LEX-R1** (section 2) | Docs-only PR, "ready for owner review" |
| 2 | **Decision reconciliation:** for each LEX-D item and each rev 0.2 refinement, agree, amend with reason, or flag a conflict with source or authority | Report, at most 2 pages |
| 3 | **Defect reproduction report:** DF-1..DF-7 classification, manifest, commands, toolchain, and a critical yes or no with evidence | Report plus `expected-results.json` (outside the repository tree) |
| 4 | **Compatibility-evolution strategy** (section 4.4) | Report |
| 5 | **LEX-00 inventory plan** (section 4), dependency-aware, with the post-MOD-14 rebase steps | Report |

Order: deliverable 3 first if anything looks critical. Otherwise send 1 and 3, then 2, 4 and 5. Do not let any of these delay MOD-BC.

---

## 6. Decision status

| ID | Decision | Status under this directive |
|---|---|---|
| LEX-D1 | Strategic placement (MOD-BC → LEX-BC → NCL-BC → Stage C), hard cap on the core, no blanket feature authorization | **Approved.** Recorded in the roadmap by LEX-R1. |
| LEX-D2 | Read-only LEX-00 preparation now, finalized on the post-MOD-14 tree | **Approved** |
| LEX-D3 | Parameter-only views (no first-class references) | **Approved for detailed design only.** D7/D12/AR-1 amendment required before activation. |
| LEX-D4 | Non-capturing, mode-aware internal function references; no C callbacks or capture | **Approved for design only** |
| LEX-D5 | Static traits as trigger-gated P1; capturing closures and general allocators deferred | **Approved** |
| LEX-D6 | Tagged-union ADT layout in `LayoutEngine`; scalar `Option<I64>`/`Result<I64, I64>` ABI kept pending explicit retirement | **Approved for design only** |
| LEX-D7 | Single dictionary source, contextual keywords, approved Malay glossary; existing programs and mixed-language input preserved | **Approved for design only** |
| LEX-D8 | Frozen AST/HIR API evolution | **Pending.** Awang proposes (section 4.4). No frozen-contract change before the owner decides. |
| LEX-D9 | Short-circuit logic; deterministic failure for invalid division and shift; masked shifts only as a separate explicit operation | **Pending.** Awang proposes the exact semantics and deltas; the owner decides before implementation. |
| LEX-D10 | Immediate read-only triage of DF-1, DF-3 and DF-5 | **Approved (triage).** Any hotfix needs a separate explicit owner authorization (section 3.4). |

The exact P0 scope is approved only after LEX-00 on the post-MOD-14 baseline. The 23 to 39 PR-card estimate is planning evidence, not a commitment.

---

## 7. Stop conditions

Stop the affected track and report when:

- a confirmed critical defect exists (section 3.4);
- LEX-R1 needs a file outside section 2.1, or a change to stage letters, stage order of A to H, or the active sequence in `current-authority.md`;
- the roadmap text would transfer a D2 to D5 or C obligation before the LEX-BC RFC crosswalk is approved;
- any track would require a production change, or would delay, reorder or widen a MOD PR;
- a finding contradicts this directive or the review (report the evidence; do not silently follow either).

## 8. Explicitly not authorized

- LEX feature implementation of any kind, including any "small" syntax.
- Hotfixes without separate owner authorization.
- Changes to the CPB-3 freeze, the diagnostic identity registry, the runtime ID registry, the dictionary, or MOD-01 baselines.
- Activating dormant AST forms.
- Reopening the Stage B audit or its closure records.
- Release or publication.

*End of directive.*
