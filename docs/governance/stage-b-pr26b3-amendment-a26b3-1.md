# Logicodex Stage B — PR-26b-3 Owner Amendment (A26b3-1)

**Date:** 2026-12-06
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-pr26b3-amendment-a26b3-1.md`, as the first commit on the PR-26b-3 branch.
**Erratum (2026-12-06, owner):** verification-method sentence reworded for version-reference hygiene (Q26B3-T1); meaning unchanged.
**Responds to:** `pr26b3-clarification-request-20261206.md` (Q26B3-1 … Q26B3-8)
**Verified base:** `origin/main = 39ef50f5be4a99ca8e5e0d55236fa97b17e946d7` (re-fetched).
**Verification method:** static reading only. The review host has an older LLVM than the crate needs (`llvm23-1`), so nothing was built here.
**Sequencing:** PR-26b-3 is inserted after PR-26b-2b. PR-25's entry gate becomes "PR-26b-2 **and** PR-26b-3 merged".

---

## 0. Root cause (found in source; wider than the request states)

Three independent leniencies in `src/semantic_gate.rs`:

1. **`types_compatible` (≈ line 3259):** `(self.is_integer_type(expected) && self.is_integer_type(actual))` makes **every integer type compatible with every other**, at every site that uses it. This is the main NU-3 hole.
2. **`value_type_against` (≈ line 620):** `implicit_integer_conversion` fires only when `is_explicit_integer_typed(value)`, i.e. for a `TypedInteger` literal or a `Cast`.
3. **`integer_operands_match` (≈ line 3124):** "Legacy integer operands keep their pinned lenient behaviour". Binary operands of different integer widths are accepted unless one side is explicitly typed. **The request's Q26B3-2 list leaves out binary operators**, so `i8_var + i32_var` would still pass after the proposed fix.

The NU-2 hole is separate. `check_integer_literal_fits` (`:2386`) runs only for `LiteralAst::TypedInteger`, and `hir.rs::literal_type` gives every unsuffixed `Integer(i64)` the type `I64`.

## Q26B3-1 — Unsuffixed literal interpretation: **Option A, specified exactly**

**Definition: literal-polymorphic expression (LPE).** An expression is an LPE when it is one of:

- an unsuffixed `LiteralAst::Integer`;
- `Negate` applied to an LPE;
- `Add`/`Sub`/`Mul`/`Div`/`Mod`/`BitAnd`/`BitOr`/`BitXor`/`ShiftLeft`/`ShiftRight` with both operands LPEs.

**Rule A:**

1. An LPE in a position with an **expected integer type `T`** takes type `T`. The value-flow sites are listed in Q26B3-2.
2. An LPE that is one operand of a binary operator, where the other operand is a non-LPE of integer type `T`, takes type `T`.
3. Otherwise an LPE is `I64` (NU-2 default). This includes `let x = 5`, which binds `I64`.
4. Every unsuffixed literal inside an LPE is range-checked against the type the LPE took. **Negation is folded first**: `Negate(Integer(n))` is checked as the value `-n`. So `let a: I8 = -128` is accepted, while `-129` into `I8` and `-1` into `U8` are rejected.
5. An LPE in a **float** context is not converted. The existing int/float mismatch rules apply unchanged; NU-3 forbids that conversion.
6. Folded constant-expression overflow (`let a: U8 = 200 + 100`) is **not** checked by this amendment. Each literal fits, and runtime wrap semantics apply. NU-2 is about literals. A folding rule would be new semantics, which this amendment does not authorize.
7. An unsuffixed literal larger than `i64::MAX` is a lexer matter (`Integer(i64)`) and stays as it is. Values that large must be written with a suffix (`18446744073709551615u64`).

**Implementation boundary:** the gate computes this contextual type itself. HIR keeps `literal_type` = `I64`; **no change** to `src/hir.rs`, the parser or codegen. Codegen already lowers these programs today, and this amendment only adds rejections. If implementing Rule A turns out to need a HIR or codegen change, stop.

Option B is rejected: 17 prototype files, including 11 of the 12 numbered examples, would be rejected, for no soundness gain over Option A.

## Q26B3-2 — Coverage: **yes, every value-flow site and every integer binary operator**

NU-3 is enforced (exact integer type equality after resolving aliases, except where Rule A applies) at:

1. `let` with a declared type, and assignment to a local, a parameter, a struct field, an array element (`xs[i] = v`) and a `UBAH`/`INOUT` place;
2. call arguments (user functions, externs, stdlib), checked against the frozen signature types;
3. `return` against the declared return type;
4. struct constructors, and `Some`/`Ok`/`Err` payloads against the instantiated payload type;
5. array literal elements against the element type;
6. channel send payloads;
7. generic instances, after monomorphisation, against concrete types;
8. **binary operators.** Arithmetic (`+ - * / %`), comparison (`== != < <= > >=`) and bitwise (`& | ^`) require both operands to have the same integer type. **Shift amount (`<< >>`) also requires the left operand's type**; there is no special shift rule in Stage B, and the existing rule applies.

**Not covered (unchanged):**

- the array **index** operand, which keeps its existing "any integer type" rule; an index is not a value conversion;
- `Unknown` types. `types_compatible` keeps the wildcard for `Unknown`. HIR gives a call `callable_return(callee)` and only falls back to `Unknown` when the callee has no registered return type. The PR body must **list every source form that still produces an `Unknown` integer flow**. If any user-declared function call produces `Unknown`, stop.

Explicit casts keep the NU-3 wrap and truncate semantics.

**Removal:**

- delete the integer↔integer clause in `types_compatible`;
- delete the `is_explicit_integer_typed` restriction in `value_type_against` and `integer_operands_match`;
- remove the "legacy lenient" comment;
- the transitional `Option`/`Result` I64 scalar-ABI clause stays, because it is a separate pinned contract.

## Q26B3-3 — Identity for value flow: **`semantic_gate.implicit_integer_conversion` / `TypeMismatch`, unchanged**

Use this key at every Q26B3-2 site 1–7, with a real span (the value expression). Its English and Malay templates do not change, and no new key or code is added.

**Binary operand mismatches (site 8)** use the existing binary-operator diagnostic (`push_binary_operator_error` with `label::MATCHING`), exactly as explicit-typed mismatches do today. They do not use `implicit_integer_conversion`.

## Q26B3-4 — Literal range: **yes**

The key is `semantic_gate.literal_out_of_range` with code `LiteralOutOfRange` and the existing template:

- `value` is the folded value (negative when there is a `Negate`);
- `type` is the contextual type;
- the span is the literal, or for `Negate` it runs from the minus sign to the literal.

## Q26B3-5 — Binary expressions: **Rule A items 2–3. The request's recommendation is not accepted.**

"Use the existing numeric common-type authority" is not usable here: for integers, the existing authority **is** the lenient rule this PR removes. The binding examples are:

| Source | Result |
|---|---|
| `let a: I8 = x8 + 1` (x8: I8) | accept; `1` takes `I8` |
| `let a: I8 = x8 + 300` | reject `literal_out_of_range` (300, I8) |
| `x8 + x32` | reject, binary MATCHING |
| `let a: U8 = 100 + 50` | accept; LPE takes `U8` |
| `let a: U8 = 200 + 100` | accept (no folding, item A6) |
| `let b: I32 = x8 as I32 + 1` | accept |
| `if u8v > 100` | accept; `100` takes `U8` |
| `let n = 5; let a: I8 = n` | reject `implicit_integer_conversion` (`n` is `I64`) |
| `x64 << 3` | accept; `x8 << x64` reject |
| `let f: F64 = 1` | unchanged from today's int/float rule |

The `let n = 5` row is intentional. Under NU-2 a binding without a type annotation is `I64`, and context does not reach back to it.

## Q26B3-6 — Corpus process: **mandatory, with pre-authorized mechanical migration**

1. **Survey again with the complete rule.** The prototype survey covered literal typing only, not removing the `types_compatible` integer clause or the binary-operand rule. Use the full rule over `lib/**`, `examples/**`, `tests/**` (all `.ldx` and inline sources in `tests/*.rs`). Exclude the two invalid probes. **Run the full test suite to completion** on the patched compiler. The current "tests [UNVERIFIED]" status is not accepted.
2. Classify every newly rejected item:
   - **(a) intended**: it was relying on the NU-2/NU-3 defect;
   - **(b) unintended**: the rule over-reaches. Any (b) item is a stop condition.
3. **Pre-authorized for (a)** in `lib/**` and `examples/**`: a mechanical fix that adds an explicit `as T` cast, a literal suffix or a type annotation, **with byte-identical stdout and the same exit code before and after**, proven by running each changed example natively before and after. List every change in the PR body. If a fix would change output, stop.
4. In `tests/**`: tests that pinned the lenient behaviour are inverted under SR-3 (`DEFECT-PIN-INVERTED`) and are not deleted. Inline test programs that relied on implicit conversion get the same mechanical fix as item 3.
5. `fuzz/**` stays protected. If the fuzz corpus or seeds depend on the old rule, stop and report.

## Q26B3-7 — P0 transition: **yes**

`P0-NUM-D1..D3` become rejection rows that assert the code and key from Q26B3-3/4. Keep the original fixtures as historical SR-3 pins with the `DEFECT-PIN-INVERTED` marker naming `NU-3-D1`. The meta-test `defects == ["P0-NUM-D1","P0-NUM-D2","P0-NUM-D3"]` (`tests/p0_type_checking.rs:601`) changes to expect an **empty** defect list, and the P0 document's status column is updated to match.

Add these rows:

- `P0-NUM-D4`: binary mixed-width operands rejected;
- `P0-NUM-D5`: `-128` into `I8` accepted and `-129` rejected;
- `P0-NUM-D6`: the `let n = 5; let a: I8 = n` rejection.

## Q26B3-8 — Structure: **one PR. The proposed 3a/3b split is not authorized.**

Enforcement without corpus migration leaves `main` red, since examples and tests start failing, so the two halves cannot merge separately. Use the blanket Stage B size exception, with its disclosures and two independent technical reviews.

## Required evidence beyond the corpus

Native tests (Linux x86_64 guard) proving that programs accepted under Rule A compute values in the contextual type. The patterns that today's mixed-width lowering could get wrong:

1. `let v: U8 = 200; if v > 100` takes the true branch (zero extension, not sign extension).
2. The same for `U16 = 60000 > 1000`, and for `U32` with its high bit set.
3. `let v: I8 = -128; v / 2 == -64`; and `let v: U8 = 200; v / 2 == 100`.
4. `let v: U8 = 250; v + 10` stored to `U8` gives `4` (wrap in the contextual type).

**If any of these fails, it is a pre-existing codegen defect. Stop and report it; do not fix it in this PR.**

## File scope

- **Allowed:** `src/semantic_gate.rs`; `lib/**` and `examples/**` (mechanical fixes per Q26B3-6 only); `tests/**`; `docs/architecture/stage-b-p0-type-checking.md`; `docs/governance/{stage-b-pr26b3-amendment-a26b3-1.md, stage-b-diagnostic-identities.json (span/trigger notes only, no new identities), nr2-message-classification.json (anchors only)}`; `CHANGELOG.md`.
- **Protected:** `src/hir.rs`, `src/codegen.rs`, the parser and lexer, `src/types.rs`, `src/layout.rs`, `src/semantic.rs`, `src/ffi/**`, `fuzz/**`, `dict/**` (no catalog change), the NU decision documents, `current-authority.md`, the roadmap, and earlier amendments.

## Stop conditions

1. Rule A needs a change outside `src/semantic_gate.rs`.
2. A corpus item is classified (b), or a mechanical fix changes output.
3. A user-declared function call produces an `Unknown` integer flow.
4. Any required evidence test from the section above fails.
5. A new diagnostic key or code turns out to be needed.
6. A span that Q26B3-3/4 requires is unknown, and making it real would need a protected change.
