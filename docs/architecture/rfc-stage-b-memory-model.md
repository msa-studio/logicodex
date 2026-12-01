# RFC: Stage B Memory Model

Status: `DRAFT_DESIGN_PROPOSAL` — design only. Owner design approval: not yet
recorded. Implementation authorization: not granted. Model selection: pending
(OD-MEM-1).

Document ID: `RFC-B-MEM`. Gate: Stage B B-01 docs-only RFC gate.

Evidence status: no live implementation or benchmark evidence exists for any
candidate. All empirical evidence is `NOT_YET_EVALUATED` (Appendix A). This
document selects no model, records no scores, and claims no benchmark result.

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
2. Decision procedure (section 5) with hard gates, a fixed-weight rubric, and
   a deterministic tie-break.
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
  (diagnostic or trap) selected by the owner (OD-MEM-4); silent continuation is
  never acceptable.
- Anything the selected model cannot classify S, R, or U with a stated test
  fails closed: the construct is rejected with a structured diagnostic.

## 5. Decision procedure (deterministic criteria)

The procedure is defined here and applied at candidate-selection time to every
candidate in section 6 using evidence recorded in an appendix PR. Same inputs
must produce the same ranking. This document defines the procedure only; it
does not apply it. The current evidence state is the missing-evidence ledger in
Appendix A (all `NOT_YET_EVALUATED`). Design-screening criteria (qualitative,
paper analysis) and empirical implementation evidence (measured) are separate
(Appendix A.2) and must not be conflated: a screening note is never a score.

### 5.1 Hard gates (pass/fail; any FAIL eliminates the candidate)

| ID | Gate |
|---|---|
| HG-1 | Expressible in canonical HIR with `semantic_gate` as the only rule owner; no second meaning authority. |
| HG-2 | Compatible with LLVM as sole production backend without a new backend or mandatory runtime in the freestanding profile. |
| HG-3 | Meets the section 4 guarantee floor for all three profiles. |
| HG-4 | Layout of any handle/header/slot is expressible through `LayoutEngine`. |
| HG-5 | Does not require an RFC-external dependency, trait system, or generics beyond the Stage B minimal monomorphized subset. |
| HG-6 | Every rejected or runtime-failing case maps to a deterministic diagnostic or trap with a stable identity (see [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md)). |
| HG-7 | A first slice exists limited to string ownership, allocation policy and array bounds, with no pre-commitment of Stages C–D features. |

### 5.2 Weighted rubric (candidates passing all gates)

Applicable only at candidate selection, after the Appendix A evidence exists;
not applied by this document.

Each criterion is scored 0–3 by a fixed anchor (below). Weights are fixed by
this RFC and may change only by owner decision (OD-MEM-2).

| Criterion | Weight | 0 | 3 |
|---|---|---|---|
| Safety floor margin (errors prevented beyond floor) | 5 | exactly floor | exceeds floor for ≥2 classes |
| Freestanding cost (code size and runtime state per allocation, estimated from a recorded micro-benchmark) | 4 | needs a runtime | zero runtime, zero per-object header |
| Programming-model cost (annotations a programmer must write in the Stage B exit-proof program) | 4 | >3 kinds of annotation | none |
| Diagnosability (distinct, actionable diagnostics for each rejected pattern) | 3 | generic message only | each pattern has a specific code |
| Formalizability (core calculus fits a small mechanized core, per roadmap V5) | 3 | no | yes, ≤10 rules |
| Forward compatibility with Stages C–D (FFI ownership, allocators) | 3 | blocks it | composes without change |
| Implementation size in the first slice (estimated changed files and lines, recorded) | 2 | >2× budget | within budget |

Score = Σ weight × anchor score. Anchors for intermediate values (1, 2) are
interpolated and recorded with the evidence for each score.

### 5.3 Tie-break (in order)

1. Higher total on the heavier of the two highest-weight criteria
   (safety margin, then freestanding cost).
2. Lower first-slice implementation size.
3. If still tied: no selection; escalate to the owner (OD-MEM-1).

### 5.4 Evidence rule

Scores are valid only when backed by recorded evidence (benchmark output,
prototype-free analysis, or a worked example). A score without evidence is 0.
Where evidence is unavailable, the matrix value is `NOT_YET_EVALUATED`, never
an invented PASS, FAIL, or number. No prototype source may be landed under this
RFC.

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

### 6.1 Design-level candidate comparison and recommended next direction

Nature of this analysis: everything in this subsection is a qualitative,
paper-level design analysis (Appendix A.2 "design screening"). It is not
empirical evidence, not a PASS/FAIL result, not a score, and not a hard-gate
verdict. No candidate has been implemented, lowered to LLVM, or measured. All
Appendix A matrix cells remain `NOT_YET_EVALUATED`. Statements below such as
"likely" or "would need" are hypotheses to be tested, and nothing here
establishes that any candidate passes or fails HG-1..HG-7.

#### 6.1.1 Reference counting (RC)

- `semantic_gate` ownership: `semantic_gate` would own the rule that a value is
  shared, when a count is taken or released, and what a retained cycle means.
  Release points must be deterministic and decided by `semantic_gate`, not by a
  backend or runtime.
- HIR representation: needs explicit retain/release (or equivalent
  ownership-transfer) constructs in HIR so that release points are visible
  before lowering. Whether these are new HIR nodes or annotations on existing
  ones is undecided and is a HIR-authority question for a separate change.
- Freestanding LLVM compatibility: counts are plain integer state, so no
  mandatory runtime is obviously required, but a per-object header and an
  owner-provided allocation hook are likely needed. Freestanding cost is
  unmeasured.
- Guarantee-floor coverage (section 4): use-after-free would plausibly be
  prevented by construction (R or S); double free by absence of user-visible
  free; bounds checks are orthogonal to RC and would need the same inline
  check as every candidate. Cycles are a leak, not a safety violation, but the
  cycle rule must be stated.
- `LayoutEngine` interaction: a count header and its alignment, plus the
  handle layout, would be `LayoutEngine` queries. Target-correctness is
  unverified.
- Dependency constraints: Stage B string ownership could avoid generics and
  traits if sharing is limited to a closed set of built-in types; any
  generalization toward user types would press on HG-5.
- Diagnostics: candidates for stable identities include retain/release
  imbalance in lowered form, rejected cyclic construction (if rejected), and
  count overflow behavior. Identities are not allocated (OD-MEM-4).
- Bounded first-slice scope (hypothesis): string ownership as a counted
  immutable-text handle, allocation through one owner-provided allocation
  policy, and inline array bounds checks. No user-defined shared types, no
  weak references, no cycle collection, no concurrency.

#### 6.1.2 Regions/arenas (RA)

- `semantic_gate` ownership: `semantic_gate` would own the region-lifetime
  relation, that is, which references may outlive which region, and the
  rejection of references that escape. The relation could be static,
  runtime-checked, or a stated mix; that choice is open.
- HIR representation: needs region introduction, allocation-in-region, and
  region-scoped reference types or tags in HIR. This is likely a larger HIR
  surface than RC if the lifetime relation is static.
- Freestanding LLVM compatibility: bulk release and bump-style allocation are
  plausibly runtime-free, with owner-provided backing storage. Freestanding
  cost is unmeasured.
- Guarantee-floor coverage (section 4): use-after-free depends entirely on the
  lifetime relation; with a static relation it could be S, with a checked one
  R. If the relation cannot be stated for the first slice, HG-3 would not be
  met. Bounds checks are orthogonal.
- `LayoutEngine` interaction: region descriptor, current-offset and capacity
  state, and per-allocation alignment would be `LayoutEngine` queries. Target
  correctness is unverified.
- Dependency constraints: a static lifetime relation may pull in lifetime
  parameters on function signatures, which would press on HG-5 and on the
  programming-model-cost criterion. A restricted first-slice relation (for
  example regions that are lexically scoped and non-escaping) may avoid that.
- Diagnostics: candidates include reference-escapes-region, allocation in a
  closed region, and region capacity exhaustion. Identities are not allocated
  (OD-MEM-4).
- Bounded first-slice scope (hypothesis): one lexically scoped, non-escaping
  region kind backing string storage, one allocation policy, and inline array
  bounds checks. No region nesting, no region-polymorphic functions, no
  heap collections.

#### 6.1.3 Generational references (GR) and mutable value semantics (MVS), brief

| Dimension | GR | MVS |
|---|---|---|
| `semantic_gate` ownership | Owns the rule that a handle is invalid after its slot is reused and that dereference is checked | Owns the copy/move/uniqueness rules and the rule for references to storage |
| HIR representation | Handle type plus an explicit checked-dereference construct | Value-copy/move constructs; borrowed-storage references need a stated rule |
| Freestanding LLVM compatibility | Plausible with owner-provided slot storage; per-slot generation state and a check at each use | Plausibly runtime-free; large-value copy strategy is the open cost |
| Guarantee-floor coverage | Use-after-free by R; aliased mutation needs a separate rule | Aliased mutation excluded by construction; use-after-free depends on how references to storage are restricted |
| `LayoutEngine` interaction | Handle (index + generation) and slot layout queries | Value size/alignment and copy-size queries |
| Dependency constraints | Slot-table ownership may imply allocator-API surface (Stages C–D) | Large or heap-backed values may imply collection and allocator surface (Stages C–D) |
| Diagnostics | Stale-handle failure; slot exhaustion | Use-after-move; escaping borrowed reference |
| Bounded first-slice scope | Generation-checked string handles over fixed slot storage; no pointers | Strings as moved/copied values with explicit non-escaping borrows; no heap collections |

GR and MVS are retained as alternatives. Nothing in this subsection ranks
them below RC or RA on evidence; they are deferred from the first probe only to
bound its size (section 6.1.4).

#### 6.1.4 Recommended next research/implementation-entry direction (process recommendation only)

Recommendation (awaiting owner decision; not an owner resolution): before any
production implementation, run a bounded comparative probe of RC versus RA,
with GR and MVS retained as live alternatives, and then return the results to
the owner. This recommends a process step. It does not select RC, RA, or any
model; it does not say RC or RA is more viable than GR or MVS; and it does not
resolve OD-MEM-1.

Why a probe and not selection: this RFC has only paper analysis (section 6.1
preamble). The open questions that decide RC versus RA (release-point
visibility in HIR, region-lifetime relation, freestanding cost) can only be
answered by written rule sets and, later, measurement.

Proposed shape of the probe, in two phases:

1. Paper phase (docs-only, within this RFC's existing authority): for each of
   RC and RA, a written rule set against `semantic_gate`, a HIR expression
   sketch, a `LayoutEngine` query list, a section 4 floor analysis, and a
   diagnostic identity candidate list. This produces design-screening answers
   DS-1..DS-7 only, never PASS/FAIL or scores.
2. Prototype phase (requires separate owner authorization): any code,
   LLVM lowering, benchmark (A.4), or size measurement (A.5) is
   implementation and is not authorized here. Section 5.4 still prohibits
   landing prototype source under this RFC. The probe must not land in
   production paths and must be discarded or re-authorized as a bounded PR
   under section 11.

Probe exit: the owner receives the paper-phase results (and, if separately
authorized, the prototype-phase results) and decides whether to select, extend
the probe to GR/MVS, amend gates (OD-MEM-3), or abandon (section 14).

#### 6.1.5 Provisional first-slice size budget (planning parameter, not an owner decision)

The section 5.2 "Implementation size" row and the A.5 protocol need a budget B
(changed files and changed lines, excluding tests and documentation). B is not
set. It must be set by the owner under OD-MEM-5 before any implementation.

For planning only, the probe design in 6.1.4 may assume an order-of-magnitude
placeholder of a small number of changed source files and a few hundred changed
source lines for the string-ownership, allocation-policy, and array-bounds
slice. This placeholder is not approved, is not B, creates no threshold that
any candidate must meet, and is replaced by the owner-set value. OD-MEM-5 stays
unresolved and blocking.

#### 6.1.6 Proposed deterministic failure-policy shape (recommendation for owner decision)

This is a recommendation awaiting owner decision. It does not resolve OD-MEM-4,
and HG-6 stays unsatisfied until the owner decides.

Proposed shape, for the owner to accept, amend, or reject:

- Fail closed: any construct the selected model cannot classify S, R, or U with
  a stated test is rejected at compile time.
- Stable diagnostic identity: every compile-time rejection and every runtime
  failure has a stable identity allocated in
  [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md); the
  identity does not depend on candidate, profile, or optimization level.
- No silent acceptance: no failed check may continue execution, wrap, clamp,
  or fall back to undefined behavior in safe code.
- Runtime failures use one defined deterministic behavior per profile (the
  diagnostic-versus-trap choice is exactly what OD-MEM-4 asks the owner to
  select, and is not made here).

#### 6.1.7 Status of the owner decisions after this subsection

- OD-MEM-1 (selection): unresolved; no selection.
- OD-MEM-4 (failure behavior): unresolved, BLOCKING. 6.1.6 is a recommendation
  only.
- OD-MEM-5 (size budget): unresolved, BLOCKING. 6.1.5 is a planning parameter
  only.
- The "recommended next direction" (6.1.4) is not an owner resolution of any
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

## 10. Open owner decisions

| ID | Decision | Default if undecided |
|---|---|---|
| OD-MEM-1 | Model selection (GR, RC, RA, MVS, or a stated combination) | No selection; no implementation |
| OD-MEM-2 | Approve or amend rubric weights and anchors | Weights as in 5.2 apply to evaluation only |
| OD-MEM-3 | Confirm profile names/labels and the guarantee floor in section 4 | Floor applies as a design requirement only |
| OD-MEM-4 | Deterministic runtime-check failure behavior (diagnostic vs trap) | Not selected; HG-6 not satisfiable until decided. **BLOCKING, UNRESOLVED** |
| OD-MEM-5 | First-slice size budget used by rubric row "Implementation size" | Not set; row scores 0; size protocol (A.5) cannot yield a verdict. **BLOCKING, UNRESOLVED** |

OD-MEM-4 and OD-MEM-5 are blocking unresolved owner decisions. They block
candidate selection and implementation entry (section 11), not design
acceptance of this docs-only proposal. The recommendations in sections 6.1.4
through 6.1.6 do not resolve any item in this table.

## 11. Implementation-entry gates

These are later gates, not design-acceptance conditions. All must hold before
any memory-related source change:

1. Owner design approval of this RFC recorded in an owner-controlled record.
2. OD-MEM-1 through OD-MEM-5 decided and recorded (including the blocking
   OD-MEM-4 and OD-MEM-5).
3. Candidate-selection predicates hold (all of CS-1..CS-4 below).
4. `current-authority.md` names the implementing work and the RFC is approved
   (roadmap rule 1), via a separate owner-approved change.
5. A bounded implementation PR plan limited to the first slice (string
   ownership, allocation policy, array bounds), with `rfc-approved` labelling
   under [`../governance/architecture-change-control.md`](../governance/architecture-change-control.md).

Candidate-selection predicates (later implementation-entry gates; not required
for design acceptance and not satisfied today):

- CS-1: a completed evidence appendix exists in which every HG-1..HG-7 cell for
  every candidate is PASS or FAIL backed by recorded evidence (no
  `NOT_YET_EVALUATED` remains for a candidate proposed for selection).
- CS-2: benchmark output produced under the A.4 protocol is recorded, after
  that protocol is authorized for execution.
- CS-3: weighted scores per section 5.2 are recorded with evidence per
  section 5.4, with the size-budget protocol (A.5) run against the OD-MEM-5
  budget.
- CS-4: the selected candidate passes all hard gates and the owner records the
  selection (OD-MEM-1).

## 12. Validation and acceptance predicates

Design acceptance (this docs-only proposal) is true iff all hold:

- P-MEM-1: sections 1–15 and Appendix A are present; Appendix A contains the
  evaluation procedure (A.2, A.4, A.5), the common HG-1..HG-7 matrix covering
  GR, RC, RA, MVS and the permitted combinations (A.3), and the
  missing-evidence ledger (A.6), and section 6.1 (qualitative comparison and
  recommended next direction) is present.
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
  and a recommended next research direction), and records OD-MEM-4 and
  OD-MEM-5 as blocking unresolved decisions.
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
| Qualitative candidate comparison and recommended next research direction (decision framework only; no viability, selection, or readiness claim) | section 6.1 |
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
| HG-6 | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | NOT_YET_EVALUATED | OD-MEM-4 (failure behavior) unresolved; no diagnostic identities allocated | OD-MEM-4 decision, diagnostic identity list (DS-6), identity tests (EV-4) |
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
   recorded interpolation for scores 1 and 2.

### A.5 Future first-slice size-budget protocol (`PENDING_IMPLEMENTATION_AUTHORIZATION`)

Cannot yield a verdict until OD-MEM-5 sets the budget. No size result is
claimed.

1. The owner records budget B (changed files and changed lines) under OD-MEM-5.
2. For each candidate, the bounded implementation PR plan (section 11 item 5)
   is measured as changed files and lines via `git diff --numstat` of the
   prototype-free plan or authorized slice.
3. Within B scores 3; more than 2×B scores 0; between is interpolated and
   recorded with the measured values (section 5.2).
4. The measurement excludes tests and documentation, which are reported
   separately.

### A.6 Missing-evidence ledger

| Item | Status | Blocking | Needed to close |
|---|---|---|---|
| Candidate rule sets (DS-1..DS-7) | `NOT_YET_EVALUATED` | CS-1 | Written analysis per candidate in an appendix PR |
| LLVM freestanding builds (EV-1) | `NOT_YET_EVALUATED` | CS-1 | Implementation authorization, then builds |
| Profile floor tests (EV-2) | `NOT_YET_EVALUATED` | CS-1 | Implementation authorization, then tests |
| Layout queries (EV-3) | `NOT_YET_EVALUATED` | CS-1 | `LayoutEngine` specification per candidate |
| Diagnostic identities (EV-4) | `NOT_YET_EVALUATED` | CS-1 | OD-MEM-4 and catalog allocation |
| Benchmark results (EV-5) | `PENDING_IMPLEMENTATION_AUTHORIZATION` | CS-2 | Implementation authorization, then A.4 |
| Size results (EV-6) | `PENDING_IMPLEMENTATION_AUTHORIZATION` | CS-3 | OD-MEM-5 budget and implementation authorization |
| OD-MEM-4 | Unresolved, blocking | HG-6, CS-1 | Owner decision |
| OD-MEM-5 | Unresolved, blocking | CS-3 | Owner decision |
| OD-MEM-1 selection | Not selected | CS-4 | Owner decision after CS-1..CS-3 |

### A.7 Traceability: criteria and evidence status

| Criterion | Statement location | Screening ID | Empirical ID | Matrix status (GR, RC, RA, MVS, COMB) | Ledger row |
|---|---|---|---|---|---|
| HG-1 | section 5.1 | DS-1 | none (design-level) | all `NOT_YET_EVALUATED` | Candidate rule sets |
| HG-2 | section 5.1 | DS-2 | EV-1 | all `NOT_YET_EVALUATED` | LLVM freestanding builds |
| HG-3 | sections 4, 5.1 | DS-3 | EV-2 | all `NOT_YET_EVALUATED` | Profile floor tests |
| HG-4 | section 5.1 | DS-4 | EV-3 | all `NOT_YET_EVALUATED` | Layout queries |
| HG-5 | section 5.1 | DS-5 | none (design-level) | all `NOT_YET_EVALUATED` | Candidate rule sets |
| HG-6 | section 5.1 | DS-6 | EV-4 | all `NOT_YET_EVALUATED` | Diagnostic identities; OD-MEM-4 |
| HG-7 | section 5.1 | DS-7 | EV-6 | all `NOT_YET_EVALUATED` | Size results; OD-MEM-5 |
| Section 6.1 comparison (qualitative; not evidence) | section 6.1 | DS-1..DS-7 (informs only) | none | unchanged: all `NOT_YET_EVALUATED` | Candidate rule sets; OD-MEM-4; OD-MEM-5 |
| Evidence status `NOT_YET_EVALUATED` | A.1 | n/a | n/a | used in A.2, A.3, A.6 | A.6 |
| Evidence status `PENDING_IMPLEMENTATION_AUTHORIZATION` | A.1 | n/a | EV-5, EV-6 | used in A.4, A.5, A.6 | Benchmark, size results |
| Evidence status `PASS` / `FAIL` | A.1 | n/a | n/a | unused in this document | none (CS-1) |
