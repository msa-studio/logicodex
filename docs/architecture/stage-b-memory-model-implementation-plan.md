# Stage B Memory-Model Implementation Planning

**Status:** `OWNER_APPROVED_RESEARCH_AND_SELECTION_PLAN`
**Owner:** `adyabd79`
**Approval date:** 2026-12-01
**Implementation authorization:** `NOT_AUTHORIZED`
**Memory model selection:** `NOT_SELECTED`

## Purpose

This document is the bounded planning artifact required before any Stage B memory-model implementation authorization. It plans research, comparison, selection, and evidence collection; it does not authorize source changes or production implementation.

The selected model must support the intended Stage B objectives and the declared per-profile guarantee floor. The candidate set is deliberately open to coherent hybrid models, newly proposed models, and optional alternatives in addition to the current baseline candidates: generational regions (GR), reference counting (RC), region/arena allocation (RA), and managed value semantics (MVS).

## Planning boundary

In scope:

- define objective-to-model criteria and per-profile guarantee obligations;
- specify candidate rules, ownership, HIR representation, LayoutEngine interaction, diagnostics, dependencies, and first-slice boundaries;
- compare baseline, hybrid, new, and optional candidates using the same screening gates;
- produce a model-selection recommendation with explicit rejected alternatives and evidence gaps;
- produce a bounded implementation plan only after a candidate is selected.

Out of scope until a separate owner authorization is recorded:

- compiler, runtime, allocator, LayoutEngine, or source changes;
- Cargo or test changes;
- release, tag, publication, or Stage B/CPB-2L closure;
- treating a research result as implementation evidence.

## Candidate admission

A candidate may enter the comparison only when the research record defines:

1. ownership and lifetime rules;
2. HIR and lowering representation;
3. profile guarantees and failure behavior;
4. LayoutEngine interaction and ABI implications;
5. diagnostics and source-location behavior;
6. dependencies, migration constraints, and first-slice boundary;
7. measurable risks, unresolved decisions, and falsification criteria.

Hybrid candidates and new suggestions are welcome, but they receive no implicit preference. Every candidate must pass the same `DS-1..DS-7` design screen and `HG-1..HG-7` hybrid/guarantee screen.

## Required planning outputs

Before implementation authorization can be requested, the following must exist and be linked from the governance approval record:

- candidate comparison and objective mapping;
- selected model or explicitly authorized comparison experiment;
- exact implementation scope and file manifest;
- tests, validation gates, and expected evidence;
- rollback/recovery procedure;
- explicit non-claims and release boundary;
- owner approval of the bounded implementation plan.

## Authorization gate

Implementation authorization is a separate decision. It may be recorded only when the owner-approved bounded implementation plan contains all required outputs above and the governance evidence manifest links the plan, the implementation commit(s), and the executed validation evidence. Until then, `implementation_authorized` remains `false` and the evidence manifest must report `NOT_STARTED_NO_AUTHORIZATION`.

## Evidence linkage

- Owner approval and conditions: `docs/governance/stage-b-rfc-design-approval.json`
- Planning artifact: this file
- Implementation evidence manifest: `docs/governance/stage-b-implementation-evidence-manifest.json`
- RFC source: `docs/architecture/rfc-stage-b-memory-model.md`
- Hybrid/new-candidate research appendix: `docs/architecture/rfc-stage-b-memory-model-research-appendix.md`
- Common foundation audit: `docs/architecture/stage-b-memory-common-foundation-audit.md`

This plan is intentionally a planning artifact, not a closure or implementation claim.
