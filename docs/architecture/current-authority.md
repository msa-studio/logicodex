# Logicodex Current Authority

Status: Active

**LEX-BC closed (2026-12-31):** Stage 3 and LEX-BC are **CLOSED** by owner decision `OD-LEX-BC-CLOSE-01` ([decision](../governance/lex-bc-closure-owner-decision-20261231.md), [final report](../governance/reviews/lex-stage3-final-report.md)). The work before Stage C follows `OD-POST-LEX-PLAN-01` ([decision](../governance/post-lex-bc-plan-owner-decision-20261231.md)). NCL-BC code, Stage C and release remain unauthorized.

## Purpose

This is the single entry point for current Logicodex authority. Agents and
contributors must read this file before using roadmap, lifecycle, governance,
or archived documents. Detailed records remain in their owning documents, but
they do not define a competing work sequence.

## Authority order

When sources disagree, use this order:

1. Live source and executable tests define implemented behavior.
2. This file defines current invariants, debt disposition, and work sequence.
3. `Cargo.toml` defines release version authority; approved governance policy,
   RFCs, and maintainer decisions define change authority.
4. Subordinate architecture and lifecycle records provide scoped evidence.
5. [`master-roadmap.md`](master-roadmap.md) is the sole owner-approved
   long-term roadmap: it defines direction and stage placement (Stages A–H),
   not an alternative current sequence. Detailed CPB and blocker records keep
   subordinate technical requirements; `ROADMAP_v2.md` is a historical phase
   baseline kept for provenance only.
6. Archived or versioned historical zones preserve provenance only.

A lower item may not override a higher item. If live behavior conflicts with
this record, stop, report the drift, and reconcile both in one scoped change.

## Long-term direction

[`master-roadmap.md`](master-roadmap.md) is the only document that defines
Logicodex long-term direction and stage placement. Placement in that roadmap is
not authorization: a stage starts only when this file names it and its RFC is
approved, and a stage closes only under the roadmap's milestone-closure rules
with owner authorization recorded here and in `CHANGELOG.md`. The adoption
traceability record is
[`master-roadmap-adoption-report.md`](master-roadmap-adoption-report.md).

## Change-size and architecture boundary

- Any pull request above 500 changed lines carries `size-exception`.
- Documentation updates have no upper line cap. A documentation change above
  500 lines remains allowed with `size-exception` when its scope is cohesive.
- Line count alone does not make a change architectural.
- Architecture-altering work is outside standing authority. It requires
  explicit owner approval and the applicable RFC/governance process.

## Locked current facts

- The canonical compiler path is source -> lexer/parser -> AST -> HIR ->
  `semantic_gate` -> LLVM.
- `semantic_gate` is the sole Meaning Authority. Defensive invocation at the
  codegen boundary does not create a second authority.
- `LayoutEngine` owns target-sensitive layout. AST helpers must not create a
  second layout authority.
- `semantic.rs::Analyzer` is `LegacyReferenceOnly` and has no production role.
- LLVM is the sole production backend until Stage H of
  [`master-roadmap.md`](master-roadmap.md) is separately authorized through an
  approved RFC.
- Community compiler semantics remain separate from future Enterprise assurance
  policy, which may consume but must not redefine meaning.
- Current version claims must resolve from `Cargo.toml`; historical milestone
  labels are provenance, not release authority.
- The active governance label is `phase-1` for the `v0.46.x` stabilization / CPB
  line; the owner-locked sequence below refines work inside that phase.

## SSM-D4 transition gate

SSM-D4 is integrated only on a target branch that contains all of the following:

- active version-reference hygiene and exact historical-zone classifications;
- evidence-reviewed closure of the known lifecycle orphan candidates;
- the legacy AST analyzer locked as `LegacyReferenceOnly`;
- passing version, lifecycle, authority-document, quick, and full-integrity
  validators.

Do not claim SSM-D4 integrated-complete from a local stack or an unmerged pull
request. Once the gate is present on the target branch, CPB work follows the
single sequence below.

## Active owner-locked sequence

Only copy; `verify_authority_docs.py` checks form and authority,
not wording.

1. `SYN-1` | ACTIVE | dictionary safety | `OD-SYNTAX-01`
2. `F-09` | NEXT | diagnostic for a full stack | `OD-AUDIT-20261231-01`
3. `O4` | NEXT | OPT-2, review only | `OD-POST-LEX-PLAN-01`
4. `DIAG-1` | NEXT | one diagnostics PR for the LEX-BC findings | `OD-DGO-BC-SELECT-01`
5. `SYN-2`, `SYN-3` | NEXT | ranges, then words | `OD-SYNTAX-01`
6. `CLI-1` | NEXT | quiet output, timings, profile check | `OD-CLI-01`
7. `C1`, `C2`, `C3`, `C4` | NEXT | compiler interface | `OD-POST-LEX-PLAN-01`
8. `C5` | NEXT | RFC for ARG-1 and IO-1, then STOP | `OD-POST-LEX-PLAN-01`
9. `N0`, `N1` | DOCUMENTS | NCL-BC inventory and RFC, then STOP; may run beside a code card | `OD-POST-LEX-PLAN-01`

Status change: the PR that completes a card removes it from its line and marks
the next authorized card `ACTIVE`; a line with no card left is removed; no
separate status PR. When the next step needs the Owner, the line stays `NEXT`
and the section holds the line `Waiting for the Owner: <reason>`, the only list
without an `ACTIVE` line.

One code card is active at a time. The code of ARG-1, IO-1 and NCL-BC, Stage C and
a release remain unauthorized.

Do not replace this sequence with audit-backlog priority, old sprint order,
issue numbering, or broad type-checker/diagnostics cleanup. A sequence change
requires explicit maintainer approval and an update to this file.

## Closed milestones and decisions in force

Closure authorizes no release, publication or scope expansion; deferred scope
stays deferred. History: [archive](../archive/current-authority-history-20270101.md).

| Item | Record |
|-|-|
| Stage A (CPB-2S) | CLOSED: [record](../governance/cpb2s-stage-a-closure.json); macOS (release-workflow candidate only): [record](../governance/macos-qualification-closure.json) |
| Stage B (MEM-B, CPB-3) | CLOSED, `OD-STAGE-B-FINAL-ACCEPTANCE-01`: [record](../governance/stage-b-memory-track-closure.json). [Plan](../governance/stage-b-master-decisions-and-pr-plan.md) rule 8: push/merge needs owner instruction. LLVM `23.1.x` is accepted; pin `toolchain/llvm.lock.json` ([reset](../governance/stage-b-owner-decision-od-stage-b-technical-acceptance-reset-01.md)) |
| MOD-BC | CLOSED: [record](../governance/stage-bc-modularization-closure.json) |
| LEX-BC | CLOSED, `OD-LEX-BC-CLOSE-01`: [decision](../governance/lex-bc-closure-owner-decision-20261231.md) |
| DGO-BC | CLOSED, `OD-DGO-BC-CLOSE-01`: [decision](../governance/dgo-bc-closure-owner-decision-20270101.md) |
| Stage B decision register | IN FORCE: [register](../governance/stage-b-decisions-final.json); D4 `SUPERSEDED` |
| Diagnostic identity registry | IN FORCE: [registry](../governance/stage-b-diagnostic-identities.json), enforced by `tests/diag_identity_freeze.rs` |
| Naming rule NR-2 | IN FORCE: [NR-2](../governance/naming-rule-nr2-message-catalog.md) |
| Stage B RFCs | [memory](rfc-stage-b-memory-model.md), [text](rfc-core-text-stage-2.md), [diagnostics](diagnostic-message-catalog.md) (subset), [generics](rfc-stage-b-generics.md), [I/O](rfc-stage-b-io.md) (supersedes [old](std-file-io-boundary.md)), [numerics](stage-b-numeric-decisions.md), [F64 input](rfc-f64-typed-input-foundation.md) (only as specified) |

## Residual debt disposition

| Debt | Disposition | Blocking point |
|---|---|---|
| Warning baseline and broad suppression attributes | Reduce through focused, behavior-preserving changes; never broad cleanup | Non-blocking for callable/function closure unless a touched surface adds drift |
| `SemanticError` ownership | Decide in diagnostics-owned work | Before or within `CPB-2 Diagnostic End-to-End` |
| Defensive semantic validation at codegen | Retain as defense in depth until parity evidence supports change | Review after callable and assignment/return semantics stabilize |
| Stale helper naming such as `parse_and_analyze` | Separate behavior-preserving cleanup | Non-blocking |
| `FutureReserved` type-checker, coercion, registry, legacy-type, and backend-contract surfaces | Preserve dormant; activation requires approved task/RFC and integration evidence | Not cleanup debt and not implicitly active |
| Newly discovered orphan candidates | Classify by callers, ownership, and tests before wire/archive/delete decisions | Must be resolved only when discovered and scoped |

Residual debt does not authorize a broad rewrite. A CPB task owns only debt that
blocks its stated semantic contract or is directly touched by its implementation.

## Subordinate evidence records

| Record | Scope |
|---|---|
| [`master-roadmap.md`](master-roadmap.md) | Sole long-term roadmap: direction and stage placement only; not an execution sequence |
| [`master-roadmap-adoption-report.md`](master-roadmap-adoption-report.md) | Adoption traceability, retained requirements, and recorded conflicts; not a roadmap |
| [`../governance/stage-b-master-decisions-and-pr-plan.md`](../governance/stage-b-master-decisions-and-pr-plan.md) | Stage B decision register, PR plan and closure predicates; sequence inside Stage B only, subordinate to this file |
| [`code-lifecycle-inventory.md`](code-lifecycle-inventory.md) | Suppressions, lifecycle status, orphan and legacy evidence |
| [`semantic-lifecycle-status.md`](semantic-lifecycle-status.md) | Meaning Authority and semantic component lifecycle |
| [`version-reference-classification.md`](version-reference-classification.md) | Current, historical, fixture, and archived version references |
| [`cpb-self-hosting-runway.md`](cpb-self-hosting-runway.md) | Detailed CPB capability requirements and entry/exit gates; stage placement comes from the master roadmap |
| [`cpb-next-roadmap-blockers.md`](cpb-next-roadmap-blockers.md) | P0–P2 blocker inventory only; it owns neither execution order nor stage placement |
| [`CONTRACT_EXTENSION_ARCHITECTURE.md`](CONTRACT_EXTENSION_ARCHITECTURE.md) | Contract-extension pattern; its foundation order is historical only |
| [`../governance/architecture-change-control.md`](../governance/architecture-change-control.md) | RFC boundaries, locked invariants, and validation tiers |
| [`../../ROADMAP_v2.md`](../../ROADMAP_v2.md) | Historical phase baseline and maturity history, provenance only |

Archived documents and `.zone-status.md` historical boundaries are never current
compiler authority.

## Update rule

Only this file may contain the heading `Active owner-locked sequence`. Detailed
records may link here but must not copy or reorder that sequence. Every change to
current authority must update affected evidence records and changelog in the same
batch, pass the repository documentation/governance and integrity gates, and
receive normal review. Architecture boundary changes still require the RFC
process defined by active governance.
