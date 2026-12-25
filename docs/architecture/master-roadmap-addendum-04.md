# Master Roadmap Addendum 04 — compiler queries placement

Status: Approved amendment — folded into `master-roadmap.md`
Amends: [`master-roadmap.md`](master-roadmap.md)
Baseline: `origin/main` at `c42175f` (merge of PR #252, LEX-BC Stage 1 card 1)
Owner: `msa-studio`
Decision: `OD-TOOL-QUERY-01`
Recorded: 2026-12-25

## 1. Purpose and effect

This addendum records the owner-approved placement of read-only compiler queries
in a planning window after LEX-BC closes, beside preparation of the NCL-BC RFC.
It is a provenance record only. After folding, `docs/architecture/master-roadmap.md`
remains the sole authority for long-term roadmap placement; this addendum creates
no independent execution sequence or implementation authority.

The placement does not create a new stage, milestone, entry condition or gate.
It authorizes no query command, output format, source change, implementation,
NCL-BC work, Stage 2, Stage 3, P0-5 or NCL-BC release activity.

## 2. Folded changes

The master roadmap now records:

- LEX-BC as active in stages under `current-authority.md`;
- the NCL-BC priority for small reusable libraries chosen from real workloads;
- compiler queries as a planning window, not a milestone;
- reuse of compiler diagnostics, module facts and `semantic_gate` meaning;
- the Stage C LSP foundation's use of compiler-owned facts;
- possible consideration of change-impact analysis with D6 only after useful
  query evidence; and
- recorded decision 23 plus the two query-related considered/not-adopted rows.

No compiler, standard-library, test, dictionary, workflow, dependency, release
or execution-sequence change is created by this placement.

## 3. Source provenance

The verbatim owner decision is committed at
`docs/governance/compiler-query-owner-decision-20261225.md`. Its supplied
SHA-256 is:

`ec1fb2ab98ab0836f881df7158ba8fdb421ffe0ca2aec9a69fb3be39ece6e8d9`

## 4. Validation boundary

ROADMAP-Q1 is a documents-only change. Validation is limited to authority
document checks, version-reference hygiene and `make quick`. No compiler,
standard-library, runtime, dependency, workflow, baseline, test-harness,
release or publication change is performed by this amendment.
