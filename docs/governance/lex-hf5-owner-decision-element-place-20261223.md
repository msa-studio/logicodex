# Owner decision — LEX-HF-5: keep an array element as a place

**Decision ID:** `OD-LEX-HF5-PLACE-01`
**Date drafted:** 2026-12-23
**Answers:** the LEX-HF-5 owner question on `match a[0].n` and `PartialMoveNotSupported`
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `95b5c8193e66fbfb8472a3e8e795385b414d5f39` (LEX-HF-6, PR #234). Commit `91f82bc` is not on the remote, so the repair was built on this base from patch 1 of your first question.
**Extends:** `OD-LEX-00-01`, `OD-LEX-HF5-STORAGE-01`
**Commit this file verbatim as:** `docs/governance/lex-hf5-owner-decision-element-place-20261223.md`, in the LEX-HF-5 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Section 1: choice 1, repair | **ACCEPT** |
| Section 2: rules, including the bounds-check delta | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-23, 10:20 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve |
| Scope of signature | This decision only. It does not merge any PR, authorize the DF-14 fix, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Choice 1: repair

Choice 2 is rejected. `OD-LEX-00-01` section 2.4 already requires "no newly rejected program", and reading one field does not move the struct.

## 2. Rules

When the matched value is read more than once:

1. **Field and index accesses stay a place.** Do not bind the element or the struct.
2. **Bind the root** when it is not a variable, as in `mk().t`.
3. **Bind every index that is not a literal**, from left to right. This includes a plain variable: in a path with several indexes, a later index may change it through `INOUT`.
4. **Each temporary has its own reserved name.** No user name may collide with one.
5. **With only a `_` arm**, evaluate the place once and bind nothing, except an array literal.

**Accepted compatibility delta:** `match a[k].n` with only a `_` arm now checks bounds. An invalid `k` stops with runtime ID 1001. Before, the value was never read and the program continued. Record this in `CHANGELOG.md`.

The change stays in `src/hir/lowering/matching.rs`: no HIR shape, diagnostic or codegen change, and no MOD-01 record change.

## 3. Evidence

A prototype of these rules, together with the arm-scope rule of `OD-LEX-HF5-STORAGE-01` section 3:

| Program | `95b5c81` | Prototype |
|---|---|---|
| Your reproduction, `a[0].n` | `1` | `1` |
| `a[1].t`, two text arms, `a[1].t` read again afterwards | Correct | Correct |
| `a[i()].n` and `a[i()].t`, two literal arms | `i` runs twice | Once |
| `a[i()].n`, only `_` | `i` never runs | Once |
| `a[nx(k)].n`, where `nx` adds 1 to `k` through `INOUT` | Stops with 1001 | Correct arm, `k` = 1 |
| `mk().t` and `mk().n` | `mk` runs twice | Once |
| `a[k].n`, `k` out of range, only `_` | Continues | Stops with 1001 |
| `a[i % 2].n` in a loop of 3,000,000 turns | Correct | Correct |

Full test suite on this base: 1,448 passed, 0 failed, 5 ignored. MOD-01 `verify` PASS, with no changed record.

The prototype is evidence, not the required code. Rule 3 for several indexes could not be run: the parser does not accept `b[i][j]` as a matched value today. Keep the rule, because P0-7 adds that form.

## 4. Tests to add

Every row of the table in section 3, with one Malay twin for the reproduction. Your existing 26 tests stay.

## 5. Limits

- The other requirements for LEX-HF-5 do not change.
- If a later case follows these rules and stays within `matching.rs`, fix it, add a test and list it in the PR body. No owner question is needed.
- Stop and ask if a program that compiles on `95b5c81` is still rejected, except the approved arm-scope change, or if a MOD-01 record changes.
- This decision does not authorize a merge.

*End of decision.*
