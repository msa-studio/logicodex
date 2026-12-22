# Owner decision — LEX-HF-3 qualified generic enums in imported modules

**Decision ID:** `OD-LEX-HF3-IMPORTED-ENUM-01`
**Date drafted:** 2026-12-22
**Answers:** `OWNER-QUESTION-LEX-HF3-IMPORTED-GENERIC-ENUM-20261222.md`
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `e7cea2f7969c915c465bc0270b660200466a20cd` (LEX-HF-2, PR #231)
**Clarifies:** `OD-LEX-HF3-SPAN-ENUM-01` section 2.2
**Commit this file verbatim as:** `docs/governance/lex-hf3-owner-decision-imported-generic-enum-20261222.md`, on the HF-3 branch, before the next source change

## Owner approval

| Item | Owner entry |
|---|---|
| Sections 1 to 4 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 17:14 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to record his permission |
| Scope of signature | This decision only. It does not merge any PR, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Answer: A

Reject the form with the existing identity:

| Code | Key | Parameters |
|---|---|---|
| `UnknownEnumVariant` | `hir.enum_variant_not_found` | `enum_name`, `variant` |

No new key, code or text.

**Reason.** An imported module already rejects `Option::None` this way. Its variant lookup does not contain generic enums, because imported modules do not take part in monomorphization. `Option::Some(5)` is the same lookup with a payload, so it gets the same answer. This is row 2 of the table in `OD-LEX-HF3-SPAN-ENUM-01` section 2.2: "exists" means found by the lookup that `lower_enum_variant_expr` uses, in the module being lowered.

`hir.module_unsupported_construct` was considered and not chosen. Its text says a module supports only `function` definitions, which would confuse an author whose module contains only functions.

## 2. Required results

Reproduced on the base commit:

| In an imported module | Today | Required |
|---|---|---|
| `print Option::Some(5);` | Prints `0` | Rejected, section 1 |
| `match` arm `Option::Some(x)` | Arm dropped; `_` runs | Rejected, section 1 |
| `print Res::Good(5);`, with `Res` declared only in the root file | Prints `0` | Rejected, section 1 |
| `match` arm `Res::Good(x)`, with `Res` declared only in the root file | Arm dropped; `_` runs | Rejected, section 1 |
| `Option::None` | Already rejected | Unchanged |
| `Some(5)`, `None` and `match` on `Option<I64>` | Works | **Unchanged.** `core.option` and `core.result` depend on it |
| A generic enum or generic function declared in the module | Already rejected | Unchanged |

- A construction uses the real span of `Expr::EnumConstruct`. A match arm follows `OD-LEX-HF3-SPAN-ENUM-01` section 1.
- The root file does not change. `Option::Some(5u64)` there still works.
- If the enum is a known plain enum, the payload message from section 2.2 still applies.

## 3. Acceptance

- One negative test for each of the first four rows, checking code, key, parameters and, for construction, a real span.
- Positive controls: the `core.option` and `core.result` tests, and `Option::Some(5u64)` in a root file.
- `cargo test --locked`, `make quick` and `make integrity` pass. `mod_bc_baseline.sh verify` passes without a successor baseline.
- No existing test needs a change. The review instrumented both fallbacks, and none of the 1,381 tests reaches them.
- The PR body notes that the message is correct but not very helpful for `Option::Some`, and that the form becomes usable with module completeness (FUT-27).

## 4. Next step

Continue from checkpoint `964e2df`: this decision, the failing tests, the fix, then open the HF-3 PR.

**For any further form of this kind in HF-3:** if a variant is not found by the lookup of the module being lowered, use section 1 without asking.

Defects outside accepted-and-dropped forms do not go into this PR. Report them separately.

*End of decision.*
