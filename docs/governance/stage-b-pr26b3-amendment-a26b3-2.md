# Logicodex Stage B — PR-26b-3 Owner Amendment (A26b3-2)

**Date:** 2026-12-06
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-pr26b3-amendment-a26b3-2.md` on `feat/stage-b-pr26b3-numeric-20261206`. It must be committed before any `src/hir.rs` change.
**Responds to:** `pr26b3-contextual-codegen-stop-20261206.md` (Q26B3-S1)
**Amends:** A26b3-1, Q26B3-1 "Implementation boundary" and the file scope
**Verified base:** `origin/main = 39ef50f` (static reading; nothing built on the review host)

---

## 1. Diagnosis: this is a HIR typing defect, not a codegen defect

`src/hir.rs:2650` `binary_type`:

```rust
_ if left == right => left,
_ => right,
```

When the operand types differ, HIR types the binary expression with the **right** operand's type. In `v + 10` (v: U8), the literal on the right is `I64` (`literal_type`), so the expression is typed `I64`. Codegen then wraps the result to `expr.ty` (`codegen.rs:1964/1988` → `wrap_to_width`), giving 260, and `260 == 4` is false. Codegen is correct for the type it is given.

Corollary: `10 + v` is typed `U8` today. The rule is asymmetric, and it contradicts A26b3-1 Rule A item 2 (the non-LPE operand's type wins), which the gate now enforces. Rule A has two halves. The gate **checks** it, but HIR **assigns** expression types, and codegen uses HIR's types. A26b3-1 wrongly assumed the HIR half already held, and its stop condition fired as designed.

## 2. Q26B3-S1 decision: **fix in PR-26b-3, in `src/hir.rs` only.** None of the three offered options is taken as worded.

- Option 1 (a separate PR) is not taken. It would merge a gate that certifies `U8` semantics while HIR computes `I64`, so `check` and runtime would disagree on `main`.
- Option 2 is taken in corrected form. The change is to HIR typing, and **`src/codegen.rs` stays protected.**
- Option 3 is rejected. The direct pre-narrowing evidence stays.

## 3. Authorized change (bounded)

`src/hir.rs`, typing only:

1. **Binary operands (Rule A item 2).** `binary_type`, together with its call site(s), gives the result type as follows:
   - equal types → that type;
   - exactly one operand is an LPE (as defined in A26b3-1) and the other has integer type `T` → `T`;
   - both operands are LPEs → `I64`, unless item 2 below applies;
   - every other mismatch keeps today's behaviour. The gate rejects those cases, so they never reach codegen.

   The LPE operand node itself is also retyped to `T`, so that codegen emits the constant at that width.
2. **Contextual LPE (Rule A item 1).** Where HIR lowering already has the expected type of a value-flow site from A26b3-1 Q26B3-2 (typed `let`, assignment to a typed place, `return`, call argument with a known signature, constructor or payload field, array literal element), an LPE subtree is retyped to that integer type `T`, including its interior nodes. The tree is then evaluated in `T`, so `let a: I8 = (100 + 100) / 2` is `-28`.

   If a site does not have the expected type available without restructuring lowering, **do not restructure**. List the site in the PR body with a failing-semantics probe, and stop for an owner decision.
3. **No other `hir.rs` change.** No grammar, AST shape, `HirExpr` shape, name resolution or lowering control-flow change. `literal_type` keeps `I64` as the context-free default (NU-2).

**Still protected:** `src/codegen.rs`. If codegen needs any change after HIR types are correct, stop and report.

## 4. Single semantics: agreement test (required)

Add `tests/numeric_contextual_agreement.rs`. For every program in the contextual-width evidence set, plus all Q26B3-5 table rows that are accepted, it asserts that the type the gate computes for each LPE node equals `HirExpr.ty` on that node. Expose the gate computation as a `pub(crate)`/test helper if needed. This prevents the gate and HIR from drifting apart again.

## 5. Required evidence (in addition to A26b3-1)

Native, with the Linux x86_64 guard. Each case is checked by a direct comparison before any narrowing **and** by store-then-cast:

| Case | Expected |
|---|---|
| `v: U8 = 250; v + 10 == 4` | true |
| `v: U8 = 250; 10 + v == 4` | true (symmetry) |
| `v: I8 = 127; v + 1 == -128` | true |
| `v: U8 = 200; (v + 100) / 2 == 22` | true |
| `v: U8 = 16; v << 4 == 0` | true |
| `let a: I8 = (100 + 100) / 2` → `a == -28` | true (item 2 of §3) |
| `let a: U8 = 200 + 100` → `a == 44` | true |
| `v: U16 = 65535; v + 1 == 0`, and the same for `U32` | true |

Before applying the fix, record in the PR body that `10 + v == 4` passes and `v + 10 == 4` fails on the unfixed branch. That confirms this diagnosis.

## 6. File scope delta

Added for PR-26b-3: `src/hir.rs` (`binary_type`, its call site(s), and LPE retyping at the value-flow sites in §3 only) and `docs/governance/stage-b-pr26b3-amendment-a26b3-2.md`. Everything else follows A26b3-1.

## 7. Stop conditions (added)

1. Any `src/codegen.rs` change is needed.
2. A value-flow site lacks the expected type in HIR lowering, as described in §3 item 2.
3. The agreement test finds any mismatch the fix cannot remove.
4. Any previously passing numeric, P0, matrix or integration test changes result, other than the intended contextual-width evidence.
