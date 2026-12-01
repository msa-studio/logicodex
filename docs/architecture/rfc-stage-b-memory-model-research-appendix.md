# Stage B Memory-Model Research Appendix — Hybrid and Optional Candidates

**Status:** `RESEARCH_STATUS_RECORD`
**Decision:** no model selected; no candidate scored; no implementation authorized
**Owner direction:** evaluate candidates against intended Stage B objectives, while keeping the candidate set open to coherent hybrids, new suggestions, and optional models.
**Base:** `7ebe5256112bdebc4deef861194b0ca02eeac9af`

## 1. Research boundary

This appendix is a paper-level research record. It does not convert a design hypothesis into a hard-gate result, score, benchmark, viability claim, or implementation authorization. Every candidate remains `NOT_YET_EVALUATED` until a complete DS-1..DS-7 and HG-1..HG-7 record exists under `rfc-stage-b-memory-model.md`.

The Stage B objectives remain:

- one semantic rule owner (`semantic_gate`) and canonical HIR execution;
- LLVM as the sole production backend;
- no mandatory runtime in the freestanding profile;
- section-4 per-profile guarantee floor, with no silent continuation for checked failures;
- target-sensitive layout through `LayoutEngine`;
- a bounded first slice covering string ownership, allocation policy, and array bounds;
- no premature commitment to Stages C–D features.

## 2. Research findings and candidate suggestions

### H-1 — Mutable Value Semantics + Regions/Arenas (`MVS+RA`)

**Hypothesis:** use value independence for safe mutable state while using explicit, lexically bounded regions for bulk allocation and first-slice storage. This directly targets aliased-mutation safety and freestanding allocation cost, but requires a precise rule for references into regions and for values that outlive a region.

**Why it is a plausible hybrid:** mutable value semantics is designed to preserve value independence while permitting in-place mutation; region systems provide bulk allocation/deallocation. The Verona reference-capability work is a relevant external design precedent for region isolation, localized memory-management strategies, and controlled movement between regions. This is precedent, not proof for Logicodex.

**Stage B questions:**

- Can the combined rules remain expressible in the minimal HIR without a general borrow checker?
- Can string values and region-backed strings avoid hidden text-ABI commitments?
- Can array bounds checks and region escape rejection use stable diagnostics under `INV-RFP-1`?
- What is the first-slice cost of explicit region ownership versus copying values?

**Initial risk:** interaction complexity may score poorly on programming-model cost/formalizability even if the safety floor is attractive.

### H-2 — Generational Handles + Regions (`GR+RA`)

**Hypothesis:** use generation-checked handles for individual storage safety and regions for bounded bulk allocation. A handle carries an index/generation pair; region teardown invalidates the generation domain. This may offer deterministic stale-handle rejection without a tracing runtime.

**Stage B questions:**

- Can region teardown and generation invalidation be represented as one HIR-owned rule rather than a runtime-only convention?
- What metadata is required per slot and per region, and can `LayoutEngine` express it without target-specific leakage?
- Can the first string slice avoid pointer exposure and keep allocation policy explicit?
- Does the combined model introduce enough annotations or checks to fail the programming-model-cost rubric?

**Initial risk:** the interaction between region lifetime and per-handle generations may create a second hidden ownership authority unless the invalidation rule is explicit and semantic-gate-owned.

### H-3 — Reference Counting + Region/Pool Fast Path (`RC+RA`)

**Hypothesis:** use reference counting for shared ownership where needed, with region/pool allocation for short-lived or structurally bounded objects. The region path must not bypass the RC ownership rules for values that escape the region.

**Stage B questions:**

- Can cycle behavior be stated without adding a tracing collector or mandatory runtime?
- Which counter overflow, retain/release imbalance, and region-escape cases are statically rejected versus runtime-checked?
- Can immutable strings use a restricted counted handle while keeping array bounds independent?
- Is the combined header/state cost compatible with freestanding objectives?

**Initial risk:** cycle handling and deterministic failure behavior may make this unsuitable for the first slice unless the safe subset forbids cycles explicitly.

### H-4 — Capability/Region Ownership Subset (`CAP+RA`)

**Hypothesis:** investigate a small ownership-capability subset that controls aliasing and region movement without importing a full borrow-checker model. Reference capabilities and region isolation are established research directions, but Logicodex must define its own minimal semantics and avoid accidental trait/generic expansion.

**Stage B questions:**

- Can the subset be expressed with monomorphized Stage B constructs and no general lifetime-parameter system?
- Can capability transitions be made visible in HIR and diagnostics?
- Does the subset preserve freestanding compilation and `LayoutEngine` ownership?
- Is this a genuinely new candidate or merely an alternate presentation of `MVS+RA`? The research record must decide this before duplicate scoring.

**Initial risk:** semantic surface may become a borrow checker by another name, conflicting with the roadmap default and HG-5.

### H-5 — Region + Explicit Short-Term/Refreshable Storage (`RA+STM`)

**Hypothesis:** consider explicit expiration/refresh semantics only as an optional profile or future alternative for bounded temporary data, never as the default safe-memory model. Research on short-term memory describes hybrid persistent/expiring storage, but also documents safety trade-offs; therefore it cannot be admitted as a Stage B safety candidate without a strict proof that expired references fail closed.

**Initial disposition:** `OPTIONAL_RESEARCH_ONLY`, not a current selection candidate. It may be reconsidered only if its safety contract meets the section-4 floor and its failure behavior is deterministic.

### H-6 — Cross-Component Tracing + Ownership Boundary (`TRACE+OWNERSHIP`)

**Hypothesis:** a future hybrid could pair a statically constrained language-managed core with tracing only at an explicitly isolated component boundary. Cross-component tracing research shows that tracing can address cycles and premature reclamation across ownership systems, but this is likely outside the Stage B freestanding/no-mandatory-runtime slice.

**Initial disposition:** `FUTURE_OPTIONAL`, not a Stage B first-slice candidate. It is retained as a research suggestion so the open candidate policy does not accidentally exclude a useful later boundary model.

### H-7 — Hybrid Arena Allocation as an Allocation Policy, Not a Semantic Model

Hybrid arena allocation can reduce lock contention and fragmentation in systems with multiple allocation contexts, but it is an allocator policy rather than a complete language memory model. It may inform the allocation-policy dimension of a selected candidate, but must not be scored as a standalone replacement for ownership, aliasing, failure, and guarantee rules.

**Initial disposition:** `SUPPORTING_ALLOCATION_RESEARCH`, not a standalone candidate.

## 3. Uniform comparison matrix

All candidates below require the same evidence. The matrix is intentionally not scored.

| Candidate | HIR rule set | Guarantee-floor analysis | LayoutEngine plan | Diagnostic/failure plan | First-slice boundary | Status |
|---|---|---|---|---|---|---|
| GR | required | required | required | required | required | `NOT_YET_EVALUATED` |
| RC | required | required | required | required | required | `NOT_YET_EVALUATED` |
| RA | required | required | required | required | required | `NOT_YET_EVALUATED` |
| MVS | required | required | required | required | required | `NOT_YET_EVALUATED` |
| MVS+RA | required | required | required | required | required | `NOT_YET_EVALUATED` |
| GR+RA | required | required | required | required | required | `NOT_YET_EVALUATED` |
| RC+RA | required | required | required | required | required | `NOT_YET_EVALUATED` |
| CAP+RA | required | required | required | required | required | `NOT_YET_EVALUATED` |
| RA+STM | required | required | required | required | required | `OPTIONAL_RESEARCH_ONLY` |
| TRACE+OWNERSHIP | required | required | required | required | required | `FUTURE_OPTIONAL` |

A combination is not admitted merely because its components exist. It must be written as one coherent rule set and then screened as one candidate, exactly as required by RFC-B-MEM section 6.1.2.

## 4. Research protocol for the next appendix revision

For every baseline and admitted hybrid/new candidate:

1. write one semantic rule set owned by `semantic_gate`;
2. sketch the HIR representation and lowering boundary;
3. map every section-4 memory-error class for all profiles;
4. list every `LayoutEngine` query and target-sensitive field;
5. define stable diagnostics/traps under `INV-RFP-1` without claiming OD-RFP-1 is decided;
6. define string ownership, allocation policy, and array-bounds first slice;
7. record dependencies, rejected constructs, escape/alias rules, and falsification criteria;
8. mark each DS/HG cell `PASS`, `FAIL`, or `NOT_YET_EVALUATED` only when the evidence rule permits it;
9. do not rank until every candidate still in the set has complete evidence and the blocking owner decisions are recorded.

## 5. Current conclusion

The research direction is **open and expanded**, not resolved. The strongest candidates for the next paper-screen pass are `MVS+RA`, `GR+RA`, `RC+RA`, and `CAP+RA`; this is a research queue, not a ranking or recommendation. `RA+STM` and `TRACE+OWNERSHIP` remain optional/future suggestions because their safety/runtime assumptions need a separate fit analysis.

No owner decision is made for OD-MEM-1, OD-MEM-4/OD-RFP-1, OD-MEM-5, or OD-MEM-6. No implementation authorization follows from this appendix.

## 6. Research references

- Mutable Value Semantics, Racordon et al., *Journal of Object Technology* (2022): https://research.google/pubs/mutable-value-semantics/
- Reference Capabilities for Flexible Memory Management: Extended Version, Arvidsson et al. (2023): https://arxiv.org/abs/2309.02983
- Cross-Component Garbage Collection, Degenbaev et al., *PACMPL OOPSLA* (2018): https://research.google/pubs/cross-component-garbage-collection/
- Short-term Memory for Self-collecting Mutators, Aigner et al., ISMM (2011): https://research.google/pubs/short-term-memory-for-self-collecting-mutators/

These references inform hypotheses only. They do not override Logicodex authority documents, RFC-B-MEM gates, owner decisions, or the no-implementation boundary.
