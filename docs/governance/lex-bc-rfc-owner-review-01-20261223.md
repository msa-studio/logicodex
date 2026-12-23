# Owner review 01 — LEX-BC RFC (PR #236): changes requested

**Decision ID:** `OD-LEX-BC-RFC-R1`
**Date drafted:** 2026-12-23
**Reviews:** `docs/architecture/rfc-lex-bc.md` at `9c7ef82`, base `472125c72688c4ef64c2a1d78c5f753a20b6f724`
**Addressed to:** implementation agent (Awang)
**Commit this file verbatim as:** `docs/governance/lex-bc-rfc-owner-review-01-20261223.md`, in PR #236

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: required changes | **ACCEPT** |
| Section 3: array fill `[v; N]` added to P0-4 | **ACCEPT** |
| Section 4: answers to the RFC's decisions | **ACCEPT** |
| Section 5: when the RFC is approved | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-23, 14:11 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve, including section 3 |
| Scope of signature | This review only. It does not approve the LEX-BC RFC, merge any PR, authorize the DF-14 fix or authorize LEX-BC implementation. |

---

## 1. Result

**Changes requested.** The RFC follows the signed decisions, keeps the cap of eight and authorizes nothing by itself. The points below are gaps in the design, not disagreements with its direction.

**Checked at `9c7ef82`:** documentation only, four files. `OD-LEX-BC-03` and the LEX-00 report match the originals byte for byte. The four programs marked "compiles" in section 5 give the stated output. The variant counts in section 6.2 are correct. `make quick` passes. Hosted CI and `make integrity` were not checked.

---

## 2. Required changes

### 2.1 Where exhaustiveness is checked

The RFC says `semantic_gate` is the sole Meaning Authority and that P0-3 checks missing, repeated and unreachable arms. It does not say how. Today `src/hir/lowering/matching.rs` turns `match` into an `if` chain **before** the gate, so the gate never sees the arms.

State the mechanism. Recommended: an additive `StmtAst::Match` and its HIR node, checked by `semantic_gate` and lowered afterwards. A check inside HIR lowering would move meaning out of the gate and is not accepted.

### 2.2 `MatchArm` has no span

`ast::MatchArm` holds only `pattern` and `body`. A repeated or unreachable arm needs the position of that arm. Add `span` to `MatchArm` in the LEX-D8 list, since no later card may break the API. Check `GenericVariant` and `Param` for the same need, and record the result.

### 2.3 Expression positions

LEX-D8 adds spans to 13 statements. 30 of the 33 `ast::Expr` variants also have none, so an error can point only to its statement. P0-7 now allows a statement to cover several lines inside brackets, and section 1 rule 5 promises "the right line".

Choose one method, with its cost and baseline effect: spans on expressions in the LEX-D8 card, an additive located-expression form, or a stated limit. If it is a limit, show the diagnostic for an error on the third line of a call.

### 2.4 DF-9 is ordered before the layout it uses

P0-1 says `Option<I64>` uses "P0-3's layout", but section 8.2 puts DF-9 before P0-3. State that DF-9 uses the generic tagged representation that exists today for types such as `Option<U64>`. State also whether P0-3 changes that layout again, and list the records that would then change twice. If it would, propose the better order.

### 2.5 Containers of text

The exit workload needs a vector and a map with owned text. `[STR[8]; 2]` is rejected today, and section 10 defers arrays of text to P1. So `FixedVec<STR[8], N>` cannot be instantiated.

State this limit in P0-4 and in section 5.5. The workload uses a struct that holds the text; arrays of such a struct work today. Name the diagnostic for the direct form.

### 2.6 Smaller corrections, same revision

- **Line endings.** The examples write `begin digits += 1 end`. The rule covers only a line ending. State that the word that closes a block also ends the statement before it. Malay forms already accept this on the base; `print 1 end` does not.
- **Views.** State what reading an Affine element through a view does, and that `replace` and `swap` work through a `UBAH` view only.
- **P0-8 timing.** It is the first capability card, so the glossary needs owner approval before that card starts. Say so in section 8.2.

---

## 3. Owner decision: array fill `[v; N]` in P0-4

**Problem.** The RFC defines `FixedVec<T, const N>` but gives no way to create one for any `N`. An array literal must list every element, `[0; 4]` is rejected, and a `let` needs an initializer. A library could not provide a constructor, and a 64-element buffer needs 64 written values. The vector and map workload cannot be proved in a reusable form.

**Decision:** add the fill form to P0-4.

- `[v; N]` makes an array of `N` elements. `N` is a bounded constant expression or an integer parameter.
- `v` is evaluated once, then copied into each element.
- `v` must be Copy, or the literal `None`, whose type comes from the expected type. Any other Affine value is a compile error, because one owned value cannot fill two places.
- The syntax is the same in Malay and English.
- An additive `Expr` variant; no new runtime ID.

This keeps eight capabilities. Expect about one card inside P0-4.

---

## 4. Answers to the RFC's decisions

| RFC section 14 | Answer |
|---|---|
| 1. Approve the RFC | Not yet; see section 5 |
| 2. LEX-D8 list, including `MatchPattern` and `ItemAst` | Accepted, with 2.2 and the outcome of 2.3 |
| 3. Additive `DiagnosticCode` variants | Accepted in principle; takes effect with RFC approval |
| 4. Glossary | Separate decision, before the P0-8 card |
| 5. `Option<I64>`/`Result<I64, I64>` as `SPAWN` arguments | Reject them after DF-9, as recommended. `Option<U64>` is already rejected with a message for actor boundaries; use that diagnostic, not a new one. |
| 6. Card estimate | Accepted as an estimate: 27 to 43 before section 3 |

---

## 5. When the RFC is approved

- Revise PR #236 and keep it marked PROPOSED.
- RFC approval waits for the owner's decision on the LEX-HF-7 design. That design decides what struct places and array elements store, which P0-3, P0-4 and P0-5 build on.
- No LEX-HF-7 branch is on the remote at this date. Its failing tests and two-page note are the next priority.
- After the LEX-HF-7 decision, check sections 4, 6.5 and 8 of the RFC against it and send the final revision.

This review does not authorize a merge, LEX-BC implementation or the DF-14 fix.

*End of review.*
