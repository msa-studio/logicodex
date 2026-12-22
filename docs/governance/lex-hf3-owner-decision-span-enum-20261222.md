# Owner decision — LEX-HF-3 source spans and enum payloads

**Decision ID:** `OD-LEX-HF3-SPAN-ENUM-01`
**Date:** 2026-12-22
**Answers:** `OWNER-QUESTION-LEX-HF3-SPAN-ENUM-20261222.md`
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `e7cea2f7969c915c465bc0270b660200466a20cd` (LEX-HF-2, PR #231)
**Amends:** `OD-LEX-HF3-FORMS-01` sections 4 and 5
**Commit this file verbatim as:** `docs/governance/lex-hf3-owner-decision-span-enum-20261222.md`, on the HF-3 branch, before the next source change

## Owner approval

| Item | Owner entry |
|---|---|
| Sections 1 to 4 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 16:04 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to provide the solution and record his acceptance |
| Scope of signature | This decision only. It does not merge any PR, approve the LEX-BC RFC, decide LEX-D8 or authorize LEX-BC implementation. |

---

## 0. Answers

| Question | Choice |
|---|---|
| Decision 1, spans | **B, bounded.** `Span::unknown()` is allowed only where the AST has no span to give. No AST change. |
| Decision 2, enum payloads | **Neither C nor D.** Reject the form in HF-3 with two existing messages. No new key. |
| Added by this decision | A payload pattern on a plain enum in `match` is also dropped silently. Reject it too (section 2.3). |

---

## 1. Spans

### 1.1 Rule

Choose the span in this order:

1. the span of the rejected item itself;
2. the span of the nearest enclosing expression, statement or declaration that has one;
3. `Span::unknown()`, only if neither exists.

Never report the position of a neighbouring statement, and never build a position from other data. No position is better than a wrong one.

### 1.2 Where case 3 is allowed

Only for a rejected item outside every function, actor or other declaration that has a span, and only when the item has no span of its own. On the base commit these AST statements have none:

- `Use`, `HardwareDecl`, `EnumDecl`, `Service`
- `HardwareZone`, `UnsafeBlock`, `While`, `Loop`, `For`, `Block`, `Match`
- `ExprStmt`, `IndexAssign`

Inside a function or actor, a real span is still required.

### 1.3 Tests

- The two failing cases keep their checks for code, key and parameters. Their span check becomes "equals `Span::unknown()`", with a comment naming this decision. When spans are added later, these tests will fail and must then be tightened.
- Add one case each for a rejected item without its own span inside top-level `hw_unsafe`, `while`, `loop` and `match`.
- Add the same item inside a function for at least `use` and `enum`, asserting a real span.

### 1.4 Why not A

- `ast::Stmt` is on the frozen API list in `compiler-api-freeze.md`. Adding a field breaks outside code that builds these values or matches all their fields. That is LEX-D8, which is still open and must be decided once for the whole AST.
- The MOD-01 baseline records the AST of every corpus file. New fields would change `ast` records for files that use these statements. A text search suggests about 32 of 87. `OD-LEX-HF3-FORMS-01` requires no record to change.
- The benefit is small: a missing line number on forms the compiler has never supported.

Add the missing statement spans to the LEX-D8 proposal in LEX-00, and link them to DF-7, which already covers `0:0` spans.

---

## 2. Enum payloads

### 2.1 Confirmed behaviour

Reproduced on the base commit:

| Source | Today |
|---|---|
| `print Colour::Red(5);` with a plain enum | Accepted, prints `0` |
| `print Colour::Red(s());` | Accepted, prints `0`; **`s()` is never called** |
| `print Colour::Pink(5);`, no such variant | Accepted, prints `0` |
| `print Nope::X(5);`, no such enum | Accepted, prints `0` |
| `let k = Nope::X(5);` | Accepted |
| `match k begin Colour::Red(x) => ...` where `k` is `Colour::Red` | Accepted; **the arm is dropped and never runs** |

This is the same defect as DF-5, and in the last case the program takes the wrong path. It belongs in HF-3.

### 2.2 Constructing a value

The proposed text, "with a payload is not supported yet", would be wrong for an enum that does not exist. The catalog already covers both cases:

| Case | Code | Key | Parameters |
|---|---|---|---|
| Enum and variant exist, enum is plain, one or more arguments | `TypeMismatch` | `hir.generic_variant_payload_arity` | `expected` = `0`, `found` = number of arguments |
| Enum or variant does not exist | `UnknownEnumVariant` | `hir.enum_variant_not_found` | as today |

- A generic enum already gives the first message for a variant without a payload. A plain enum now behaves the same way.
- `Expr::EnumConstruct` already has a `span` field. Use it. A real span is required in every case, including at top level.
- Built-in plain enums such as `IoError` follow the same rule.
- `Colour::Red()` with empty parentheses stays accepted, as today.
- Generic enums keep their current rules and messages.
- Decide whether a variant exists with the lookup that `lower_enum_variant_expr` uses, or one that gives the same answers. Do not add a second list of enums that can drift from it.
- The check also covers unused generic functions and imported modules, like the rest of HF-3.

### 2.3 Matching a value

In `src/hir/lowering/matching.rs`, the last arm is `Tuple(_) | Variant { .. } => {}`. It drops the match arm.

- A `Variant` pattern with a binding on a plain enum uses the same two messages as 2.2, with `found` = `1`. The span follows section 1.
- The parser does not create `Tuple` patterns today. Make that arm an internal error with the bilingual header, not an empty block.

### 2.4 Impact

The review instrumented both fallbacks and ran all 1,381 passing tests and `check` on all 106 tracked `.ldx` files. None reaches either one. No existing test needs a change, and no baseline record should change.

No Malay text is added or changed. `ms.review.json` stays as it is.

---

## 3. Acceptance

- One negative test for each row in 2.1, and one with two arguments, checking code, key, parameters and span.
- Positive controls: `Colour::Red`, `Colour::Red()`, a payload-less `match` arm that runs, a generic enum value with a payload, and a generic `match` arm with a binding.
- One Malay/English twin for construction and one for matching.
- `cargo test --locked` with no failure, then `make quick` and `make integrity`.
- `mod_bc_baseline.sh verify` passes **without** a successor baseline.
- The PR body lists the case 3 spans as a known limitation.

Everything else in `OD-LEX-HF3-FORMS-01` stays the same.

---

## 4. Next step

Continue from checkpoint `93706a5`. Commit this decision, then the failing tests for section 2, then the fix. Stop and ask only if:

- an existing test or `.ldx` file must change beyond what the two HF-3 decisions name;
- a baseline record changes;
- another accepted-and-dropped form is found that no existing message describes.

If an existing message does describe it, use that message, add a test and list it in the PR body. No question is needed.

*End of decision.*
