# Owner decision: DGO-BC closure

**Decision ID:** `OD-DGO-BC-CLOSE-01`
**Date:** 2027-01-01
**Addressed to:** the reviewer and the implementation agent (Awang)
**Base checked:** main `1c2c2aa` (PR #307), tree `dafc3fdabb83f2c17ba5f7e3e2f93f0db0609521`
**Extends:** `OD-POST-LEX-PLAN-01`, `OD-DGO-BC-SELECT-01`

## Owner approval

| Item | Owner entry |
|---|---|
| Closure of DGO-BC, if the reviewer finds the repository in order | **APPROVED**. DGO-BC is **CLOSED** when the PR that commits this file is merged |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written instruction of 2027-01-01, 12:35 MYT (UTC+08:00) |
| Scope of signature | DGO-BC. It does not merge a PR and does not authorize NCL-BC code, Stage C or a release |

## 1. Result

| Card | PR | Result |
|---|---|---|
| D1 | #301 | Report. Four changes proposed |
| D2 | #306 | Old documents repaired. `current-authority.md` from 20,652 to 10,990 bytes. The text of a card is in one file, not three |
| D3 | #307 | `scripts/dev/mod_bc_successor.py`. With the real compiler it made the baseline of `AUD-ACTOR-1` again, byte-identical in all five members |
| D4, R2, R4 | none | Not selected |

The reviewer checked that the tree of main equals the reviewed tree. `make integrity` and MOD-01 `verify` passed on the D3 code.

## 2. What is not proven

- The orientation runs were not repeated after the changes. No saving of tokens or time is claimed. The Owner was told this before the closure.
- The authority gate proves that an Owner decision names a card. It does not prove that the decision authorizes the card. Each change of the sequence needs a review.
- `check LEX-HF-9` fails because that old folder was made in another way. It stays as it is.

## 3. Rule for accepted residuals

The audit of 2026-12-31 found that residual R-CHAN-1 had been accepted for a reason that was false. From now on, a residual is accepted only with a test, or a stated measurement, that shows its reason to be true. Older residuals are checked when a card touches their area. This rule is a direction of the reviewer, in force with this file.

## 4. Next

`O1` becomes the active card, as `OD-POST-LEX-PLAN-01` and section 4 of `OD-DGO-BC-SELECT-01` set. Its work order is `opt-1-o1-work-order.md`, committed with the O1 PR.

---

*End of decision.*
