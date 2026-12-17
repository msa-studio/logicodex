# Master Roadmap Addendum 02 — LEX-BC placement

Status: Approved amendment — folded into `master-roadmap.md`
Amends: [`master-roadmap.md`](master-roadmap.md)
Baseline: `origin/main` at `58b4f6411dbb936f0cfd3ce46b4962e82053d432` (merge of PR #203, MOD-02b)
Owner: `adyabd79`
Decision: `OD-LEX-BC-01`
Recorded: 2026-12-17

## 1. Purpose and effect

This addendum records the owner-approved permanent placement of LEX-BC and
NCL-BC between MOD-BC and Stage C in the Logicodex master roadmap. It is a
provenance record only. After folding, `docs/architecture/master-roadmap.md`
is the sole authority for the placement; this addendum creates no independent
execution sequence or implementation authority.

MOD-BC remains the active milestone under `current-authority.md`. LEX-BC and
NCL-BC are placed, but not authorized. LEX-R1 is documentation-only and does
not change `src/`, `tests/`, `dict/`, `lib/`, `Cargo.*`, workflows, MOD-BC
records, Stage B closure records, or the active owner-locked sequence.

## 2. Folded amendment

The master roadmap now records:

- MOD-BC as active, followed by LEX-BC and NCL-BC, then Stage C;
- LEX-BC candidate scope, entry/exit gates, assurance and non-goals;
- NCL-BC entry/exit gates and non-goals;
- Stage C's updated entry gate and the explicit FFI-C1 dependency note;
- the bounded D2–D5 transfer rule through a future approved LEX-BC RFC;
- the section 9 qualification note;
- recorded decisions 19–21; and
- the four owner-directed rationale rows in section 10.1.

The exact P0 scope remains pending LEX-00 on the post-MOD-14 tree and a
separate approved LEX-BC RFC. No feature implementation is authorized by this
amendment.

## 3. Source provenance

The verbatim owner directive is committed at
`docs/governance/lex-bc-owner-directive-01.md`. Its supplied SHA-256 is:

`94f43b110721470a71415c67ab92d2b0925845fa866436104dbee2e80d3343c2`

The amendment was applied on top of current `origin/main` after MOD-02b PR
#203 merged at `58b4f6411dbb936f0cfd3ce46b4962e82053d432`.

## 4. Validation boundary

LEX-R1 is a docs-only change. Validation is limited to documentation,
governance and authority-document checks, version-reference hygiene, `make
quick`, and the CPB-3 and identity-freeze tests. No implementation, defect
triage, hotfix, LEX-00 preparation, release or publication is performed by
this amendment.
