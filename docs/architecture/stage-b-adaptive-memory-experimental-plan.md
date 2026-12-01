# Stage B Adaptive Memory Architecture — Experimental Plan

**Status:** owner-directed research mandate; experiment plan pending final gate approval
**Production implementation:** not authorized
**Prototype policy:** isolated, disposable, evidence-producing prototypes only

## 1. Objective

Research, prototype, and comparatively test the M00–M18+ memory mechanisms against one unified Logicodex semantic contract. The work must identify equivalence classes, eliminate candidates with evidence, expose interaction risks, and produce a bounded recommendation without silently selecting or implementing a production memory model.

The first priority hypotheses are:

- **M13 — MVS+Affine+RA+SCR:** investigate as a lightweight static semantic foundation.
- **M14 — MVS+Affine+RA+GR:** investigate selective dynamic safety through checked handles.
- **M15 — MVS+Affine+RA+Optional RC:** investigate selective shared ownership without universal RC overhead.

These are priority hypotheses only. They are not selected, scored, or authorized for production implementation.

## 1.1 R0 baseline gate

Before prototype work, record the exact repository baseline, branch/PR state, master roadmap hash, current-authority hash, RFC hash, research appendix hash, implementation-plan hash, governance-record hashes, toolchain versions, worktree status, and external-review evidence paths. Reconcile any owner-direction conflict with obsolete documents before proceeding. Do not create a parallel roadmap.

## 2. Experimental lanes

### Lane A — semantic paper screen

For every candidate, record ownership, value independence, aliasing, access, lifetime, safety floor, failure policy, HIR representation, LayoutEngine interaction, dependencies, and first-slice boundary.

### Lane B — disposable semantic prototypes

Prototype only the minimum semantic carrier and verifier needed to test a candidate hypothesis. Prototypes must be isolated from production paths, clearly marked experimental, and removable without production rollback complexity.

### Lane C — comparative compiler/runtime probes

Where a candidate survives Lane A, measure the same workload and environment:

- compiler/build size;
- generated code size;
- static/runtime metadata;
- per-allocation overhead;
- bounds/ownership check count;
- allocation/free operations;
- deterministic failure behavior;
- freestanding boot/run viability;
- hosted and opt-in managed behavior where applicable.

### Lane D — comparative safety tests

Use identical semantic fixtures for:

- safe aliasing and mutable access;
- use-after-free/stale handle;
- double release/free;
- uninitialized reads;
- region escape;
- invalid capability transition;
- array/slice bounds;
- counter overflow/imbalance;
- unsupported mechanism combinations.

A test result is evidence for the candidate prototype only; it is not production readiness.

## 3. Candidate matrix

| ID | Candidate | Prototype priority | Primary hypothesis | First gate |
|---|---|---:|---|---|
| M00 | Static / Fixed Capacity | Control | Establish zero-runtime/static baseline | Baseline control |
| M01 | RA | High | Bulk allocation with explicit region lifetime | Region escape |
| M02 | MVS | High | Value independence reduces shared mutable aliasing | Copy/reference rules |
| M03 | GR | High | Generation checks detect stale references | Handle invalidation |
| M04 | RC | High | Shared ownership with deterministic release | Cycles/overflow |
| M05 | Restricted CAP | Medium | Capability access controls aliasing/movement | HIR capability form |
| M06 | MVS+RA | High | Value safety plus bounded allocation | Interaction coherence |
| M07 | GR+RA | High | Checked handles plus region lifecycle | Invalidation authority |
| M08 | RC+RA | High | Shared ownership plus scoped allocation | Escape/cycle policy |
| M09 | CAP+RA | High | Capability control plus region isolation | Distinctness from MVS+RA |
| M10 | Affine+RA | High | Move semantics without general lifetime system | Move/escape rules |
| M11 | Restricted Linear+RA | Medium | Explicit resource consumption | Linear failure cases |
| M12 | MVS+RA+SCR | Medium | Second-class references constrain escapes | Reference class rules |
| M13 | MVS+Affine+RA+SCR | Medium | Value, move, region, and reference restrictions compose | Surface complexity |
| M14 | MVS+Affine+RA+GR | Medium | Static safety plus checked dynamic handles | Semantic duplication |
| M15 | MVS+Affine+RA+Optional RC | Medium | Selective shared ownership | Ownership mode transitions |
| M16 | RA+STM | Optional | Expiring/refreshable temporary storage | Expired-reference safety |
| M17 | TRACE+OWNERSHIP | Future optional | Isolated tracing at ownership boundary | Runtime/profile fit |
| M18+ | Novel hybrid | Open | Candidate discovered from evidence | Admission rule |

Priority is research order, not ranking.

## 4. Prototype admission gate

A candidate may receive a prototype only when:

- its paper screen is complete enough to define a falsifiable hypothesis;
- its semantic rule owner is `semantic_gate`;
- its prototype scope and disposable location are specified;
- its fixtures and comparison metrics are named;
- its expected failure cases are defined;
- its rollback/removal procedure is written;
- the owner-approved experiment plan records the exact candidate and files.

No prototype may land in production compiler/runtime paths under this plan.

## 5. Comparative testing contract

All candidates must use the same:

- source fixtures and semantic workloads;
- compiler revision and LLVM/toolchain tuple;
- target triples and optimization levels;
- measurement definitions;
- repetition policy;
- failure classification;
- result schema.

Results must distinguish:

- semantic correctness;
- safety guarantee coverage;
- deterministic failure behavior;
- freestanding viability;
- hosted/managed overhead;
- implementation complexity;
- unresolved evidence.

Unknown is not a zero score. A missing measurement remains `NOT_YET_EVALUATED` and blocks ranking where the RFC requires completeness.

## 6. Expected outputs

1. Candidate equivalence/duplication map.
2. Paper-screen matrix for M00–M18+.
3. Prototype manifests and isolated source locations.
4. Shared fixture suite and runner contract.
5. Raw comparative measurements.
6. Safety/failure matrix.
7. Candidate elimination evidence.
8. Recommendation with alternatives, uncertainties, and owner decisions required.
9. Separate owner-approved bounded implementation plan for any production candidate.

## 7. Explicit non-claims

This plan does not claim:

- that Adaptive Memory Architecture is the final architecture;
- that any M00–M18+ candidate is selected or viable;
- that prototypes are production implementations;
- that benchmark evidence exists before experiments run;
- that Stage B or CPB-2L is closed;
- that release or publication is authorized.
