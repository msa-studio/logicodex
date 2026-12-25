# Owner decision — P0-2: constants as array lengths

**Decision ID:** `OD-LEX-BC-P02-04`
**Date drafted:** 2026-12-25
**Answers:** `docs/architecture/lex-bc-p02-fixed-array-constant-length.md` (PR #250)
**Addressed to:** implementation agent (Awang)
**Base checked:** `5344f35` (head of PR #250)
**Extends:** RFC P0-2; amends one RFC sentence (section 3)
**Commit this file verbatim as:** `docs/governance/lex-bc-p02-owner-decision-array-length-20261225.md`, in the array-length PR

## Owner approval

| Item | Owner entry |
|---|---|
| Section 1: order, DF-9 first | **ACCEPT** |
| Section 2: accepted forms and range | **ACCEPT** |
| Section 3: one evaluator in `hir`, RFC amendment | **ACCEPT** |
| Section 4: AST, HIR and diagnostics | **ACCEPT** |
| Section 5: the truncated literal length | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-25, 10:54 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve |
| Scope of signature | This decision only. It does not merge any PR or authorize Stage 2, Stage 3 or P0-5. |

---

## 1. Order

DF-9 comes first, then this card, then the Stage 1 report. DF-9 closes a wrong result that gives no error. This card only adds a form that is rejected today. Both stay in Stage 1.

---

## 2. Accepted forms and range

In `[T; N]`, the length is an integer literal, one constant name, or `module.NAME` for a `public` constant of a directly imported module. An expression such as `[T; N + 1]` stays rejected; write `const M: I64 = N + 1;`.

- The constant has any integer type. Its value must be from **0** to **4294967295**.
- Zero is allowed because `[I64; 0]` compiles today, and a constant must behave like the same literal. This corrects the note and the earlier review, which said 1.
- The local-name rule does not apply: a runtime local is never a length. If a local has the constant's name, the length still means the constant.
- `[T; N]` and the same array written with the literal are one type.
- A `public` type may use a private constant as a length. The value is part of the type, and the name is not exposed.

---

## 3. One evaluator

Accept the note's proposal. `src/hir/const_eval.rs` does the ordering, cycle detection, arithmetic and range checks, and returns a value or a typed error with its span. It creates no diagnostics. `semantic_gate/constants.rs` and `lower_type` both call it. The present arithmetic in `semantic_gate/constants.rs` moves there and is not copied.

**RFC amendment.** In P0-2, "It is evaluated by `semantic_gate`" becomes: "It is evaluated by one evaluator in `hir`. `semantic_gate` checks every constant and reports its errors. Lowering reports an error only when the value is needed as an array length."

**Reported once.** If a constant fails and is used as a length, lowering reports the error at the constant and lowering fails there. `semantic_gate` does not run after a failed lowering, so no flag between the two is needed.

No new dependency edge, and no change to the module cycle baseline.

---

## 4. AST, HIR and diagnostics

- Add `ArrayNamed { element, module, name }` to `ast::Type` and `hir::TypeAst`. `Type::Array` and `TypeAst::Array` do not change.
- Resolve the name in the module that writes the type, also inside a generic body.
- A constant that is not an integer, or is outside the range, gives one new catalog key in both languages, at the use. Unknown, private and not-imported names use the existing constant messages.
- Every existing record stays byte-identical. New programs go into tests, not into the corpus, so no successor baseline is needed.

---

## 5. The truncated literal length

`[I64; 4294967296]` compiles today, and codegen cuts the length to 32 bits. Reject a literal length above 4294967295 in this card, with the same message. This newly rejects a program that is already broken. List it in the CHANGELOG. P0-4 adds `[v; N]`, which would make the defect reachable with real storage.

---

## 6. Tests

Compile and run, in the root and in a module: a local, a parameter, a return type, a struct field, a nested array, `STR` elements, and a generic function body. Use a constant declared after its use, a constant built from another module's constant, and lengths 0 and 1. Compare each with the literal form. An index equal to the length is rejected at compile time, as with a literal.

Limit 600 changed source lines. Stop for review when the PR is open.

*End of decision.*
