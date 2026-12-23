# Owner decision — LEX-HF-5: checked `_`-only values and constant indexes

**Decision ID:** `OD-LEX-HF5-CHECK-01`
**Date drafted:** 2026-12-23
**Answers:** the LEX-HF-5 owner question at HEAD `cf24069`, questions A and B
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `95b5c8193e66fbfb8472a3e8e795385b414d5f39`. Commit `cf24069` is not on the remote, so an equivalent prototype was tested on this base.
**Extends:** `OD-LEX-HF5-PLACE-01`
**Commit this file verbatim as:** `docs/governance/lex-hf5-owner-decision-checked-value-20261223.md`, in the LEX-HF-5 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Section 1: question A, choice 1 | **ACCEPT** |
| Section 2: question B, choice 1 | **ACCEPT** |
| Section 3: rule for the remaining cases | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-23, 11:01 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve |
| Scope of signature | This decision only. It does not merge any PR, authorize the DF-14 fix, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Question A: choice 1, accept and record

Every row of table A is accepted, including `wasm`. A value that is evaluated must also be checked.

These programs contain an error that the compiler reports when the same value is read elsewhere. They compiled only because the value was ignored. "No newly rejected program" in `OD-LEX-00-01` section 2.4 protects correct programs, not these.

- Record it in `CHANGELOG.md`: a value matched with only a `_` arm is now evaluated and checked like any other expression.
- Add one negative test for each diagnostic in table A, and one for `wasm`.

## 2. Question B: choice 1, constant indexes stay unbound

This replaces rule 3 of `OD-LEX-HF5-PLACE-01`:

> Bind every index from left to right, except a constant index. A constant index is a literal, a negation of a constant index, or `+`, `-` or `*` of two constant indexes.

This is the same set that `fold_constant_index` accepts in `src/semantic_gate/arrays.rs`. Name that function in a comment, so that the two sets stay equal. The old rule moved a compile error to runtime, which was not intended.

**Prototype results**

| Matched value, literal arms and `_` | `95b5c81` | Old rule 3 | New rule 3 |
|---|---|---|---|
| `a[-1].n`, `a[1 + 5].n` | `IndexOutOfBounds` | Runtime 1001 | `IndexOutOfBounds` |
| `a[1 - 1].n`, `a[-0].n`, `a[0 * 7].n` | Correct | Correct | Correct |
| `a[0 / 7].n`, `a[k + 0].n` | Correct | Correct | Correct |
| `a[9223372036854775807 + 1].n` | Runtime 1001 | Runtime 1001 | Runtime 1001 |

Full test suite: 1,448 passed, 0 failed, 5 ignored. MOD-01 `verify` PASS, with no changed record. Add each row as a test.

## 3. Remaining cases

**No owner question is needed** when LEX-HF-5 newly rejects a program whose matched value is also rejected in an ordinary `let` or expression statement on `95b5c81`. Add a test and list it in the PR body.

**Still stop and ask** when a program without such an error is rejected, a result changes outside the approved deltas, or a MOD-01 record changes.

**Known limit, not fixed here:** `match zz` with only a `_` arm still compiles when `zz` is an undefined variable. It has no effect at runtime. P0-3 must check every matched value; add this to the RFC. Do not extend LEX-HF-5 for it.

After these changes, run the final checks and open the PR. This decision does not authorize the merge.

*End of decision.*
