# Owner decision — how LEX-BC cards are planned, built and reviewed

**Decision ID:** `OD-LEX-BC-CARD-01`
**Date drafted:** 2026-12-25
**Answers:** the owner's request to make cards help the coding work, not obstruct it
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `7513194` (`main` after PR #251)
**Extends:** `lex-bc-rfc-owner-approval-20261223.md` section 5
**Commit this file verbatim as:** `docs/governance/lex-bc-card-owner-decision-planning-20261225.md`, in card 1 of section 7

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: size is decided during planning; no line limit for the agent | **ACCEPT** |
| Section 3: what a card contains | **ACCEPT** |
| Section 4: freedom and stop conditions | **ACCEPT** |
| Section 5: review rules | **ACCEPT** |
| Section 6: remove the line numbers from the message record | **ACCEPT** |
| Section 7: the remaining Stage 1 cards | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-25, 14:30 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve |
| Scope of signature | This decision only. It does not merge any PR or authorize Stage 2, Stage 3 or P0-5. |

---

## 1. Why

The 600-line limit was meant to keep reviews small. In practice it changed the code:

- PR #251 has a commit named "trim comment lines to the 600 source-line cap". It removed useful comments.
- PR #249 ended at 599 changed source lines.
- Any added line, even a comment, moves the line numbers in `nr2-message-classification.json`. PRs #247 to #251 changed 253 of these numbers, and PR #249 needed five commits in a row only for that.

The cause is in the planning, not in the agent's work.

---

## 2. Size is a planning task

- The planner reads the code that a card touches, estimates the work, and splits it **before** the card is given out. Each card is one result that can be tested by itself.
- The planner aims for cards of about 200 to 500 changed source lines, using past PRs as a guide. This number is for the planner. It is not written in the card as a limit.
- **The agent has no line, file or commit limit.** Do not remove comments, join lines, shorten names or avoid a helper to make a change smaller.
- If the work is larger than expected, finish it when it is still one result. If it has a natural division where each part passes all tests, the agent may split it without asking. Say which in the PR body.
- A wrong estimate is recorded against the plan and improves the next one. It is not a fault in the PR.

**CI size check.** The gate at 500 lines stays. For a PR that implements an approved card, the card is the size review, so the agent may add the `size-exception` label without asking. The label is not a judgement on the work.

This replaces every 600-line limit in signed LEX-BC decisions, including `OD-LEX-BC-P02-02` section 2, `OD-LEX-BC-DF9-01` and `OD-LEX-BC-P02-04` section 6. The sizes in RFC section 8.3 are now planning estimates only.

---

## 3. What a card contains

| Part | Content |
|---|---|
| Result | What a user can write or see after this card, with one program in English and one in Malay |
| Why | The defect or capability, with its RFC section |
| Fixed points | Decisions already made that the design must respect |
| Examples | A table of programs with the expected output or error, including edge cases |
| Baseline | Records that may change, or "none" |
| Starting places | Files and functions where the planner found the behaviour. A help, not a list of allowed files |
| Not in this card | Nearby work, and the card that owns it |

The example table is the acceptance test. It is given **before** coding, so that review does not introduce new requirements. The card does not prescribe helper names, file layout, number of commits or the method.

---

## 4. Freedom and stop conditions

The agent decides the design inside the fixed points: helpers, files, refactoring that the card needs, commit order and extra tests. If a better design conflicts with a fixed point, propose it with a short reason; do not work around it.

The stop conditions in section 5 of the RFC approval stay, because they protect correctness: a silent wrong result, memory corruption, a correct program rejected, an undeclared baseline change, a second frozen-API break, or a ninth capability.

**A check that blocks good work is a defect in the check.** Report it. Do not write code to pass around it, for example by splitting a catalog key with `concat!`.

While a PR waits for review, the agent may start the next approved card on top of it.

---

## 5. Review

- The reviewer gives all findings in one pass and marks each one **must fix** or **next card**.
- **Must fix:** a wrong result, memory corruption, a correct program rejected, a failed example from the card, a lost test, or a way around a check.
- **Next card:** wording and position of an error for a program that is rejected anyway, style, and new ideas. These do not hold the PR.
- The second review checks only the must-fix items and what their repair changed. A new problem found then is a must fix only if it meets the list above.
- Comments that explain why code exists are part of the work. Removing one needs a reason.

---

## 6. Remove the line numbers from the message record

All 547 entries of `nr2-message-classification.json` already have a stable anchor: file, function, key and position in the function. The record itself says the old `line` field stays only because `tests/nr3_language_catalog.rs` still reads it.

Remove `line` from all entries. Make the two readers in that test use `resolve_anchor`, and make `tests/nr3_enforcement.rs` reject a `line` field. Update the `anchor_scheme` text to match.

This was tried on `7513194`: both test files pass. After three comment lines were added to two source files, both still pass with no repin. An unclassified message is still rejected. No production code and no MOD-01 record changes.

A new, moved or removed message still needs its entry updated. Only the line-number work disappears.

---

## 7. Remaining Stage 1 cards

| Card | Result | Baseline |
|---|---|---|
| **1. Upkeep** | Section 6; plain, classified keys in place of the two `concat!` keys in `generics.rs`; useful comments from PR #251 restored; an unknown module function in a `match` or `Some(...)` again says that it was not found; this file committed | none |
| **2. One constant evaluator** | `OD-LEX-BC-P02-04` section 3: the arithmetic moves to `src/hir/const_eval.rs`. No program changes its result or its messages | none |
| **3. Constant array lengths** | `OD-LEX-BC-P02-04` sections 2, 4, 5 and 6: `[T; N]` and `[T; module.N]` | none |
| **4. Stage 1 report** | At most two pages, then stop | none |

Cards 2 and 3 were one card. They are split here because the move can be proved by unchanged results, which makes the new feature easier to build and review. `OD-LEX-BC-P02-04` is committed in card 2.

Before Stage 2 opens, the planner prepares its cards in the form of section 3, from the code as it is then. The number of cards may be higher than the estimate in the RFC because the cards are smaller; the scope does not grow.

**Not authorized:** Stages 2 and 3, P0-5, a change to a memory rule, or a release.

*End of decision.*
