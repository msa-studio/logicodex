# Owner amendment: final Stage B closure applicability

**Decision ID:** `OD-STAGE-B-FINAL-CLOSURE-01`
**Date:** 2026-12-14
**Decision:** Option 3 — Narrow Applicability Amendment
**Scope:** MEM-B, PR-29, PR-30 and CPB-3
**Status:** OWNER-DIRECTED / IN FORCE FOR CLOSURE PREPARATION

> **Supersession note (2026-12-15):** `OD-STAGE-B-TECHNICAL-ACCEPTANCE-RESET-01` (`stage-b-owner-decision-od-stage-b-technical-acceptance-reset-01.md`) supersedes, to the extent stated there, the audit-procedure, toolchain patch-version, applicability rollup and closure-readiness ordering rules around this amendment. The applicability boundary below stays in force as the scope of the current-scope matrix. Nothing in this file is rewritten.

## Controlling direction

Complete Stage B closure without reopening M13/M00 selection or expanding qualification into the future Logicodex ecosystem. The existing qualification pack is accepted as the foundation for final closure preparation.

## Approved applicability boundary

### Execution targets

The mandatory execution boundary is the implemented and supported Linux x86_64 hosted-core and freestanding configurations. Supported compilation-target layout, representation and fail-closed checks remain mandatory. Actual 32-bit and non-host native execution may be deferred where those are not required Stage B capabilities. Deferred targets must not be described as execution-qualified.

### Opt-in runtime

The unimplemented opt-in runtime profile is deferred. The approved 30-cell design floor remains intact. Affected cells must record:

- design guarantee;
- profile-independent evidence, where available;
- implementation applicability;
- `DEFERRED_NOT_IMPLEMENTED` for unavailable runtime-dependent evidence; and
- prerequisites before future profile activation.

No regions, reference counting, generational handles, unwinding, runtime hooks or other deferred mechanisms may be introduced solely for closure.

### NQ boundary

- NQ-01/NQ-02 retain semantic-authority and canonical-HIR evidence.
- NQ-03 qualifies implemented target propagation and static representation evidence; real 32-bit execution is deferred.
- NQ-04 qualifies material checked-layout arithmetic reachable in the implemented compiler; inactive unsupported packed-layout capabilities need not be implemented.
- NQ-05 retains measured LLVM evidence.
- NQ-06 qualifies materially distinct active scalar and aggregate Logicodex ABI paths; Stage C FFI and unsupported ABIs remain out of scope.
- NQ-07 follows the approved A27-3 contract and preserves `OBS-FS-ID-1`.
- NQ-08 retains deterministic failure evidence.
- NQ-09 accepts candidate-bound property, rejection, regression and integrated execution evidence; no whole-language formal proof is required.
- NQ-10 qualifies the authoritative comparison within the mandatory hosted-core/freestanding boundary; non-host execution is deferred.

Every lane must distinguish mandatory evidence, supplementary evidence and deferred evidence. Unexecuted tests are not relabelled as executed PASS evidence.

## Controlled reconciliation scope

This amendment controls the current reconciliation of:

- C0-B-01C disposition and historical 11/12 preservation;
- implementation evidence manifest;
- RFC-B-MEM Appendix A reconciliation;
- common-foundation findings and defect-pin dispositions;
- HG-1 through HG-7;
- the MEM-B closure predicate matrix;
- CPB-3/API-freeze evidence;
- B-Q1 through B-Q5 and Stage B closure predicates; and
- the retained historical `CHANGES_REQUIRED` audit findings.

The received owner directive ended with `including:` without a further enumeration in the message. The paths above are the live affected governance records reconciled by this amendment; no additional requirement is inferred from the truncated enumeration.

## Non-authorizations

This amendment does not authorize production architecture expansion, a second backend, Stage C FFI, Stage D V4 infrastructure, runtime implementation, push, merge, release, or final closure signature. Final owner closure approval remains `PENDING` until the amended predicates, final audit and all required records are complete.
