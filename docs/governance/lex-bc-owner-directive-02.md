# LEX-BC owner directive 02 — Stage B repair hotfixes, LEX-00 finalization and RFC preparation

**Decision ID:** `OD-LEX-BC-02`
**Date drafted:** 2026-12-22
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `3efb15ac6f64f0f87015a733d0b418ebdc898af9` (MOD-13, PR #227)
**Extends:** `OD-LEX-BC-01` (sections 3.4 and 4) and `OD-MOD-BC-LEX-ALIGN-01` section B3
**Commit this file verbatim as:** `docs/governance/lex-bc-owner-directive-02.md`, first commit of the LEX-HF-1 PR
**Inputs:** `logicodex-lex-bc-independent-review-20261222.md` and `logicodex-lexbc-probes-20261222.tar.gz`

---

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: LEX-HF-1, LEX-HF-2, LEX-HF-3 | **ACCEPT** |
| Section 3: semantics S-1 to S-6, with S-3 and S-4 as revised on 2026-12-22 | **ACCEPT** |
| Section 6: LEX-00 and RFC preparation | **ACCEPT** (preparation only; the RFC needs its own approval) |
| Status | **APPROVED AND SIGNED**, effective when the entry gate in section 1 is met |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 09:40 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to complete this block on his behalf |
| Scope of signature | This directive only. It does not sign the MOD-14 closure record, merge any PR, approve the RFC or authorize LEX-BC implementation. |

---

## 0. Summary

1. Wait for MOD-14 to merge.
2. Land three repair PRs, one at a time: HF-1, HF-2, HF-3.
3. Finalize LEX-00 on the resulting tree.
4. Draft the LEX-BC RFC and stop for owner approval.

The hotfixes repair Stage B behaviour. They are not LEX-BC implementation and add no language feature.

## 1. Entry gate

Start only when all of these are true:

- MOD-14 is merged and `docs/governance/stage-bc-modularization-closure.json` exists.
- `current-authority.md` records MOD-BC closed.
- CI on `main` is green.

Do not change MOD-14 for this directive. If MOD-14 is still open, wait.

---

## 2. Authorized hotfixes

### 2.1 Rules for all three

- One PR per hotfix, in order. The next one starts after the previous one merges.
- **Reproduce first.** Run the listed probes on current `main` and on the Stage B baseline `5c6dc80aa1e18f594fd3180379ec20bff1fcb40c`. Commit the failing tests before the fix.
- Follow the successor-baseline procedure in `OD-MOD-BC-LEX-ALIGN-01` section B3. This directive is the authorization that section asks for. It now applies after MOD-BC closure.
- Declare every changed MOD-01 record. In the review prototype for HF-1 and HF-2 combined, 7 of the 87 `.ldx` corpus members changed IR. Expect a subset in each PR, and investigate any other member:
  - `examples/01b_arithmetic.ldx`, `examples/01c_boolean.ldx`
  - `lib/core/math.ldx`
  - `tests/fixtures/stage_b_integration/p01_option_result_numeric_f64.ldx`
  - `tests/fixtures/stage_b_integration/p11_wasm_result_generics.ldx`
  - `tests/fixtures/v2/arithmetic.ldx`, `tests/fixtures/v2/bitwise.ldx`
- The review compared IR only. Other harness lanes may also change, for example through the runtime assembly. Declare those too.
- The prototype diff in the archive is reference material. **Do not apply it.** Write the fix to repository standards.
- Record each change in `CHANGELOG.md` as a compatibility delta, never as equivalence.
- Repin classification line anchors under the standing rule. Classify any new message site.
- No new D19 audit. Revalidate only the affected Stage B predicates.

### 2.2 LEX-HF-1 — storage and unsigned correctness (DF-8, DF-1)

**DF-8. A `Unit` value corrupts the stack.** Codegen allocates `i8` for a `Unit` local but stores `i64`.

- Required result: storing or loading a `Unit` value never touches more bytes than its slot. This covers locals, reassignment, struct fields, array elements, enum payloads and arguments.
- Programs accepted today stay accepted.
- Likely files: `src/codegen/types.rs`, `src/codegen/abi.rs`. `narrow_int_primitive`, `local_storage_type`, `narrow_for_storage` and `widen_from_storage` must agree.
- Also audit every `build_store` in `src/codegen/` for a value wider than its slot. List the sites checked in the PR body.

**DF-1. `U64` uses signed operations.**

- Use unsigned comparison, division, remainder and logical right shift whenever the operand type is unsigned, for every width. Take the type from the validated HIR operand, not from the value.
- Fix `print` for `U64`. Today 18446744073709551608 prints as `-8`. A new runtime symbol, for example `logicodex_print_u64`, must be added to:
  - `src/os/linux.rs` and `src/os/windows.rs`
  - the fallback in `src/os/mod.rs`
  - `RUNTIME_BUILTINS` in `src/ffi.rs`
- Record in the PR that OUT-1 ("existing integer printing unchanged") is amended for `U64` values at or above 2^63 only.

**Tests:**

- Every comparison, `/`, `%`, `>>` and `print` at 0, 1, 2^(w-1)-1, 2^(w-1) and MAX, for all eight integer types, on constant, local, parameter and generic paths.
- Probes `J8_*` to `J64_*`, `G05` to `G08`, `Q_*`.
- An IR test: no store wider than its slot in the `Q_*` programs.

### 2.3 LEX-HF-2 — defined division, shift and logic (DF-3, DF-2)

Implement S-1 to S-6 from section 3.

- Likely files: `src/codegen/expressions.rs`, `numerics.rs`, `failure.rs`, `target/`, `src/span.rs`, and `src/semantic_gate/numerics.rs` for the literal shift check.
- **Runtime IDs:** `1006 IntegerDivideByZero` and `1007 ShiftCountNegative`. Update `stage-b-diagnostic-identities.json`, the exhaustive guards in `tests/diag_identity_freeze.rs` and `tests/cpb2_diagnostic_conformance.rs`, and the runtime ID documentation.
- **Freeze exception:** the owner allows exactly these two additive `DiagnosticCode` variants and their constants. This does not decide LEX-D8.
- **Keep the compile-time error** `DivisionByZero` for literal zero divisors.
- **No guard for a literal, non-zero divisor or a literal shift count from `0` to `w-1`.** The IR for those cases stays free of extra branches.
- **Ownership:** a move in the right operand of `&&` or `||` still counts as moved afterwards. Apart from the literal shift check, `semantic_gate` accepts the same programs as before. Add tests for a move and a `UBAH` write in the right operand, inside `if`, `while` and nested expressions.
- **Documents:** add an amendment section to `stage-b-numeric-decisions.md` with S-2 to S-4, and record S-1 and S-6 in the language reference location that `current-authority.md` names. If none is named, ask.

**Tests:** probes `K_*`, `L_*`, `A09`, `G02` to `G04`, `N_rotl0`, and the `semantics-s3-s4/` set, where every `*_model` program must print `0`. `K_shl_const64` must now be rejected. Hosted failures assert exit 70 and the exact `logicodex-rt:<id>` line. Freestanding asserts a trap and no new undefined symbol. Wasm asserts that the object still builds.

**Performance:** report a division loop and a shift loop before and after, at least 5 runs each. This is a report, not a gate.

### 2.4 LEX-HF-3 — reject what the compiler does not lower (DF-5)

No source form may be accepted and then dropped or turned into `Unit`.

| Form accepted today | Required result |
|---|---|
| `[]T`, `Buffer<T>` and opaque types, in any position | Compile error, `UnsupportedConstruct` |
| Function, struct, enum, actor or `extern` declared inside a function body | Compile error, `UnsupportedConstruct` |
| `use` or `import` inside a function body | Compile error, `UnsupportedConstruct` |
| Any other statement, expression or type reaching a catch-all arm | Internal error with the bilingual header (class I), never a silent `Unit` |

- Likely files: `src/hir/lowering/{module,statements,expressions}.rs`. Replace the `_ =>` arms with explicit arms so a new AST variant fails to compile until it is handled. Include the arms in `matching.rs` if they are reachable.
- Diagnostics follow NR-1 and NR-3: new catalog keys in English and Malay, with a real source span.
- Before the fix, list every program in `lib/`, `examples/` and `tests/` that will become rejected. **If any is a supported library or a passing example, stop and ask.**

**Tests:** probes `M_*`, `E03`, `E04`, one negative test per row, and a bilingual twin for each.

---

## 3. Semantics (closes LEX-D9 for these items)

| ID | Rule |
|---|---|
| **S-1** | `a && b` evaluates `b` only if `a` is true. `a || b` evaluates `b` only if `a` is false. |
| **S-2** | Integer `/` or `%` by zero at runtime fails with ID 1006, for all widths. A literal zero divisor stays a compile error. |
| **S-3** | Signed `MIN / -1` wraps to `MIN`, and `MIN % -1` is `0`, for all widths. Detail in 3.1. |
| **S-4** | An invalid literal shift count is a compile error. A runtime count at or above the width gives the mathematical result. A negative runtime count fails with ID 1007. Detail in 3.2. |
| **S-5** | Failure action for 1006 and 1007: hosted Linux x86_64 uses the D1 record and exit 70. Freestanding, wasm and other hosts use a trap. IDs 1001 to 1005 keep their current policy. |
| **S-6** | Evaluation order is left to right for operands, call arguments, constructors and array literals. In `xs[i] = v`, `v` is evaluated before `i`. This records current behaviour. |

### 3.1 S-3: signed `MIN / -1`

**Rule.** The mathematical result, 2^(w-1), does not fit the type. It wraps to `MIN`, exactly like `+`, `-` and `*` under NU-4. The remainder is `0`, which is exact.

- `q * b + r == a` still holds under wrapping arithmetic.
- `I8`, `I16` and `I32` already give this result on `main`. Only `I64` crashes. One rule for all widths removes that exception.
- No new runtime ID is needed.
- LLVM `sdiv` and `srem` must never receive this pair. Handle it before the instruction.
- A caller that must detect the overflow uses a checked division, planned as a library function in NCL-BC after DF-9 is fixed.

### 3.2 S-4: shift counts

`w` is the width of the left operand type.

| Count `n` | Result |
|---|---|
| Literal, `0` to `w-1` | Normal shift, no guard |
| Literal, negative or at least `w`, that fits the type | **Compile error**, `LiteralOutOfRange` |
| Literal that does not fit the type | Existing `literal_out_of_range` error, reported once only |
| Runtime, `0` to `w-1` | Normal shift |
| Runtime, at least `w` | `<<` gives `0`; unsigned `>>` gives `0`; signed `>>` gives `0` or `-1` (sign fill) |
| Runtime, negative | Runtime failure, ID 1007 |

**Why this fits Logicodex:**

- `x << n` is `x * 2^n`, wrapped to the type. This is NU-4 applied to shifts. The accepted Stage B evidence already includes `v: U8 = 16; v << 4 == 0` (A26b3-2 section 5).
- `x >> n` is floor division by `2^n`. A large count therefore has one correct answer, and it does not depend on the processor or the optimizer.
- A negative count has no such meaning, so it fails rather than guessing.
- A wrong literal is visible to the compiler, so it is rejected there. This matches `DivisionByZero` for literal zero (NU-4) and out-of-range literals (NU-2).
- `(x << n) | (x >> (32 - n))` on `U32` stays correct when `n` is `0`.

**Implementation rules:**

- The literal check belongs in `semantic_gate`, on concrete types after monomorphization. A generic function is checked per instance.
- Reuse the diagnostic code `LiteralOutOfRange` with a new catalog key in English and Malay that names the count and the allowed range. Do not reuse the decimal-literal message.
- Only a literal, or a negated literal, counts as a literal here. A local variable with a known value follows the runtime rows.

### 3.3 Change from `OD-LEX-BC-01`

`OD-LEX-BC-01` section 3.4 pointed to a runtime failure for `MIN / -1` and for every invalid shift count. This directive replaces that for S-3 and for runtime counts at or above the width. Negative counts still fail.

**Correction to the first draft of this directive.** It said narrow types already behave as S-4 describes. That is true only for counts up to 63. On `main`, counts of 64 and 65 also give wrong results for `I8`, `I32`, `U8` and `U32`. All integer widths need the fix.

### 3.4 Effect on earlier decisions

- **NU-4:** S-2 completes its open item, runtime division by zero. S-3 and S-4 apply its wrapping rule.
- **D1:** S-5 is a narrow exception. D1 says hosts without a runtime record reject runtime-checked constructs. For IDs 1006 and 1007 only, they trap instead. Otherwise programs that divide, and compile today, would be rejected.

### 3.5 Evidence

The prototype was compared with a mathematical model over 2,450 division, remainder and shift cases covering all eight integer types. It had no mismatch. On `main`, the same programs gave 32 wrong results for each of `I8`, `I16` and `I32`, 22 for each of `U8`, `U16` and `U32`, and crashed for `I64` and `U64`. With the literal check included, no corpus member changed from accepted to rejected on native, freestanding or wasm.

---

## 4. Acceptance for each hotfix PR

- Listed probes give the required result, and the new tests fail without the fix.
- `cargo test --locked`, `make quick` and `make integrity` pass.
- `cpb3_api_freeze`, `architecture_fitness` and the V2 identity tests pass.
- `mod_bc_baseline.sh verify` passes against the successor baseline, with every changed record declared.
- The PR body lists commands, results, deviations and anything not tested.
- Status is "ready for owner review". The owner merges.

---

## 5. DF-9: known, not a hotfix

`Option<I64>` and `Result<I64, I64>` lose the top payload bit and convert silently to and from `I64`.

- Do not fix it in a hotfix. The review tried it: `core.option` and `core.result` then fail, because imported modules do not take part in monomorphization.
- It becomes the first item after module completeness in LEX-BC (FUT-26 with FUT-27).
- In the HF-1 PR, add the failing values (2^62, `MAX`, `MIN`) to `result-option-foundation.md` as a known limitation.
- Do not add or publish any library function that returns a full-range `I64` in these two types before the fix.

---

## 6. After HF-3: LEX-00 and the RFC

### 6.1 LEX-00, read-only

Finalize the inventory of `OD-LEX-BC-01` section 4 on the tree after HF-3. Use the review as input, not as authority: confirm or correct each row with current paths and probes.

Deliver one report with:

1. The capability inventory, one state and one piece of evidence per row.
2. DF-1 to DF-9 status.
3. For each of P0-1 to P0-8: files affected, frozen items touched, tests and card count.
4. Any disagreement with the review, with evidence.
5. The LEX-D8 proposal. Default to assess: additive variants allowed, with a freeze test that no frozen variant disappears.
6. Performance budget from measured noise.
7. Classification of the untested `lib/core` files: target workload, archive candidate or out of scope.

### 6.2 RFC, docs only

Draft the LEX-BC RFC for owner approval. Limits:

- **At most these eight capabilities:**
  - P0-1 integrity completion
  - P0-2 module completeness and `const`
  - P0-3 tagged data
  - P0-4 generic structs and element places
  - P0-5 parameter-only views
  - P0-6 function references
  - P0-7 small surface set
  - P0-8 one dictionary and Malay spellings
- Adding one requires removing one, by owner decision.
- Bit operations, checked arithmetic and checked conversions are planned as LDX library functions in NCL-BC.
- Every new form names its canonical AST shape and its Malay/English twin.
- Malay spellings are proposals until the owner approves the glossary.
- Include the D7/D12/AR-1 amendment text for views.

**Then stop.** Implementation starts only when the owner approves the RFC and `current-authority.md` names LEX-BC.

---

## 7. Not authorized

- LEX-BC feature implementation, including small syntax.
- Changes to `master-roadmap.md`.
- Freeze changes other than the two variants in section 2.3.
- Additional grammars or language adapters.
- Reopening the Stage B audit or the MOD-BC closure.
- A release.

## 8. Stop conditions

Stop and send an `OWNER-QUESTION` when:

- a probe does not reproduce as described;
- a hotfix changes a corpus record you cannot explain;
- a supported program becomes rejected;
- a fix needs an HIR shape change, a second semantic authority or a new dependency;
- freestanding gains an undefined symbol;
- you find another case of silent wrong output or memory corruption. Report it at once; do not add it to an open PR.

*End of directive.*
