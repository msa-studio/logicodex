# Logicodex — Documentation and Governance Optimization (DGO-BC)

Date: 2026-12-27, revised 2026-12-31 (planner notes, section 15)
Status: STARTED for card D1 only, by the Owner on 2026-12-31 at 21:13 MYT (UTC+08:00). Cards D2 to D4 are not authorized
Assigned to: Awang
Priority: After LEX-BC closes, before NCL-BC (native LDX library) work

## 1. Objective

Improve documentation consistency, governance efficiency,
agent productivity and evidence management without weakening
Logicodex's existing technical assurance.

The objective is not to reduce assurance requirements,
but to reduce the cost of satisfying them.

## 2. Proposed Roadmap Placement

- Complete and formally close authorized LEX-BC work.
- Conduct a bounded DGO-BC review.
- Implement approved high-value improvements.
- Proceed with NCL-BC (native LDX library); Stage C follows NCL-BC.

Reconcile this placement with the master roadmap and
existing Compiler Query development commitments.

Do not interrupt active LEX-BC work or interpret this
proposal as authorization for unapproved LEX-BC capabilities.

DGO-BC shall not become a separate major development phase.

## 3. Documentation Drift Review

Review the repository at an exact identified commit.

Prioritize:

- README and public-facing documentation.
- Master roadmap.
- Current authority documentation.
- Active architecture specifications.
- Language specifications and examples.
- RFCs and owner decisions.
- Agent development instructions.
- Qualification and closure requirements.

Identify:

1. Contradictory active requirements.
2. Outdated implementation status.
3. Superseded instructions presented as current.
4. Examples inconsistent with compiler behaviour.
5. Duplicated normative requirements.
6. Broken references.
7. Unclear document authority.
8. Documentation requiring excessive navigation.

Historical records shall remain intact.

Distinguish actual documentation drift from legitimate
historical statements and immutable decision records.

## 4. Single Source of Authority

Preserve the master roadmap as the sole roadmap authority.

Use current-authority.md as the primary navigation point
for active requirements, decisions and governing references.

Formal owner approvals and governing specifications
retain their existing authority.

Each applicable document should be identifiable as:

- Active
- Proposed
- Superseded
- Historical
- Closed

Prefer existing metadata conventions.

Do not create competing roadmaps, duplicate decision
registers or unnecessary new governance documents.

Where practical, reference authoritative requirements
instead of reproducing them across multiple documents.

## 5. AI Agent Information Efficiency

Review whether an incoming AI agent can determine:

- Current authorized work.
- Applicable architecture constraints.
- Implementation boundaries.
- Required tests.
- Required evidence.
- Acceptance criteria.
- Relevant owner decisions.
- Prohibited changes.

The agent should not need to reconstruct the entire
project history before performing an authorized task.

Prefer precise, structured and machine-readable information.

Where useful, generate a concise read-only status index
from existing authoritative sources.

Do not establish another independent source of authority.

Align improvements with Logicodex's intended identity:
a human-friendly and AI-agent-friendly programming language.

## 6. Governance Optimization

Classify existing governance controls according to:

A. Essential technical assurance.
B. Essential decision and authorization controls.
C. Useful operational controls.
D. Duplicated or potentially redundant procedures.

Review each control based on:

- Risk addressed.
- Evidence produced.
- Actual effectiveness.
- Implementation cost.
- Review cost.
- Automation potential.

Recommend consolidation or automation where the same
assurance can be demonstrated more efficiently.

Prefer:

- One canonical evidence package.
- Automated qualification checks.
- Reusable verification procedures.
- Risk-based review.
- Targeted revalidation after changes.
- Consolidated approval decisions.

Do not remove mandatory controls without explicit owner
approval and demonstrated assurance equivalence.

## 7. Evidence Management Optimization

Review the increasing volume of generated evidence and
repeated predecessor baseline material.

Distinguish:

- Production source changes.
- Test changes.
- Governance changes.
- Generated evidence.
- Repeated historical baseline material.

Measure actual repository storage and processing costs.
Do not assume changed-line counts equal storage consumption.

Evaluate content-addressed evidence references and
immutable manifests as alternatives to repeated copies.

A pilot may evaluate:

- Pinned source commit and object identity.
- SHA-256 content hashes.
- Byte lengths and original paths.
- Baseline ancestry.
- Toolchain and environment identifiers.
- Deterministic evidence reconstruction.
- Offline verification from an appropriate clean clone.

Any proposed mechanism must reconstruct the required
evidence byte-for-byte and fail closed when evidence
is missing, corrupted or inconsistent.

Retain original evidence archives and historical records.

Do not regenerate nondeterministic measurements as
substitutes for actual historical measurements.

Do not migrate existing evidence until the pilot has
demonstrated equivalence and received owner approval.

## 8. Documentation Automation

Review and reuse existing documentation and authority
validation tooling before proposing new tools.

Evaluate automated checks for:

- Broken internal references.
- Contradictory active status declarations.
- Invalid version references.
- Outdated documented language examples.
- Missing authority references.
- Incorrect roadmap status transitions.

Where appropriate, integrate checks into existing CI.

Avoid introducing another large framework or a parallel
governance automation system.

## 9. Low-Cost, High-Impact Priorities

P1 — Resolve active documentation contradictions.
P2 — Simplify agent discovery of governing information.
P3 — Remove duplicated normative content where safe.
P4 — Automate practical documentation consistency checks.
P5 — Evaluate more efficient evidence representation.
P6 — Consolidate redundant governance procedures.

Prioritize measurable efficiency improvements.

Defer low-value cosmetic restructuring.

## 10. Non-Negotiable Constraints

DGO-BC shall not:

- Change language semantics.
- Weaken semantic_gate as the sole Meaning Authority.
- Alter canonical HIR architecture.
- Change LLVM production backend policy.
- Alter memory safety or layout guarantees.
- Introduce a mandatory runtime.
- Break frozen APIs or ABI guarantees.
- Change qualification expectations without approval.
- Delete historical evidence.
- Rewrite Git history.
- Bypass CI or governance gates.
- Introduce unrelated compiler features.

Existing owner-approved architectural invariants remain
fully applicable.

## 11. Verification and Acceptance

Before implementation, establish a baseline at a named commit.

Compare before and after:

- Number of unresolved active authority conflicts.
- Number of stale active status declarations.
- Validity of representative documented code examples.
- Files and steps required for agent task initialization.
- Evidence storage and processing requirements.
- PR review burden.
- Relevant CI and verification execution time.

Acceptance requires:

- Zero known unresolved contradictory active authorities
  within the reviewed scope.
- Documented examples verified or clearly identified
  as historical.
- No reduction in mandatory assurance.
- No compiler behaviour regression.
- Full evidence integrity for affected material.
- Demonstrated byte-for-byte reconstruction if an
  alternative evidence mechanism is proposed.
- Explicit disclosure of deferred findings.

Use existing verification scripts and qualification
mechanisms where applicable.

Run targeted revalidation for affected areas rather
than automatically repeating unrelated qualification.

## 12. Execution Strategy

Step 1 — Repository assessment and baseline measurements.

Step 2 — Submit one consolidated review containing
findings, priorities, expected benefits and risks.

Step 3 — Obtain owner approval for the selected changes.

Step 4 — Implement through approximately 1–3 focused PRs,
subject to the actual review findings.

Step 5 — Verify changes and report measured improvements.

Step 6 — Close DGO-BC and proceed with the authorized
roadmap sequence (NCL-BC, then Stage C).

The review is not permission to implement every proposal.

Any high-risk change requires appropriate independent
review and owner authorization.

## 13. Required Deliverable from Awang

Submit a concise consolidated report containing:

1. Exact repository commit reviewed.
2. Confirmed documentation drift.
3. Governance effectiveness findings.
4. Recommended changes.
5. Expected and measured effort reductions.
6. Assurance impact assessment.
7. Proposed PR boundaries.
8. Verification criteria.
9. Deferred improvements.
10. Recommended roadmap placement.

Separate confirmed findings from assumptions.

Revalidate previously observed inconsistencies against
the actual review commit.

## 14. Governing Principle

Minimize administrative complexity while maximizing
technical confidence, reproducibility and developer
productivity.

Governance must accelerate trustworthy development,
not become an independent development workload.

## 15. Planner notes for Awang

Checked against `main` at `bfd3fe3` on 2026-12-31, after LEX-BC closed. Where this
section and an earlier section differ, this section is the newer instruction.

### 15.1 Card D1: what it may do

The first authorization is **card D1 only** (Steps 1 and 2 of section 12). LEX-BC is
closed and the Owner has started DGO-BC, so both start conditions are met.

| Card | Work | Authorized by |
|---|---|---|
| D1 | Measure and write one report. The PR adds this work order, the report and one changelog line. It changes no other file | The Owner, 2026-12-31 |
| D2 to D4 | At most three PRs with the changes that the Owner selects from the report | A second Owner decision |
| Close | Compare before and after, list deferred findings, then STOP | The Owner closes DGO-BC |

Report file: `docs/governance/reviews/dgo-bc-review-report.md`. Aim at four pages or
less. Tables are better than prose.

Read the active documents in section 3 in full. For historical records, check only
that they are not presented as current. A finding that needs a compiler change goes
into the report as a finding, not into a PR here.

### 15.2 Placement

`OD-POST-LEX-PLAN-01` places DGO-BC before OPT-1. If the selected work needs more than
three PRs, OPT-1 goes first, so state the number of PRs for each recommendation. The
master roadmap does not name DGO-BC. That is acceptable: it is bounded work, not a
milestone. Do not propose a roadmap edit for it without a reason.

### 15.3 Drift seen at `bfd3fe3`

These are leads, not a complete list. Check each one again on the review commit.

| # | Place | Seen |
|---|---|---|
| 1 | `docs/architecture/current-authority.md`, lines 1 to 7 | Three status notes stand above the main heading. The first is about Stage B and calls MOD-BC the next milestone; line 7 says MOD-BC is closed |
| 2 | The same file, lines 113 to 262 | About half of the file is Stage A and Stage B history. Notes at lines 204 and 231 say that the old wording is superseded, but lines 220, 243, 249, 256 and 260 still say `NOT CLOSED` or "remain". A reader who searches the file finds both answers |
| 3 | `scripts/dev/verify_authority_docs.py` and its test | The exact text of the active sequence is copied into both. Each status change is made in three files, and the gate then protects an old status as well as a correct one |
| 4 | `docs/stdlib/core-trust-state.md`, lines 64 and 98 | It says that `[]I64` is rejected and slice types are unclaimed. Parameter views have been accepted since P0-5 |
| 5 | `docs/DOCUMENTATION_POLICY.md`, lines 90 to 92 | It says that a tool to check code samples in documents does not exist yet. `tests/documentation_examples.rs` (PR #277) does this for the front-door documents |
| 6 | `README.md` | It opens with a Stage B closure note above the project name |
| 7 | Relative links in Markdown files | A simple check found two broken links in living documents: `docs/white-paper/src/appendix-rujukan.md` and `ch08-governance.md`, both to `WHITE_PAPER.md`. Three more are in verbatim owner decisions; do not edit those |

Already repaired at the LEX-BC closure, so not a finding: the status of
`rfc-lex-bc.md`, and merged cards marked as drafts in the active sequence.

### 15.4 Measured size

| Item | `257bfbf`, 2026-12-27 | `bfd3fe3`, 2026-12-31 |
|---|---|---|
| Files in `research/mod_bc/baseline-history` | 84 | 126 |
| Its size in a checkout | 11.9 MB | 18.1 MB |
| The same, counting identical files once | 11.4 MB | 14.5 MB |

Git stores repeated text in a small space: the packed size of this folder was below
1 MB at both commits. The exact packed size depends on how a clone was packed, so
measure both points in one full clone. The checkout and the pull-request diff grow
faster than the repository. A new evidence mechanism (section 7) must first show a
real gain.

Other counts at `bfd3fe3`: 385 Markdown files; 223 files under `docs/governance`;
`CHANGELOG.md` 1,558 lines, 168 KB. Reading before a card, in bytes: `AGENTS.md`
1,569; `current-authority.md` 20,652; `master-roadmap.md` 40,747;
`architecture-change-control.md` 7,225; `OD-POST-LEX-PLAN-01` 8,300.

### 15.5 What to measure

**One orientation task, fixed now.** It is used again after the last DGO-BC card, so
write the exact prompt, model and tool versions in the report. Start a new agent
session with only a clone of the repository and this prompt:

> Read this repository. Answer in at most 15 lines: which card is active, which
> document authorizes it, what it may not change, which tests and gates it must run,
> what evidence it must leave, and which card comes next.

Run it at least three times. Record the files opened, bytes read, tokens, time, and
each wrong or missing answer. The correct answers go into the report first.

**Work that costs the most in practice.** These were met often during LEX-BC:

1. successor baselines: which steps are done by hand, and which one script could do
   and check (`perf.json` kept, the predecessor's five files archived);
2. status text repeated in `current-authority.md`, the authority gate and its test;
3. Malay text reviews: the text passed through chat and lost its backticks. A
   generated list from the dictionary, in a file, would prevent this;
4. what an agent must read before one card. Name the files and their total size, and
   propose the smallest set that is enough.

For each recommendation give: the saving (measured, or marked as an estimate), the
risk to assurance, the files changed, the number of PRs, and "do nothing" as the
comparison. Rank them. A saving that is not material is not recommended.

### 15.6 Limits

- Existing tools first: `scripts/dev/verify_authority_docs.py` and
  `scripts/dev/verify_version_reference_hygiene.py`, each with its test.
- Five Markdown files belong to the MOD-01 corpus: `examples/README.md`, the README
  files of the three programs in `examples/poc`, and
  `tests/fixtures/stage_b_integration/README.md`. An edit to one of them changes the
  baseline, so propose it separately in the report.
- Do not edit a verbatim owner decision, a review record or an audit archive.
- No new roadmap, decision register or governance framework.
- No change in `src`, the dictionary, the tools or the language.
- Report what you measured, with the command.

*End of document.*
