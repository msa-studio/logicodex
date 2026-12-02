# RFC: Stage B Memory Model

Status: `DESIGN_APPROVED_MODEL_SELECTED_STAGE_B` — owner design approval
recorded 2026-12-01
([`../governance/stage-b-rfc-design-approval.json`](../governance/stage-b-rfc-design-approval.json));
OD-MEM-1 decided 2026-12-02 as M13 core with M00 fixed-capacity inline storage
(decision D10 in
[`../governance/stage-b-decisions-final.json`](../governance/stage-b-decisions-final.json)).
Implementation authorized only through the bounded PRs of
[`../governance/stage-b-master-decisions-and-pr-plan.md`](../governance/stage-b-master-decisions-and-pr-plan.md).
MEM-B (memory track) closure: NOT recorded (plan section 8.1, PR-29).

Historical text below the status block (sections 5, 6, 6.1 and Appendix A) is
the original decision framework and research record; it is preserved as
written. Where it says "not selected", "unresolved" or `NOT_YET_EVALUATED`, the
decided state in sections 4.1, 10 and 11 below and the decision records govern.

Document ID: `RFC-B-MEM`. Gate: Stage B B-01 docs-only RFC gate.

Evidence status (as written when the design was approved, historical):
Appendix A records `NOT_YET_EVALUATED` empirical evidence and no scores. The
selection recorded by D10 rests on evidence set E-SEL (section 11), not on the
Appendix A rubric.

Claim boundary: this document is a decision framework plus a recommended next
research direction (section 6.1). It does not claim that any candidate is
viable, preferred, selected, or ready for implementation. The recommended next
direction is a process recommendation, not an owner resolution.

## 1. Objective

Provide the single Stage B memory model RFC required by
[`master-roadmap.md`](master-roadmap.md) (Stage B scope; recorded decision 5).
It must (a) evaluate generational references, reference counting,
regions/arenas, and mutable value semantics with deterministic decision
criteria, (b) state per execution profile which memory errors are prevented
statically, checked at runtime, or left unchecked, and (c) bound the first
implementation slice to string ownership, allocation policy, and array bounds.
It selects no model.

## 2. Authority and ownership

- Direction and stage placement: [`master-roadmap.md`](master-roadmap.md).
  Current authority and sequence: [`current-authority.md`](current-authority.md).
  This RFC changes neither.
- Owner: repository owner (`adyabd79`) owns design approval, model selection,
  and implementation authorization. This document grants none of them.
- Preserved boundaries (all unchanged by this RFC):
  - `semantic_gate` is the sole Meaning Authority; any memory rule that
    affects meaning is defined there, not in a backend or runtime.
  - HIR is canonical; memory constructs, if any, must be expressible in HIR.
  - LLVM is the sole production backend.
  - `semantic.rs::Analyzer` is `LegacyReferenceOnly`; it is not a design input
    or a landing site.
  - `LayoutEngine` is the target-sensitive layout authority; any handle,
    header, or slot layout is owned by it.
  - Unsupported behavior fails closed with a structured diagnostic.
  - `FutureReserved` and dormant paths stay inactive.
  - Community and Enterprise semantics stay isolated; Assurance may consume
    but not redefine memory meaning.

## 3. Exact scope

In scope (design only):

1. Candidate evaluation: generational references (GR), reference counting
   (RC), regions/arenas (RA), mutable value semantics (MVS), and the
   explicit combinations listed in section 6.
2. Decision procedure (section 5) with a uniform design screen, hard gates, a
   fixed-weight rubric with complete anchors, and a deterministic tie-break;
   and the cross-RFC runtime failure-policy invariant `INV-RFP-1` (4.1).
3. Per-profile guarantee floor (section 4).
4. First-slice boundary: string ownership, allocation policy, array bounds.
5. Interface constraints toward [`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md)
   and [`assurance-v1-v2-design.md`](assurance-v1-v2-design.md). The text RFC
   remains ownership-neutral; this RFC must not pre-commit text ABI or text
   ownership, and text must not depend on the selected model.
6. A research status and evidence appendix (Appendix A) that records what is
   and is not yet evaluated, and the future protocols for producing evidence.

## 4. Execution profiles and guarantee floor

Profiles follow the roadmap invariant "freestanding-first; runtime is an
opt-in profile". Names here are descriptive labels for this RFC only; this RFC
does not create profile syntax or flags.

Legend: **S** = prevented statically (compile-time rejection); **R** = checked
at runtime with a defined, deterministic failure; **U** = unchecked (undefined
by the language; the program's responsibility); **X** = not applicable.

The table is a *required floor* that any candidate must meet to pass hard gate
HG-3. It describes the target of the design, not behavior of the current
compiler, and asserts no implemented guarantee.

| Memory error class | Freestanding (no runtime linked) | Hosted core (default today's shape) | Opt-in runtime profile |
|---|---|---|---|
| Array/slice out-of-bounds access (safe code) | R (inline bounds check; trap defined) | R | R |
| Use-after-free of language-managed storage (safe code) | S or R (candidate-dependent; U not permitted) | S or R | S or R |
| Double free (safe code) | S (no user-visible free in safe code) | S | S |
| Leak of language-managed storage | U (not a safety property) | U, with leak diagnostics optional | U, optional runtime report |
| Uninitialized read (safe code) | S | S | S |
| Aliased mutation of the same storage via two safe names | S or defined-by-semantics (candidate-dependent; U not permitted) | same | same |
| Data race | X (no threads in the Stage B slice) | X | X until a later stage defines concurrency |
| Memory errors via explicitly `unsafe`/FFI boundary code | U (existing boundary rules apply) | U | U |
| Stack exhaustion | U | U | R only if the runtime profile defines it |

Rules:

- "U" is permitted only for classes the table marks U. Any candidate that
  needs U for a class marked S/R fails HG-3.
- Safe code means code outside the existing unsafe/FFI boundary constructs.
  This RFC does not change the unsafe/FFI boundary rules.
- A runtime check (R) must have a defined, deterministic failure behavior
  (diagnostic or trap) governed by `INV-RFP-1` (4.1) and selected by the owner
  (OD-RFP-1 = OD-MEM-4); silent continuation is never acceptable.
- Anything the selected model cannot classify S, R, or U with a stated test
  fails closed: the construct is rejected with a structured diagnostic.

### 4.1 Cross-RFC runtime failure-policy invariant (`INV-RFP-1`)

`INV-RFP-1` is the single runtime failure-policy invariant shared by this RFC,
[`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md),
[`diagnostic-message-catalog.md`](diagnostic-message-catalog.md), and
[`assurance-v1-v2-design.md`](assurance-v1-v2-design.md). Those documents
reference it and must not restate or vary it. Its content is a design-only
recommendation; the choices it leaves open are one owner decision,
**OD-RFP-1**, which is the same decision as OD-MEM-4 and OD-TEXT-2 (not three
decisions).

**Decided (D1, 2026-12-02 record
[`../governance/stage-b-memory-owner-decisions-d1-d3.json`](../governance/stage-b-memory-owner-decisions-d1-d3.json)):**
freestanding uses `llvm.trap`; hosted Linux x86_64 blocks SIGPIPE, makes one
best-effort `write(2, "logicodex-rt:<id>\n")` and calls `exit_group(70)`; no
unwinding; other hosted targets reject runtime-checked constructs at compile
time. The options and "not decided" cells below are the original design
framing, retained as history; the registry of runtime IDs is plan section 5.2.

Invariant (recommended, awaiting owner decision): a failure detected at run
time in safe code (an R cell of section 4, or a runtime-checked text operation)
must, in every profile:

1. end the failing operation through exactly one profile-defined *failure
   action*; it never continues silently, wraps, clamps, or falls back to
   undefined behavior;
2. have a stable diagnostic identity (numeric code from the single registry in
   [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md)) that does
   not depend on candidate, profile, optimization level, or language;
3. use a failure path that is catalog-independent and cannot itself fail
   recursively: it allocates nothing, calls no renderer or serializer, and
   carries at most the numeric identity and fixed-width fields, per the
   emergency representation in the catalog RFC;
4. be distinct from compile-time rejection and from a compiler defect (a
   compiler panic is never a defined runtime failure);
5. state, per profile, what an observer can and cannot see, without implying
   an observation channel the profile lacks.

Profile-by-dimension decision table. Every cell is an owner decision; the
entries are the options the owner may choose from, not a selection:

| Dimension | Freestanding | Hosted core | Opt-in runtime profile |
|---|---|---|---|
| Failure action | Options: trap; owner-provided handler hook that does not return. Not decided | Options: trap; emit-then-exit; Not decided | Options: as hosted core, or runtime-defined. Not decided |
| Diagnostic emission | No output channel is assumed. Identity is observable only if the owner defines a hook or a fixed memory/exit convention. Not decided | Options: emergency record to a standard error channel before the action. Not decided | Options: as hosted core plus an optional runtime report. Not decided |
| Exit status | Not applicable unless a hosted-style environment exists; otherwise owner-defined. Not decided | Options: one documented nonzero value distinct from compile failure and from ordinary program exit. Not decided | Options: as hosted core. Not decided |
| Unwinding | Not assumed; no unwinder may be required. Not decided | Options: none (no unwinding). Not decided; unwinding would need its own RFC | Options: none unless a later RFC defines it. Not decided |
| Observability guarantee | Must be stated as "identity not recoverable" or as the chosen hook/convention; never left implicit | Must state what the emergency record and exit status expose | Must state what the runtime adds |

Rules for the owner decision:

- Compile-time rejection is unaffected: it always yields a structured
  diagnostic through the catalog.
- A candidate whose R cells cannot be given a defined failure action under the
  chosen policy fails HG-6.
- Until OD-RFP-1 is decided, no runtime check has an authorized failure
  behavior, HG-6 cannot be satisfied, and only compile-time-checkable cases are
  testable.
- This invariant decides nothing about the memory model, ownership, or the
  text ABI.


## 5. Decision procedure (deterministic criteria)

The procedure is defined here and applied at candidate-selection time using
evidence recorded in an appendix PR. Same inputs must produce the same ranking.
This document defines the procedure only; it does not apply it. The current
evidence state is the missing-evidence ledger in Appendix A (all
`NOT_YET_EVALUATED`). Design-screening answers (qualitative, paper analysis)
and empirical implementation evidence (measured) are separate (Appendix A.2)
and must not be conflated: a screening answer is never a score.

Decision classes used in this RFC: **design-only recommendation** (a proposal
in this document, binding on nobody); **owner decision** (an OD item, recorded
by the owner, never implied by this document); **later implementation gate**
(a condition in section 11, required before source changes, not for design
acceptance).

### 5.0 Candidate set and screen order

1. The candidate set is GR, RC, RA, MVS, plus any combination explicitly
   proposed as one coherent candidate (6.1.2). All members receive the same
   DS-1..DS-7 screen (6.1.1) before any hard-gate verdict or score.
2. A candidate leaves the set only by (a) a recorded hard-gate FAIL with
   evidence, or (b) a recorded owner decision to withdraw it. A candidate is
   never removed because it was screened later, less deeply, or by a different
   method than another.
3. Ranking (5.2) is permitted only when every candidate still in the set has
   every HG cell and every rubric input recorded (5.4). While any candidate in
   the set has an unknown (`NOT_YET_EVALUATED`) cell or input, ranking is
   blocked; no partial ranking is produced.

### 5.1 Hard gates (pass/fail; any FAIL eliminates the candidate)

| ID | Gate |
|---|---|
| HG-1 | Expressible in canonical HIR with `semantic_gate` as the only rule owner; no second meaning authority. |
| HG-2 | Compatible with LLVM as sole production backend without a new backend or mandatory runtime in the freestanding profile. |
| HG-3 | Meets the section 4 guarantee floor for all three profiles. |
| HG-4 | Layout of any handle/header/slot is expressible through `LayoutEngine`. |
| HG-5 | Does not require an RFC-external dependency, trait system, or generics beyond the Stage B minimal monomorphized subset. |
| HG-6 | Every rejected or runtime-failing case maps to a deterministic diagnostic or trap with a stable identity under `INV-RFP-1` (section 4.1; see [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md)). |
| HG-7 | A first slice exists limited to string ownership, allocation policy and array bounds, with no pre-commitment of Stages C–D features. |

### 5.2 Weighted rubric (candidates passing all gates)

Applicable only at candidate selection, after the Appendix A evidence exists;
not applied by this document. Weights and anchors below are a design-only
recommendation and change only by owner decision (OD-MEM-2).

Each criterion is scored 0–3 by the fixed anchor table below. Every score is a
pure function of one recorded input (the "assessor input"); no interpolation
and no judgment between anchors.

| Criterion (weight) | Assessor input (recorded with the evidence) | 0 | 1 | 2 | 3 |
|---|---|---|---|---|---|
| Safety floor margin (5) | n = number of section 4 classes where the candidate's guarantee is strictly stronger than the floor, and in how many profiles | n = 0 | n = 1, in some but not all profiles | n = 1, in all three profiles | n ≥ 2 |
| Freestanding cost (4) | runtime-needed flag; per-allocation header bytes h and runtime state bytes r from A.4 | needs a runtime | no runtime; h > 0 and r > 0 | no runtime; exactly one of h, r is > 0 | no runtime; h = 0 and r = 0 |
| Programming-model cost (4) | k = number of distinct annotation kinds a programmer writes in the Stage B exit-proof program | k > 3 | k = 3 | k = 1 or 2 | k = 0 |
| Diagnosability (3) | f = fraction of the DS-6 rejected/failing patterns that have a specific registered identity | f = 0 (generic only) | 0 < f < 0.5 | 0.5 ≤ f < 1 | f = 1 |
| Formalizability (3) | m = number of rules in a written core calculus | none written | m > 20 | 11 ≤ m ≤ 20 | m ≤ 10 |
| Forward compatibility with Stages C–D (3) | for FFI ownership and for allocators: composes without change to the model's rules, composes only with rule amendments, or blocked | either blocked | both compose only with amendments | one composes without change, the other with amendments | both compose without change |
| Implementation size in the first slice (2) | q = measured changed files and lines divided by owner budget B (A.5) | q > 2 | 1.5 < q ≤ 2 | 1 < q ≤ 1.5 | q ≤ 1 |

For a combination, every input is measured on the combined rule set (union of
annotations, classes, and rules).

Score = Σ weight × anchor score (maximum 72).

Assessor protocol:

1. Two assessors score each candidate independently from the same recorded
   inputs and evidence; each records the input values, the artifact reference
   for each, and the resulting anchor score.
2. If the recorded inputs agree but scores differ, the anchor was misapplied:
   the score is recomputed from the table and the correction is recorded.
3. If the recorded inputs differ, the criterion is `DISPUTED`. A `DISPUTED`
   criterion blocks ranking exactly as an unknown one does (5.0 item 3) until
   the owner decides which input stands (recorded as an owner decision under
   OD-MEM-2).
4. Assessors may not score a criterion whose input is unknown (5.4).

### 5.3 Tie-break (in order)

When totals are equal, compare the tied candidates' anchor scores criterion by
criterion in this fixed order, and stop at the first difference (higher score
wins): safety floor margin; freestanding cost; programming-model cost;
diagnosability; formalizability; forward compatibility; implementation size.
If every anchor score is equal, the lower measured q wins. If q is also equal,
there is no selection and the case is escalated to the owner (OD-MEM-1).

### 5.4 Evidence rule

- A score is valid only when backed by recorded evidence (benchmark output,
  written analysis, or a worked example) for its assessor input.
- Unknown evidence is `NOT_YET_EVALUATED`. `NOT_YET_EVALUATED` is not score 0,
  not a failing anchor, and not a gate FAIL: it blocks ranking (5.0 item 3).
  An invented PASS, FAIL, or number is never used in its place.
- Anchor score 0 is awarded only when the recorded input satisfies the 0
  column of the anchor table.
- No prototype source may be landed under this RFC.

## 6. Candidates (evaluated, none selected)

| Candidate | Summary | Known design pressure (evidence-bounded; to be scored, not decided here) |
|---|---|---|
| GR — generational references | Handles carry a generation checked at dereference | Meets use-after-free via R; needs per-slot generation state and a check at each use; freestanding feasible with owner-provided slot storage |
| RC — reference counting | Shared ownership with counted release | Needs counter state and deterministic release points; cycle handling must be stated; implicit cost in freestanding |
| RA — regions/arenas | Allocation tied to a region with bulk release | Low per-object cost; needs a lifetime relation between region and references (static or checked) to meet HG-3 |
| MVS — mutable value semantics | Values copied/moved; no shared mutable aliasing in safe code | Eliminates aliased mutation by construction; copy cost and large-value strategy must be stated; needs a rule for references to storage |
| Combination (for example MVS + RA, GR + RA) | Mixed model per construct | Allowed only if the combination is stated as one coherent rule set and passes all gates; complexity counts against the rubric |

The roadmap states the model is Logicodex's own design and that importing
another language's borrow checker is not the default.

### 6.1 Uniform design screen and recommended next direction

Nature of this analysis: everything in this subsection is a qualitative,
paper-level design screen (Appendix A.2 "design screening"). It is not
empirical evidence, not a PASS/FAIL result, not a score, and not a hard-gate
verdict. No candidate has been implemented, lowered to LLVM, or measured. All
Appendix A matrix cells remain `NOT_YET_EVALUATED`. Statements below are
questions to answer and hypotheses to test; nothing here establishes that any
candidate passes or fails HG-1..HG-7, and nothing ranks one candidate above
another.

#### 6.1.1 One screen for every candidate (DS-1..DS-7)

The same seven design-screening questions, DS-1..DS-7 (Appendix A.2), apply
identically to GR, RC, RA, and MVS. No candidate receives a deeper or earlier
treatment than another, and no candidate is pre-narrowed out of the screen.
Each cell below states what the written answer must address, plus the known
design pressure to be tested. It is not an answer.

| Screen | GR — generational references | RC — reference counting | RA — regions/arenas | MVS — mutable value semantics |
|---|---|---|---|---|
| DS-1 `semantic_gate` sole owner; HIR-expressible | Rule that a handle is stale once its slot is reused, and that dereference is checked; needs a handle type and a checked-dereference construct | Rule for when a count is taken or released and what a retained cycle means; release points must be visible in HIR (new nodes versus annotations is a separate HIR-authority question) | Region-lifetime relation (which references may outlive which region) and escape rejection; static, checked, or mixed is open | Copy/move/uniqueness rules and the rule for references to storage |
| DS-2 No mandatory freestanding runtime | Owner-provided slot storage; per-slot generation state and a check at each use | Plain integer counts; likely a per-object header and an owner-provided allocation hook | Bump-style allocation and bulk release over owner-provided backing storage | Plausibly runtime-free; large-value copy strategy is the open cost |
| DS-3 Section 4 floor, every row | Use-after-free by R; aliased mutation needs a separate rule | Use-after-free by construction (R or S); cycles are a leak, not a safety violation, but the rule must be stated | Use-after-free depends entirely on the lifetime relation (S if static, R if checked) | Aliased mutation excluded by construction; use-after-free depends on how references to storage are restricted |
| DS-4 `LayoutEngine` queries | Handle (index + generation) and slot layout | Count header, its alignment, and handle layout | Region descriptor, offset and capacity state, per-allocation alignment | Value size/alignment and copy-size |
| DS-5 Stage B minimal monomorphized subset | Slot-table ownership may imply allocator-API surface (Stages C–D) | Sharing limited to a closed set of built-in types; generalization presses on HG-5 | A static relation may need lifetime parameters on signatures | Large or heap-backed values may imply collection and allocator surface (Stages C–D) |
| DS-6 Nameable stable diagnostic or trap | Stale-handle failure; slot exhaustion | Retain/release imbalance in lowered form; rejected cyclic construction; count overflow | Reference escapes region; allocation in a closed region; capacity exhaustion | Use-after-move; escaping borrowed reference |
| DS-7 First slice (string ownership, allocation policy, array bounds) without Stage C–D features | Generation-checked string handles over fixed slot storage; no pointers | Counted immutable-text handle; one allocation policy; no weak references, cycle collection, or concurrency | One lexically scoped, non-escaping region kind backing string storage; no nesting or region-polymorphic functions | Strings as moved/copied values with explicit non-escaping borrows; no heap collections |

Identities named in DS-6 are not allocated (OD-RFP-1, section 4.1). The
roadmap states the model is Logicodex's own design and that importing another
language's borrow checker is not the default.

#### 6.1.2 Combinations

A combination (for example MVS + RA, GR + RA) is evaluated only when it is
explicitly proposed as one coherent candidate: a single written rule set that
states which construct uses which component and how the components interact.
Such a proposal receives the same DS-1..DS-7 screen as a single-model
candidate, and is then evaluated as one candidate under section 5. No
combination is screened by default, implied by this document, or created by
screening its components. Combination complexity counts against the rubric
(programming-model cost and formalizability).

#### 6.1.3 Recommended next research direction (process recommendation only)

Recommendation (design-only; awaiting owner decision; not an owner
resolution): record the uniform paper screen DS-1..DS-7 for GR, RC, RA, and
MVS, and for any explicitly proposed combination (6.1.2), in a docs-only
appendix PR, then return the results to the owner. This recommends a process
step. It selects no candidate, ranks none, and does not resolve OD-MEM-1.

Paper-screen outputs per candidate: a written rule set against
`semantic_gate`, a HIR expression sketch, a `LayoutEngine` query list, a
section 4 floor analysis, and a diagnostic identity candidate list. These
produce DS-1..DS-7 answers only, never PASS/FAIL or scores.

Prototype narrowing is a later owner decision (OD-MEM-6). Whether any
candidate proceeds to a prototype phase, and which, is decided by the owner
after the screen is complete for all candidates; this RFC takes no position.
Any code, LLVM lowering, benchmark (A.4), or size measurement (A.5) is
implementation, requires separate owner authorization, and may not land under
this RFC (section 5.4). A prototype that is authorized must not land in
production paths and must be discarded or re-authorized as a bounded PR under
section 11.

#### 6.1.4 Provisional first-slice size budget (planning parameter, not an owner decision)

The section 5.2 "Implementation size" row and the A.5 protocol need a budget B
(changed files and changed lines, excluding tests and documentation). B is not
set. It must be set by the owner under OD-MEM-5 before any implementation.

For planning only, a small number of changed source files and a few hundred
changed source lines for the string-ownership, allocation-policy, and
array-bounds slice is an order-of-magnitude placeholder. This placeholder is
not approved, is not B, creates no threshold that any candidate must meet, and
is replaced by the owner-set value. OD-MEM-5 stays unresolved and blocking.

#### 6.1.5 Status of the owner decisions after this subsection

Historical (as of the design approval). The current status of every OD-MEM item
is the table in section 10.

- OD-MEM-1 (selection): unresolved; no selection.
- OD-RFP-1 / OD-MEM-4 (runtime failure policy, section 4.1): unresolved,
  BLOCKING. Section 4.1 is a design recommendation only.
- OD-MEM-5 (size budget): unresolved, BLOCKING. 6.1.4 is a planning parameter
  only.
- OD-MEM-6 (prototype narrowing): unresolved; deferred until the screen exists.
- The recommended next direction (6.1.3) is not an owner resolution of any
  OD-MEM item.

## 7. Non-goals

- Selecting or implementing a model in this change.
- A garbage collector or mandatory runtime in the freestanding profile.
- Concurrency, data-race freedom, or threads.
- Pointers, FFI ownership rules, allocator APIs, heap collections (Stages C–D).
- Trait/generics system beyond the Stage B minimal subset.
- Changing unsafe/FFI boundary rules or any `FutureReserved` surface.
- Any assurance claim; section 10 and the assurance RFC govern claims.

## 8. Rejected alternatives (for this document)

| Alternative | Reason rejected |
|---|---|
| Select a model now in this RFC | Roadmap requires evaluation before selection; owner decision is pending |
| Defer the memory model past Stage B | Roadmap places the RFC in Stage B because string ownership and bounds need it |
| Adopt a borrow checker by default | Roadmap states it is not the default; allowed only if scored and selected |
| Whole-language memory-safety proof | Roadmap records this as replaced by RFC plus V5 core proof |
| Per-profile different semantics | Violates "one language, one meaning"; profiles may differ in checks only where section 4 permits |

## 9. Dependencies

- Upstream: Stage A closed ([`current-authority.md`](current-authority.md),
  `../governance/cpb2s-stage-a-closure.json`); Stage B transition record
  `../governance/stage-b-transition-authorization.json` (planning and
  bounded-PR implementation permitted; this RFC is planning only).
- Peer: [`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md) (text ownership
  must be expressible in any selected model),
  [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md)
  (stable identities for memory diagnostics),
  [`assurance-v1-v2-design.md`](assurance-v1-v2-design.md) (fuzz targets
  covering bounds and ownership paths).
- Context: [`rfc-f64-typed-input-foundation.md`](rfc-f64-typed-input-foundation.md)
  (existing, unmodified; no dependency on this RFC).

## 10. Owner decisions (closed for Stage B)

All OD-MEM items are decided. The original "default if undecided" column of the
design-stage table is replaced by the recorded decision.

| ID | Decision | Resolution | Record |
|---|---|---|---|
| OD-MEM-1 | Model selection | **Decided (D10):** M13 core (MVS + Affine + passing modes) with M00 fixed-capacity inline storage is the Stage B memory model | `stage-b-memory-owner-selection-m13-m00.json`; D10 in `stage-b-decisions-final.json` |
| OD-MEM-2 | Rubric weights and anchors | **Decided (D11):** rubric not used for the Stage B selection; kept for Stage C–D extensions | D11 |
| OD-MEM-3 | Profile labels and guarantee floor | **Decided (D11):** labels *freestanding*, *hosted core*, *opt-in runtime*; floor of section 4 confirmed; target table is plan section 5.1 | D11 |
| OD-MEM-4 (= OD-RFP-1 = OD-TEXT-2) | Runtime failure policy `INV-RFP-1` | **Decided (D1)**, see section 4.1 | `stage-b-memory-owner-decisions-d1-d3.json` |
| OD-MEM-5 | First-slice size budget B | **Decided (D3):** B = 8 source files / 600 lines; q = max(files/8, lines/600); score input only | `stage-b-memory-owner-decisions-d1-d3.json` |
| OD-MEM-6 | Prototype narrowing | **Decided (D11):** narrowed to M13 + M00; M14, M15 and regions go to the plan's future register (section 10, FUT-01..FUT-03) | D11 |

Related: D5–D9 (ownership classes, affine engine, passing modes, owned
`STR[N]`, regions deferred) are in
`stage-b-memory-owner-decisions-d5-d9.json`; D12–D19 are in
`stage-b-decisions-final.json`.

## 11. Implementation-entry gates

Status: gates 1–5 below were satisfied for the Stage B slice by the owner
records listed in section 10, the plan (`stage-b-master-decisions-and-pr-plan.md`
section 12) and `current-authority.md`. The M13 implementation PRs #143–#150 are
already merged. The text below is the original gate list; the candidate-
selection predicates are amended for Stage B by D10 (see "Amendment D10").

These are later gates, not design-acceptance conditions. All must hold before
any memory-related source change:

1. Owner design approval of this RFC recorded in an owner-controlled record.
2. OD-MEM-1 through OD-MEM-5 decided and recorded (including the blocking
   OD-MEM-4 = OD-RFP-1 and OD-MEM-5); OD-MEM-6 decided if a prototype phase is
   used.
3. Candidate-selection predicates hold (all of CS-1..CS-4 below).
4. `current-authority.md` names the implementing work and the RFC is approved
   (roadmap rule 1), via a separate owner-approved change.
5. A bounded implementation PR plan limited to the first slice (string
   ownership, allocation policy, array bounds), with `rfc-approved` labelling
   under [`../governance/architecture-change-control.md`](../governance/architecture-change-control.md).

Candidate-selection predicates (later implementation-entry gates; not required
for design acceptance and not satisfied today):

- CS-1: a completed evidence appendix exists in which the DS-1..DS-7 screen is
  recorded for every candidate in the section 5.0 set (GR, RC, RA, MVS, and any
  explicitly proposed combination), and every HG-1..HG-7 cell is PASS or FAIL
  backed by recorded evidence for every candidate still in the set, that is,
  every candidate not eliminated by a recorded FAIL or withdrawn by a recorded
  owner decision. No `NOT_YET_EVALUATED` cell remains for a candidate in the
  set. This is the same condition that unblocks ranking (5.0 item 3); it is
  not limited to the candidate that is finally proposed.
- CS-2: benchmark output produced under the A.4 protocol is recorded, after
  that protocol is authorized for execution.
- CS-3: weighted scores per section 5.2 are recorded for every candidate in
  the set, each with its assessor inputs and evidence per sections 5.2 and 5.4
  (no `NOT_YET_EVALUATED` or `DISPUTED` input), with the size-budget protocol
  (A.5) run against the OD-MEM-5 budget; the ranking and tie-break (5.3) follow
  mechanically.
- CS-4: the selected candidate passes all hard gates and the owner records the
  selection (OD-MEM-1).

### Amendment D10 (2026-12-02)

For Stage B, CS-1, CS-2 and CS-3 are **replaced** by evidence set **E-SEL**:

- host research PRs #123–#131 (M14 and M15 identical to M13 on the 11 shared
  scenarios and only add runtime mechanisms; M15 fails freestanding; M14
  retirement exhausts slots);
- native implementation PRs #135–#150;
- the native measurement PR-27 of the plan (M13 vs M00 evidence), still to be
  produced.

**CS-4 stays mandatory:** the selected candidate must pass all hard gates
(HG-1..HG-7) with recorded evidence, and the owner records the selection. The
selection is recorded (D10); HG evidence is completed under plan section 8.1
(MEM-B closure, PR-29), which is not yet recorded. Rationale: a full ranking of
candidates that need capabilities Stage B excludes has no decision value.

## 12. Validation and acceptance predicates

Design acceptance (this docs-only proposal) is true iff all hold:

- P-MEM-1: sections 1–15 and Appendix A are present; Appendix A contains the
  evaluation procedure (A.2, A.4, A.5), the common HG-1..HG-7 matrix covering
  GR, RC, RA, MVS and the permitted combinations (A.3), and the
  missing-evidence ledger (A.6), and section 6.1 (uniform DS-1..DS-7 screen of
  GR, RC, RA, and MVS, and recommended next direction) is present.
- P-MEM-8: section 6.1.1 applies DS-1..DS-7 identically to GR, RC, RA, and MVS,
  with no candidate treated first or in greater depth; section 6.1.2 states
  that combinations are evaluated only when explicitly proposed; prototype
  narrowing is stated as the later owner decision OD-MEM-6.
- P-MEM-9: section 5.2 gives anchors 0–3 and an assessor input for every
  criterion; sections 5.0, 5.2, 5.4 state that `NOT_YET_EVALUATED` and
  `DISPUTED` block ranking and are not score 0; section 5.3 gives the complete
  tie-break order.
- P-MEM-10: section 4.1 defines `INV-RFP-1` once, marks OD-RFP-1 (= OD-MEM-4)
  as unresolved and blocking, and leaves every profile-table cell undecided.
- P-MEM-2: every cell of the section 4 table is S, R, U, or X (no blanks) and
  no "U" appears for a class marked S/R.
- P-MEM-3: the procedure is reproducible: sections 5 and A.4–A.5 define inputs,
  metrics, and ordering so that two reviewers applying them to the same future
  evidence obtain the same ranking, or the disagreement is recorded as an owner
  decision. No ranking is claimed now.
- P-MEM-4: no repository-absolute path appears; links resolve relative to this
  file.
- P-MEM-5: `git diff --check` clean and no protected path changed.
- P-MEM-6: the document states explicitly that it selects no model, grants no
  implementation authorization, claims no benchmark result, claims no
  candidate viability or implementation readiness (only a decision framework
  and a recommended next research direction), and records OD-MEM-4
  (= OD-RFP-1) and OD-MEM-5 as blocking unresolved decisions.
- P-MEM-7: the Appendix A.7 traceability table covers every HG criterion and
  every evidence status used.

Candidate-selection predicates (CS-1..CS-4, section 11) are not design
acceptance predicates.

Implementation acceptance (later, not authorized here) requires the tests named
in each section 13 row: bounds-violation test per profile, ownership/lifetime
rejection tests per rejected pattern, diagnostics-identity tests, and V1 fuzz
targets over the new paths.

## 13. Design approval vs implementation authorization

- **Design approval** means the owner accepts this RFC's criteria, gates and
  evaluation method. It selects nothing and edits no source.
- **Implementation authorization** is a separate owner act that must (a) follow
  design approval, (b) record model selection, and (c) be reflected in
  `current-authority.md` by a separate change.
- Neither follows from merging this document. It claims no Stage B closure, no
  CPB-2L closure, no release readiness.

## 14. Rollback / abandonment

- If no candidate passes all hard gates, the RFC is marked `ABANDONED_NO_VIABLE_CANDIDATE`
  with the gate evidence; the roadmap placement is unchanged and the owner is
  asked to amend gates or scope (OD-MEM-3).
- If design approval is withdrawn, the document is marked `WITHDRAWN`; no code
  exists to revert, since this RFC lands no source.
- If an implementation slice fails its acceptance tests, the slice is reverted
  in full; the RFC returns to `DRAFT_DESIGN_PROPOSAL` unless the owner decides
  otherwise.

## 15. Traceability

| Requirement (live source) | Where addressed |
|---|---|
| Roadmap Stage B: memory model RFC covering B–D, implemented in B only for string ownership, allocation policy, array bounds | sections 3, 11 |
| Roadmap: evaluate GR, RC, RA, MVS before selecting | sections 5, 6 |
| Roadmap: per-profile static/runtime/unchecked statement | section 4 |
| Roadmap decision 5: designed once in Stage B RFC | section 1 |
| Roadmap section 8: no closure from docs alone | section 13 |
| CPB-2L bootstrap stdlib slice (`current-authority.md`, runway) | section 9, text peer RFC |
| Roadmap V1 harness (Stage B closure) | [`assurance-v1-v2-design.md`](assurance-v1-v2-design.md) |
| Uniform DS-1..DS-7 screen of GR, RC, RA, MVS; combinations only when proposed; prototype narrowing deferred (external review item 1; design-only; no viability, selection, or readiness claim) | sections 5.0, 6.1.1–6.1.3; OD-MEM-6 |
| Deterministic selection: anchors, assessor inputs, disagreement, unknown evidence, tie-break; CS-1 reconciled with four-way screen (external review item 2) | sections 5.0–5.4, 11 (CS-1, CS-3); P-MEM-9 |
| Cross-RFC runtime failure-policy invariant `INV-RFP-1` (external review item 4; owner decision OD-RFP-1 = OD-MEM-4) | section 4.1, 10; referenced from [`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md) 3.8, [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md) 3.11–3.12, [`assurance-v1-v2-design.md`](assurance-v1-v2-design.md) 3.3 |
| Decision classes (design-only recommendation / owner decision / later implementation gate; external review item 7) | sections 5 preamble, 10, 11 |
| Evidence state, procedures, HG matrix, ledger | Appendix A |

## Appendix A. Research status and evidence

Status of this appendix: `RESEARCH_STATUS_RECORD`. It is a design-stage record.
It contains no benchmark result, no PASS/FAIL verdict, and no score. It selects
no model and authorizes no implementation. The section 6.1 comparison is
qualitative design screening only and changes no status in this appendix; the
document claims a decision framework and a recommended next research
direction, not candidate viability, selection, or implementation readiness. The text RFC
([`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md)) remains
ownership-neutral; nothing here pre-commits text ABI or text ownership.

### A.1 Status vocabulary

| Value | Meaning |
|---|---|
| `NOT_YET_EVALUATED` | No live implementation, benchmark, or recorded analysis exists to support a verdict. Not a PASS and not a FAIL. |
| `PENDING_IMPLEMENTATION_AUTHORIZATION` | A protocol is defined but may not be executed until the owner authorizes implementation (section 13). |
| `PASS` / `FAIL` | Permitted only in a later appendix PR with recorded evidence (CS-1). Not used in this document. |

### A.2 Design-screening criteria vs empirical implementation evidence

These are separate classes. Screening criteria are qualitative, answered by
paper analysis, and can only inform the owner; they never produce a gate result
or score. Empirical evidence is measured on an authorized implementation and is
the only basis for a PASS, FAIL, or score.

| ID | Class | Criterion | Maps to | Status |
|---|---|---|---|---|
| DS-1 | Design screening | Can the rule be stated with `semantic_gate` as sole owner and expressed in HIR (written argument)? | HG-1 | `NOT_YET_EVALUATED` |
| DS-2 | Design screening | Does the design avoid a mandatory freestanding runtime (written argument)? | HG-2 | `NOT_YET_EVALUATED` |
| DS-3 | Design screening | Does the paper analysis cover every row of the section 4 floor? | HG-3 | `NOT_YET_EVALUATED` |
| DS-4 | Design screening | Can each handle/header/slot be described as a `LayoutEngine` query? | HG-4 | `NOT_YET_EVALUATED` |
| DS-5 | Design screening | Does it stay within the Stage B minimal monomorphized subset? | HG-5 | `NOT_YET_EVALUATED` |
| DS-6 | Design screening | Does every rejected or failing case have a nameable stable diagnostic or trap? | HG-6 | `NOT_YET_EVALUATED` |
| DS-7 | Design screening | Is a first slice limited to string ownership, allocation policy, array bounds describable without Stage C–D features? | HG-7 | `NOT_YET_EVALUATED` |
| EV-1 | Empirical | LLVM lowering of the slice builds and runs freestanding without a runtime | HG-2 | `NOT_YET_EVALUATED` |
| EV-2 | Empirical | Bounds/ownership tests per profile observe the section 4 floor | HG-3 | `NOT_YET_EVALUATED` |
| EV-3 | Empirical | Layout queries return target-correct sizes through `LayoutEngine` | HG-4 | `NOT_YET_EVALUATED` |
| EV-4 | Empirical | Diagnostics-identity tests show stable identities | HG-6 | `NOT_YET_EVALUATED` |
| EV-5 | Empirical | Freestanding cost measured under A.4 | rubric | `PENDING_IMPLEMENTATION_AUTHORIZATION` |
| EV-6 | Empirical | First-slice size measured under A.5 | rubric | `PENDING_IMPLEMENTATION_AUTHORIZATION` |

### A.3 Common HG-1..HG-7 matrix

Candidates: GR, RC, RA, MVS, and permitted combinations (COMB; for example
MVS + RA, GR + RA, each stated as one coherent rule set per section 6). Every
cell is `NOT_YET_EVALUATED`. The same reason and required future evidence
apply to every candidate in the row.

| Gate | GR | RC | RA | MVS | COMB | Exact reason | Required future evidence |
|---|---|---|---|---|---|---|---|
| HG-1 | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | No candidate rule set has been written against `semantic_gate`/HIR; no implementation exists | Written rule set per candidate and a HIR expression showing no second meaning authority (DS-1) |
| HG-2 | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | No LLVM lowering of any candidate exists; no freestanding build has been attempted | Freestanding LLVM build and run of the slice without a runtime (EV-1) |
| HG-3 | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | No per-profile analysis or tests of the section 4 floor exist; OD-MEM-3 unconfirmed | Floor analysis per row (DS-3) and bounds/ownership tests per profile (EV-2) |
| HG-4 | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | No handle/header/slot layout has been specified or queried | `LayoutEngine` query set per candidate (DS-4) and target-correctness tests (EV-3) |
| HG-5 | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | Dependency on traits/generics has not been analyzed per candidate | Written dependency analysis against the Stage B minimal subset (DS-5) |
| HG-6 | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | OD-MEM-4 = OD-RFP-1 (failure behavior, `INV-RFP-1`) unresolved; no diagnostic identities allocated | OD-RFP-1 decision, diagnostic identity list (DS-6), identity tests (EV-4) |
| HG-7 | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | No first-slice plan exists per candidate; OD-MEM-5 budget unset | First-slice description per candidate (DS-7) and A.5 size result against the OD-MEM-5 budget (EV-6) |

### A.4 Future benchmark protocol (`PENDING_IMPLEMENTATION_AUTHORIZATION`)

No benchmark result is claimed. The protocol may be executed only after the
owner authorizes implementation (section 13). Results feed rubric row
"Freestanding cost" and are recorded as raw output in the appendix PR.

1. Fixed workload: the Stage B exit-proof program named by
   [`master-roadmap.md`](master-roadmap.md), restricted to string ownership,
   allocation policy, and array bounds, identical across candidates.
2. Pinned environment recorded with results: compiler revision, LLVM version,
   target triple, optimization level, host description. Same pins for every
   candidate.
3. Metrics per candidate: code bytes, static data bytes, per-allocation header
   bytes, runtime state bytes, and instructions per bounds or ownership check.
4. Repetition: 30 runs per metric where timing is measured; report minimum,
   median, maximum. Size metrics are deterministic and run once, verified by a
   second build.
5. Reproducibility: the exact command lines and raw output are committed with
   the results; a second reviewer re-running them under the recorded pins
   obtains identical size metrics.
6. Anchoring: metrics are mapped to the section 5.2 anchors only with the
   fixed anchor columns and assessor inputs (no interpolation).

### A.5 Future first-slice size-budget protocol (`PENDING_IMPLEMENTATION_AUTHORIZATION`)

Cannot yield a verdict until OD-MEM-5 sets the budget. No size result is
claimed.

1. The owner records budget B (changed files and changed lines) under OD-MEM-5.
2. For each candidate, the bounded implementation PR plan (section 11 item 5)
   is measured as changed files and lines via `git diff --numstat` of the
   prototype-free plan or authorized slice.
3. The ratio q = measured / B is recorded with the measured values and mapped
   to the section 5.2 anchors (q ≤ 1 scores 3; 1 < q ≤ 1.5 scores 2;
   1.5 < q ≤ 2 scores 1; q > 2 scores 0). Until B is set the input is
   `NOT_YET_EVALUATED`, not 0.
4. The measurement excludes tests and documentation, which are reported
   separately.

### A.6 Missing-evidence ledger

| Item | Status | Blocking | Needed to close |
|---|---|---|---|
| Candidate rule sets (DS-1..DS-7), uniform for GR, RC, RA, MVS and any proposed combination | `NOT_YET_EVALUATED` | CS-1; ranking | Written analysis per candidate in an appendix PR |
| LLVM freestanding builds (EV-1) | `NOT_YET_EVALUATED` | CS-1 | Implementation authorization, then builds |
| Profile floor tests (EV-2) | `NOT_YET_EVALUATED` | CS-1 | Implementation authorization, then tests |
| Layout queries (EV-3) | `NOT_YET_EVALUATED` | CS-1 | `LayoutEngine` specification per candidate |
| Diagnostic identities (EV-4) | `NOT_YET_EVALUATED` | CS-1 | OD-MEM-4 and catalog allocation |
| Benchmark results (EV-5) | `PENDING_IMPLEMENTATION_AUTHORIZATION` | CS-2 | Implementation authorization, then A.4 |
| Size results (EV-6) | `PENDING_IMPLEMENTATION_AUTHORIZATION` | CS-3 | OD-MEM-5 budget and implementation authorization |
| OD-MEM-4 (= OD-RFP-1) | Unresolved, blocking | HG-6, CS-1 | Owner decision |
| OD-MEM-5 | Unresolved, blocking | CS-3 | Owner decision |
| OD-MEM-1 selection | Not selected | CS-4 | Owner decision after CS-1..CS-3 |
| OD-MEM-6 prototype narrowing | Unresolved; deferred | none for design acceptance | Owner decision after the uniform screen is recorded |

### A.7 Traceability: criteria and evidence status

| Criterion | Statement location | Screening ID | Empirical ID | Matrix status (GR, RC, RA, MVS, COMB) | Ledger row |
|---|---|---|---|---|---|
| HG-1 | section 5.1 | DS-1 | none (design-level) | all `NOT_YET_EVALUATED` | Candidate rule sets |
| HG-2 | section 5.1 | DS-2 | EV-1 | all `NOT_YET_EVALUATED` | LLVM freestanding builds |
| HG-3 | sections 4, 5.1 | DS-3 | EV-2 | all `NOT_YET_EVALUATED` | Profile floor tests |
| HG-4 | section 5.1 | DS-4 | EV-3 | all `NOT_YET_EVALUATED` | Layout queries |
| HG-5 | section 5.1 | DS-5 | none (design-level) | all `NOT_YET_EVALUATED` | Candidate rule sets |
| HG-6 | section 5.1 | DS-6 | EV-4 | all `NOT_YET_EVALUATED` | Diagnostic identities; OD-MEM-4 (= OD-RFP-1) |
| HG-7 | section 5.1 | DS-7 | EV-6 | all `NOT_YET_EVALUATED` | Size results; OD-MEM-5 |
| Section 6.1 uniform screen (qualitative; not evidence) | section 6.1 | DS-1..DS-7 (informs only) | none | unchanged: all `NOT_YET_EVALUATED` | Candidate rule sets; OD-MEM-4; OD-MEM-5 |
| Evidence status `NOT_YET_EVALUATED` | A.1 | n/a | n/a | used in A.2, A.3, A.6 | A.6 |
| Evidence status `PENDING_IMPLEMENTATION_AUTHORIZATION` | A.1 | n/a | EV-5, EV-6 | used in A.4, A.5, A.6 | Benchmark, size results |
| Evidence status `PASS` / `FAIL` | A.1 | n/a | n/a | unused in this document | none (CS-1) |
