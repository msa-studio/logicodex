# Owner decision — DF-9: payload types that the compiler could not see

**Decision ID:** `OD-LEX-BC-DF9-01`
**Date drafted:** 2026-12-25
**Answers:** `OWNER-QUESTION: DF-9 accepted-program regression` (2026-12-25)
**Addressed to:** implementation agent (Awang)
**Base checked:** `be207658234b3f54a3075471edc544e57e99f510` (`main` after PR #250)
**Extends:** RFC P0-1 (DF-9) and its section 7.1
**Commit this file verbatim as:** `docs/governance/lex-bc-df9-owner-decision-payload-type-20261225.md`, in the DF-9 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: choice B, by correct type inference | **ACCEPT** |
| Section 3: `Ok` and `Err` without an annotation | **ACCEPT** |
| Section 4: a payload type that stays unknown | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-25, 10:54 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve |
| Scope of signature | This decision only. It does not merge any PR or authorize Stage 2, Stage 3 or P0-5. |

---

## 1. Answer: choice B, with one part of A

`Some(u())`, `Some(x[0])` and `Some(1 + x)` keep working. `Ok(u())` without an annotation becomes an error.

No compatibility path and no second ABI is needed. The cause is not the representation. Monomorphization does not know the type of these payloads, or gets it wrong, and falls back to `I64`. The scalar form hid that.

The base already gives a wrong result for the same reason: with `x: [U64; 1]` holding 9223372036854775807, `Some(x[0])` reads back as -1.

---

## 2. Infer the real payload type

In `Monomorphizer::walk_expr` (`src/hir/walk.rs`):

| Expression | Today | Required |
|---|---|---|
| `x[i]` | unknown | the element type of `x` |
| `[a, b]` | unknown | an array of the first element's type and the literal's length |
| `1 + x`, an untyped integer literal on the left | `I64` | the type of the right side, when it is known |
| Call of a known function without a return type | unknown | `Unit` |
| Struct constructor `Pt(1, 2)` | unknown | the struct |

The payload then selects its ordinary instance: `Option<U8>`, `Option<Unit>` and so on.

**Checked with a prototype** of all rows except the array literal, on the base and before any ABI change:

- `Some(u())`, `Some(x[0])` and `Some(1 + x)` compile and give the same results as today.
- `Some(x[0])` over `U64` now gives the correct value.
- In the full suite, 1,648 tests pass and 5 fail. One is the `Ok(u())` test of section 3. The other four check source line numbers that the prototype moved.

A generic call such as `id(x[0])` becomes accepted for the same reason. That is allowed; list it in the CHANGELOG. Struct constructors as arguments were recorded for P0-4; that finding closes here if the test passes.

---

## 3. `Ok` and `Err` without an annotation

`let r = Ok(5);` stays accepted and means `Result<I64, I64>`.

`let r = Ok(true);` is rejected today with `hir.generic_type_not_inferred`, because `E` is unknown. The same rule now applies to every payload that is not `I64`. Two forms were accepted only because their type was unknown, and are now rejected with that message:

| Program | Write instead |
|---|---|
| `let r = Ok(u());` | `let r: Result<Unit, I64> = Ok(u());` |
| `let r = Ok(x[0]);` with `x: [U8; 1]` | `let r: Result<U8, I64> = Ok(x[0]);` |

Both replacements compile and run today. `Err` follows the same rule. Add these rows to RFC section 7.1. In `tests/lex_hf1_storage_unsigned.rs`, `unit_argument_and_enum_payload_stay_inside_their_slot` gets the annotation; its expected result does not change.

---

## 4. A payload type that stays unknown

If the type is still unknown, for example for a value received from a channel, report `hir.generic_type_not_inferred` at the expression. Never fall back to `I64`, and never report a `TypeMismatch` that shows internal types.

If you find such a program that compiles today, first infer its type if the information is available at that point. If it is not, list the program in the PR body and in section 7.1 and continue. A **repository** program (`lib/`, `examples/`, corpus) that becomes rejected is still a stop.

---

## 5. Tests and limits

Each row of section 2 is compiled and run, in the root and in an imported module, at the limits of `U8`, `I8`, `U64` and `I64`, with and without an annotation; both must give the same output. Also a nested field `q.p.x`, an element of an unannotated array, and `match Some(x[0])` directly.

The inference change may be its own PR before the ABI change if the DF-9 PR passes 600 source lines. All other DF-9 rules stay as given.

*End of decision.*
