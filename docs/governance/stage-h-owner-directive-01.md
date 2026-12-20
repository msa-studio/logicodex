Owner Directive: Stage H Enterprise Engineering

Date: 19 December 2026

1. Roadmap Amendment

The Owner directs that Stage H shall be repositioned as Logicodex Enterprise Engineering — Backend Independence and Measurement Infrastructure, following the successful closure of Stage G.

Stage A through Stage G shall remain the primary development roadmap for the Logicodex Core language and toolchain.

2. Stage H Scope

Retain all existing Stage H capabilities, including:

- LIM-3: Logicodex Bytecode, verifier and virtual machine.
- LIM-4: Independent native backend.
- LLVM as the optimized production backend.

Introduce one additional capability:

LDX Measurement & Evidence Layer (MEL)

MEL shall provide a lean, modular, backend-independent infrastructure for:

- Objective measurement of software and execution parameters.
- Defined measurement methods and parameter specifications.
- Reproducible measurement records and evidence.
- Evidence integrity, traceability and provenance.
- Extensible measurement adapters across supported backends.

MEL shall be strictly limited to measurement and evidence generation. It shall not determine conformity, safety, quality, risk acceptance or certification outcomes.

3. Architectural Invariants

- "semantic_gate" remains the sole Meaning Authority.
- Canonical HIR remains the shared semantic representation.
- Enterprise capabilities shall preserve Core language compatibility.
- No mandatory runtime shall be introduced.
- No changes to existing licensing arrangements are authorized by this amendment.

4. Authorization Boundary

This amendment authorizes roadmap placement only. It does not authorize implementation, architecture selection, procurement or qualification activities.

The existing Stage H entry gate remains unchanged: formal closure of Stage G and approval of a dedicated architecture RFC.

5. Non-Interference Requirements

The agent shall:

- Continue all existing authorized work without interruption, reprioritization or scope expansion.
- Preserve MOD-BC, LEX-BC, NCL-BC and subsequent stage requirements, sequencing and acceptance criteria.
- Introduce no compiler, library, runtime, dependency or test-harness changes under this amendment.
- Update "docs/architecture/master-roadmap.md" and only directly affected governance references, where necessary to prevent contradictions.
- Record this amendment through the existing owner-decision and documentation governance process.
- Incorporate the documentation amendment at the next appropriate integration point without disrupting active work.

The master roadmap shall remain the sole authoritative long-term roadmap.

6. Implementation Disposition

Roadmap placement: Owner-approved.

Implementation: Deferred to Stage H authorization.

Current work: Unchanged.

Enterprise licensing and commercial model: Reserved for a separate Owner decision.
