# Master Roadmap Addendum 05 — optimization and compiler interface placement

Status: Approved amendment — folded into `master-roadmap.md`
Amends: [`master-roadmap.md`](master-roadmap.md)
Baseline: `origin/main` at `46fcbdc` (merge of PR #289, LEX-BC Stage 3 card 7c)
Owner: `msa-studio`
Decision: `OD-COMPILER-INTERFACE-01`
Recorded: 2026-12-29

## 1. Purpose and effect

This addendum records the owner-approved placement of bounded optimization and
compiler-interface cards in a planning window after LEX-BC closes. It is a
provenance record only. After folding, `docs/architecture/master-roadmap.md`
remains the sole authority for long-term roadmap placement; this addendum
creates no independent execution sequence or implementation authority.

The placement does not create a new stage, milestone, entry condition or gate.
It authorizes no optimization, JSON diagnostic, compiler-fact, explanation or
program-argument implementation.

## 2. Folded changes

The master roadmap now records:

- slices Q1 and Q3-A as approved in `OD-COMPILER-INTERFACE-01`, with every
  other compiler-query slice requiring its own owner approval;
- bounded optimization and compiler-interface cards after LEX-BC, in the
  order of `OD-COMPILER-INTERFACE-01`;
- no entry condition for NCL-BC or Stage C;
- the build manifest deferred to Stage C with `ldx-pkg`; and
- HIR output deferred until the public HIR specification.

No current-authority, compiler, standard-library, dictionary, source, test,
workflow, dependency, baseline, release or execution-sequence change is
created by this placement.

## 3. Source provenance

The verbatim owner decision is committed at
`docs/governance/compiler-interface-owner-decision-20261229.md`.

## 4. Validation boundary

This is a documents-only roadmap change. Validation is limited to authority
document checks, version-reference hygiene, `make quick` and MOD-01
verification. No implementation or later card is started by this amendment.
