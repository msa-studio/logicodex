## Current Stage B closure status (2026-12-16)

MEM-B, CPB-3 and Stage B are **CLOSED** for the owner-approved Linux x86_64 hosted-core/freestanding boundary. HambaAdy D19 recorded TA-01 through TA-06 SATISFIED, MEM-B/CPB-3/Stage B Technical PASS and zero open technical findings. Owner decision `OD-STAGE-B-FINAL-ACCEPTANCE-01` accepted the audit and authorized formal closure. Canonical records: `docs/governance/stage-b-memory-track-closure.json`, `docs/governance/stage-b-pr30-evidence-package-20261214.json`, and `docs/governance/stage-b-d19-final-audit-20261216/`. PR-29 precedes PR-30; MOD-BC is the next milestone after post-merge verification.

**LEX-BC placement status (2026-12-17):** LEX-BC and NCL-BC are placed in `master-roadmap.md` after MOD-BC and before Stage C.

**MOD-BC closed (2026-12-22):** MOD-BC is closed by `docs/governance/stage-bc-modularization-closure.json`.

# Logicodex Current Authority

Status: Active

**LEX-BC status (2026-12-31):** Stage 2 is **CLOSED** by owner decision `OD-LEX-BC-STAGE3-01` on the accepted Stage 2 report. Stage 3 is **ACTIVE** for P0-4 under that decision, and P0-5 is **ACTIVE** under `OD-LEX-BC-P05-01`, currently at card V6 (V6a, the exit workloads, is merged; V6b, the tools and the [Stage 3 final report](../governance/reviews/lex-stage3-final-report.md), is implemented in this candidate and awaits Owner review). Query work, NCL-BC, Stage C and release remain unauthorized. LEX-BC is not closed.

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

1. `LEX-BC Stage 3 — Card 1: activation, None? and build paths`
2. `LEX-BC Stage 3 — Card 1b: calls through fields, self reference and messages`
3. `LEX-BC Stage 3 — Card 2: writing through a chain`
4. `LEX-BC Stage 3 — Card 3: replace and swap` (draft until reviewer check)
5. `LEX-BC Stage 3 — Card 4: generic structs` (draft until reviewer check)
6. `LEX-BC Stage 3 — Card 5: integer parameters`
7. `LEX-BC Stage 3 — Card 6: array fill`
8. `LEX-BC Stage 3 — Card 7: proof programs, interim report and P0-5 decision packet, then STOP`
9. `LEX-BC P0-5 — V1: read-only []T for whole arrays`
10. `LEX-BC P0-5 — V2: read-only STR[] for whole text`
11. `LEX-BC P0-5 — V3: checked array and text parts` (draft until reviewer check)
12. `LEX-BC P0-5 — V4: writable UBAH []T views, parts, replace, swap and overlap` (draft until reviewer check)
13. `LEX-BC P0-5 — V5: writable UBAH STR[] views` (draft until reviewer check)
14. `LEX-BC P0-5 — V6: workloads, tools and final report, then STOP`

Cards 1 to 16 are merged and Stage 2 is **CLOSED**. Stage 3 is active for P0-4
under `OD-LEX-BC-STAGE3-01`; P0-5 is active under `OD-LEX-BC-P05-01` from V1
through V6. Query work, NCL-BC, Stage C and release remain unauthorized. After
V6, stop for the owner's Stage 3 decision.

Do not replace this sequence with audit-backlog priority, old sprint order,
issue numbering, or broad type-checker/diagnostics cleanup. A sequence change
requires explicit maintainer approval and an update to this file.

### CPB-2S status record

Status: `CPB-2S closure: CLOSED`. Stage A status: `CLOSED`.

Owner `adyabd79` decided `CPB2S_AND_STAGE_A_CLOSED` at `2026-12-01T03:52:10Z`
against immutable baseline `bf01548fe6a12d92ba155ea7ee2bee047a6c45f6`;
machine-readable record
[`../governance/cpb2s-stage-a-closure.json`](../governance/cpb2s-stage-a-closure.json).
This record does not reorder the sequence above.

- Items 1–3 have merged component evidence from PRs #104, #105, and #109, with
  fallback evidence from PR #108.
- Merge commits: #104 `a77adfdc69b81b6bc99d24861092812b6d9f7fbf`; #105
  `9a162580b5dd8aa5c0ce083ea023ae721d840f48`; #108
  `b86597d913301524fbc089058ca2e64bf80dc2e1`; #109
  `4341a300011b064c8214e15f26785975647a3a98`.
- Closure evidence: `CLEAN_CHECKOUT_FULL_GATE_PASS` at the baseline;
  `cargo fmt --all -- --check`, `cargo test --locked`, `make quick`, and
  `make integrity` PASS with `full_integrity=PASS` and
  `enumerated_test_entries=656`.
- Focused tests, zero failures: callable closure 10, assignment/return 21,
  diagnostics 16, e2e pipeline 16, P0 hardening 1 (10/21/16/16/1).
- macOS qualification: run `46549089867` QUALIFIED with `publish=false`;
  Linux x86_64, macOS x86_64, and macOS aarch64 PASS; `Create GitHub Release
  SKIPPED`; see [macOS qualification closure](#macos-qualification-closure).
- Superseding: this record supersedes the earlier
  `CPB-2S closure: BLOCKED/NOT CLOSED` status, including the historical PR #111
  evidence (run `46442557971`, source SHA
  `347e24eee44125695a30eb7e6c17f3f01e93d2e6`, `publish=false`, release
  skipped) and the `DEFERRED` macOS record. PR #112 was closed without merge.
- CPB-2L/Stage B remains NOT CLOSED and `NOT_STARTED`; overall CPB-2 remains
  NOT CLOSED because CPB-2L is separate
  (`NOT_CLOSED_CPB2L_REMAINS_OPEN`).
- Non-claims: no release or publication, and no Stage B implementation. HIR,
  `semantic_gate`, LLVM, `LayoutEngine`, and `LegacyReferenceOnly` boundaries
  are unchanged.

### Stage B transition exception

Status: owner-authorized transition record, base
`e4b225e16b808102ac681f1f83dc042faaf3a445`, machine-readable record
[`../governance/stage-b-transition-authorization.json`](../governance/stage-b-transition-authorization.json).
Owner `adyabd79` decided `IMPLEMENTATION_AUTHORIZED_WITH_PLATFORM_DEFERRED` at
`2026-11-30T23:12:04Z`.

- Approved: Stage B / CPB-2L planning and implementation may proceed while
  macOS qualification remains DEFERRED. Until this record lands on main,
  CPB-2L/Stage B remains NOT_STARTED; any Stage B implementation requires a
  separate bounded PR.
- Independent-auditor decision: `OWNER_RESOLVED_FOR_THIS_TRANSITION`. This
  resolves the auditor question only for this transition, not for formal
  closure.
- Historical status: this deferred transition record is historical;
  CPB-2S and Stage A are now closed by the superseding
  [CPB-2S status record](#cpb-2s-status-record) and
  `../governance/cpb2s-stage-a-closure.json`. The no-release/no-publication
  and no-Stage-B-implementation boundaries below are preserved.
- Explicit non-claims:
  no Section 8 release qualification;
  no formal overall CPB-2 closure; CPB-2L/Stage B remains separate and not closed;
  no release or publication authorization;
  no macOS restart; no Stage B scope expansion beyond a separate bounded PR.
- Scope: `CHANGELOG.md`, this file, and the JSON record only. The master
  roadmap, runway, source, tests, `lib/core`, `lib/std`, Cargo files,
  workflows, and release surfaces are unchanged.

### macOS qualification closure

Status: macOS qualification `QUALIFIED`/closed for the release-qualification
workflow candidate only; supersedes the `DEFERRED` status. Owner `adyabd79`;
machine-readable record
[`../governance/macos-qualification-closure.json`](../governance/macos-qualification-closure.json).

- Evidence: PR #115 merged as `f43c3ed7be7678069a07e8be7b81e690b0cc2afe`;
  candidate head `491cb8e7b4340134bbb07dc343fd09b790a4c0ce`; hosted run
  `46549089867` success with `publish=false`. Linux x86_64 PASS, macOS x86_64
  PASS, macOS aarch64 PASS, Create GitHub Release SKIPPED.
- Artifacts `logicodex-linux-x86_64`, `logicodex-macos-x86_64`, and
  `logicodex-macos-aarch64` each contain exactly `logicodex`.
- Historical: PR #112 was closed without merge; PR #114 and
  `stage-b-transition-authorization.json` remain the historical deferred
  transition record and are not rewritten.
- Status superseded: the superseding [CPB-2S status record](#cpb-2s-status-record)
  and `../governance/cpb2s-stage-a-closure.json` now record CPB-2S and Stage A
  `CLOSED`; overall CPB-2 remains open because CPB-2L is separate.
- Explicit non-claims: no formal overall CPB-2 closure; CPB-2L/Stage B remains
  separate and not closed; no release or publication; no Stage B implementation.
- Scope: `CHANGELOG.md`, this file, and the JSON record only.

## Stage B tracks and master plan

> **Current status (supersession note, 2026-12-16):** Stage B, MEM-B, CPB-3 and the
> compiler API freeze are formally **CLOSED** under owner decision
> `OD-STAGE-B-FINAL-ACCEPTANCE-01`, merged in PR #194
> (`5c6dc80aa1e18f594fd3180379ec20bff1fcb40c`). The `NOT CLOSED`, `in progress`
> and audit/owner-signature-pending wording in this section, the track table and
> the non-claims below is retained as historical record and is superseded by this
> note and the status at the top of this file. Deferred scope remains deferred;
> closure authorizes no release, publication or scope expansion.

Historical pre-closure wording: the active status is the closure note above (Stage B,
MEM-B, CPB-3 and the compiler API freeze are `CLOSED`); the plan status below is
retained as record only.

Status: owner-accepted plan, baseline `7bb052e2f6d926e5d1b03ac79810c90741407c6e`
(#150). Owner `adyabd79` signed `ACCEPT` with no amendments on `2026-12-02`
(section 12 of the plan). Stage B / CPB-2L is in progress under the plan and is
`NOT CLOSED`; the `NOT_STARTED` wording in the records above is historical for
the dates they carry. Nothing here reorders the
[Active owner-locked sequence](#active-owner-locked-sequence).

- Plan (single work sequence for Stage B): [`../governance/stage-b-master-decisions-and-pr-plan.md`](../governance/stage-b-master-decisions-and-pr-plan.md).
  Agents work only from its PR cards (section 7) in the order of its section 6,
  under its standing rules (section 9). Anything it does not cover goes to its
  future register (section 10) and the agent stops.
- Decision register (machine-readable; D10–D19, TX, AR, GN, IO, PA, NU, OUT, DIC,
  V2, TF, CPB3, EXIT `IN_FORCE`; D4 `SUPERSEDED`): [`../governance/stage-b-decisions-final.json`](../governance/stage-b-decisions-final.json).
- Historical pre-closure wording: the active status is the closure note above; the
  `NOT CLOSED` and audit/owner-signature-pending statements in this paragraph
  predate `OD-STAGE-B-FINAL-ACCEPTANCE-01`.
  Stage B technical acceptance reset (owner decision `OD-STAGE-B-TECHNICAL-ACCEPTANCE-RESET-01`,
  2026-12-15): [`../governance/stage-b-owner-decision-od-stage-b-technical-acceptance-reset-01.md`](../governance/stage-b-owner-decision-od-stage-b-technical-acceptance-reset-01.md)
  is the single decision record. It supersedes, only as stated there, the LLVM
  `23.1.7` audit-acceptance requirement (qualification accepts any LLVM `23.1.x`; the
  `toolchain/llvm.lock.json` pin stays the default), the historical
  reviewer-independence flag as a procedural blocker, and the closure-readiness
  ordering (`technical_evidence_ready`, `independent_audit_accepted` and
  `formal_closure_eligible` are evaluated independently; PR sequencing and
  audit-dependent steps are pending administrative actions). Objective crosswalk
  and current-scope matrix: [`../governance/stage-b-ta-crosswalk-and-current-scope-matrix-20261215.json`](../governance/stage-b-ta-crosswalk-and-current-scope-matrix-20261215.json).
  Stage B / CPB-2L and MEM-B remain `NOT CLOSED`; the independent audit and owner
  signature are pending; PR-29 then PR-30 sequencing is unchanged.
- Naming rule NR-2 owner copy: [`../governance/naming-rule-nr2-message-catalog.md`](../governance/naming-rule-nr2-message-catalog.md).

| Track | Scope | Authority and status |
|---|---|---|
| MEM-B (memory) | M13 core with M00 fixed-capacity storage; D1–D3, D5–D11 | [`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md): design approved, model selected (D10); implementation through PR cards; closure predicates plan section 8.1, `NOT CLOSED` (PR-29) |
| Text | `core.text` Stage 2, `PAPAR` text output | [`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md): approved with TX-1..TX-10; PR-07 (#157) and PR-08 (#158) merged |
| Diagnostics | Catalog foundation subset | [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md): subset approved (DG-1..DG-7); PR-05 (#155), PR-19 (#169), PR-20 (#170), PR-21 (#171) and PR-22 (#172) merged; frozen identity registry (codes, runtime IDs, built-ins, grants, diagnostic API, catalog keys): [`../governance/stage-b-diagnostic-identities.json`](../governance/stage-b-diagnostic-identities.json), enforced by `tests/diag_identity_freeze.rs` |
| Generics | GN-1..GN-6, D13 | [`rfc-stage-b-generics.md`](rfc-stage-b-generics.md): decided (PR-02, #152); implementation merged in PR-11 (#161) and PR-12 (#163) |
| I/O | IO-1..IO-7, D15 | [`rfc-stage-b-io.md`](rfc-stage-b-io.md): decided (PR-03, #153); supersedes [`std-file-io-boundary.md`](std-file-io-boundary.md); hosted Linux x86_64 file/console I/O implementation merged in PR-17 (#167) |
| Numerics | NU-1..NU-5, D12 | [`stage-b-numeric-decisions.md`](stage-b-numeric-decisions.md): decided (PR-04, #154); [`rfc-f64-typed-input-foundation.md`](rfc-f64-typed-input-foundation.md) implementation authorized only as specified; implementation merged in PR-13 (#162), PR-14 (#164), PR-15 (#165), PR-26a (#175; F32/F64 arithmetic and comparison) and PR-26b-3 (#179; NU-2/NU-3 enforcement) |
| `std.path`, arrays | PA, AR decisions | Decided in the plan (sections 4.2, 4.5); implementation merged in PR-16 (#166, `core.array`) and PR-18 (#168, `std.path`) |
| Quality and closure | V1/V2, test framework, CPB-3 freeze, exit proof | Plan sections 4.8 and 8; PR-23 (#173), PR-24 (#174), PR-25 (#180), PR-26 (#175, #176, #177, #178, #179), PR-27 (#184/#186/#189) and PR-28 (#185/#188/#190) merged; PR-29 and PR-30 remain; Stage B closes only under plan section 8.2 with one consolidated independent technical audit and an owner-signed record |

- Placement is not authorization beyond the plan: each PR still needs the
  owner's instruction to push or merge (plan rule 8).
- Explicit non-claims: MEM-B not closed; Stage B / CPB-2L not closed; no
  release or publication; no source or test change in PR-01. HIR,
  `semantic_gate`, LLVM, `LayoutEngine`, and `LegacyReferenceOnly` boundaries
  are unchanged.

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
