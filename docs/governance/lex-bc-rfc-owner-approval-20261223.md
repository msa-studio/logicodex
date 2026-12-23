# Owner approval — LEX-BC RFC, with staged implementation

**Decision ID:** `OD-LEX-BC-RFC-APPROVAL-01`
**Date drafted:** 2026-12-23
**Approves:** `docs/architecture/rfc-lex-bc.md` at `d786e06` (PR #236), base `82c64bc8b900b621b12cee5b0144d3bc77f1583b`
**Addressed to:** implementation agent (Awang)
**Commit this file verbatim as:** `docs/governance/lex-bc-rfc-owner-approval-20261223.md`, in PR #236

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: RFC design approved | **ACCEPT** |
| Section 3: answers to the six decisions | **ACCEPT** |
| Section 4: implementation in three stages | **ACCEPT** |
| Authorize Stage 1 | **YES** |
| Section 5: standing rules | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-23, 17:07 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve, including Stage 1 |
| Scope of signature | This decision only. It approves the RFC design and authorizes Stage 1 under the conditions of section 4. It does not merge any PR or authorize Stage 2, Stage 3 or P0-5. |

---

## 1. Review result

The revision answers every point of `OD-LEX-BC-RFC-R1` and items a to n of the owner's instruction. Documentation only; `make quick` passes. Hosted CI and `make integrity` were not checked in this review.

Two claims were tested on the base because the container workload depends on them. A struct that holds an array of owned-text structs can be built, returned and changed through `INOUT`. An argument error is reported at the argument, not at the start of the statement.

---

## 2. Design

The eight capabilities, the LEX-D8 change list, the additive `DiagnosticCode` variants and sections 6 to 9 of the RFC are approved.

The D7/D12/AR-1 amendment text is approved as design. It takes effect only when Stage 3 opens P0-5.

---

## 3. Answers to RFC section 14

| # | Decision | Answer |
|---|---|---|
| 1 | Approve the RFC | Yes, implemented in stages (section 4) |
| 2 | Expression positions | The stated limit is accepted |
| 3 | Card order | The proposed order is accepted. It amends `OD-LEX-00-01` section 4. |
| 4 | Assigning a default parameter, or passing it to `INOUT` | Enforce D7: reject all four forms. One separate PR in Stage 2, before P0-3. The diagnostic tells the user to copy the parameter into a `let` first. |
| 5 | Duplicate parameter names and plain-enum variants | Reject, in the P0-2 work. It already defines duplicate-name failures. Struct fields are rejected today. |
| 6 | Glossary | `TETAP` for `const` is approved now, because P0-2 needs it. The rest is a separate decision before P0-8. |

Items 4 and 5 are corrections to existing rules, not capabilities. The cap stays at eight.

---

## 4. Stages

| Stage | Work, in order | Opens when |
|---|---|---|
| **1** | LEX-D8 change; P0-2; DF-9 | This approval is signed, PR #236 is merged and the performance base is merged |
| **2** | P0-8, P0-7, DF-7; D7 enforcement; P0-3 and P0-6 | The owner accepts the Stage 1 report and the glossary |
| **3** | P0-4; then a decision on P0-5; workloads and closure | The owner accepts the Stage 2 report |

**P0-5 needs its own yes.** After P0-4, the owner decides to continue, reduce or defer it. Views reach directly into the caller's storage, which LEX-HF-7 has only just corrected. If P0-5 is deferred, state which exit workloads can no longer be proved.

**Stage report**, at most two pages:

- cards done, compared with the estimate;
- defects closed and found;
- baseline records changed, by lane;
- compile time, runtime and binary size against the base;
- two programs from RFC section 5 that now compile, in Malay and English;
- the owner decisions that the next stage needs.

**Activation.** After PR #236 merges, one governance PR updates `current-authority.md`: LEX-BC is active, Stage 1 only, under this decision. No Stage 1 code before that merge.

---

## 5. Standing rules

**No owner question is needed** when:

- the RFC or a signed decision already gives the answer;
- a file name, test name or helper is not fixed by a decision: follow the existing convention;
- a class `I` message is removed or moved (`OD-LEX-HF6-NR2-01` section 3);
- a program is newly rejected and the RFC lists that rejection;
- a card is split to stay within the size limit, with its order unchanged.

List such choices in the PR body.

**Stop and ask** when:

- a silent wrong result, memory corruption or a crash of a valid program is found;
- a correct program is rejected and the RFC does not list it;
- a baseline lane changes that the card did not declare, or a `run` record changes without a listed reason;
- the frozen API needs a second breaking change;
- a ninth capability, a new runtime ID or a change to a memory rule is needed;
- the estimate for a stage is exceeded by more than half.

Every PR keeps failing tests first, both languages, `verify`, `make quick` and `make integrity`. The owner merges every PR.

---

## 6. Changes to the RFC before merge

1. Set the status to **APPROVED, STAGED**, and name this decision. State that only Stage 1 is authorized.
2. Record the answers of section 3 in sections 4.1, 7.2, 8.2, 8.6 and 14.
3. Add the stages to section 8.2.

No other design change. If one is needed, send it back for review.

**Still open from earlier instructions, and not changed here:** the docs-only correction (job 2) and the performance base (job 3).

**Not authorized:** Stages 2 and 3; changes to `master-roadmap.md`; moving library files; a release.

*End of approval.*
