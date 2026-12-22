# Owner directive — LEX-HF-4: `print` and equality on unsupported types

**Decision ID:** `OD-LEX-HF4-01`
**Date drafted:** 2026-12-22
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `e7cea2f7969c915c465bc0270b660200466a20cd` (LEX-HF-2, PR #231)
**Extends:** `OD-LEX-BC-02`
**Commit this file verbatim as:** `docs/governance/lex-hf4-owner-directive-20261222.md`, first commit of the HF-4 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Sections 1 to 6, including rejecting `print` of `F32`/`F64` and the Malay text in section 3 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, effective when the entry gate in section 1 is met |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 17:36 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to sign HF-4 |
| Scope of signature | This directive only. It does not merge any PR, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Entry gate

- Start after LEX-HF-3 merges. Do not add this work to the HF-3 PR.
- LEX-00 is finalized after HF-4, not after HF-3. Read-only LEX-00 preparation may continue.

## 2. Defect DF-10

These programs are accepted without a diagnostic and give wrong results. All were reproduced on the base commit and on the Stage B baseline `5c6dc80a`, so the earlier hotfixes did not cause them.

| Source | Result today |
|---|---|
| `print p;` for a struct, an array, `Option<U64>` or a generic enum | A stack address, different on every run |
| `print f;` for `F64` 2.5 | `4612811918334230528`, the raw bits |
| `print f;` for `F32` 2.5 | `1075838976`, the raw bits |
| `print u();` where `u` returns nothing | Prints `0` after the call |
| `p == q` for two equal structs, arrays or generic enums | `false`: addresses are compared |
| `p != q` for two equal structs | `true` |

It meets the critical test in `OD-LEX-BC-01` section 3.4: a silent wrong result. Printing an address also makes output differ between runs and exposes the memory layout.

## 3. Required behaviour

**Reject; do not implement.** Structural equality and number formatting are features. They belong in LEX-BC or NCL-BC.

| Type | `print` | `==`, `!=` |
|---|---|---|
| Integers, `Bool`, plain enums, text | Unchanged | Unchanged |
| `F32`, `F64` | **Reject** | Unchanged |
| Structs, arrays, generic enums | **Reject** | **Reject** |
| `Option` and `Result` that use the generic enum layout | **Reject** | **Reject** |
| `Option<I64>`, `Result<I64, I64>` | Unchanged, see below | Unchanged |
| `Unit` | **Reject** | **Reject** |

`Option<I64>` and `Result<I64, I64>` keep their temporary integer form until DF-9 is fixed (FUT-26). An existing test, `option_i64_return_none_tag`, prints one. Do not change it.

Report pointers, channels or any other type not in the table in the PR body, with today's behaviour. Do not change them.

**Messages.** Both use `UnsupportedConstruct`, class `U`.

```text
1. key:     semantic_gate.print_type_unsupported
   params:  type
   English: Error: `print` does not support type {type} yet
   Malay:   Ralat: `print` belum menyokong jenis {type}

2. key:     semantic_gate.equality_type_unsupported
   params:  operator, type
   English: Error: `{operator}` does not support type {type} yet; compare the fields or elements instead
   Malay:   Ralat: `{operator}` belum menyokong jenis {type}; bandingkan medan atau elemennya
```

This directive fixes the Malay text. Record it in `docs/governance/reviews/lex-hf4-malay-review.md`. `ms.review.json` stays `REVIEWED`.

## 4. Implementation rules

- The rule lives in `semantic_gate`, on concrete types, after monomorphization. A generic function is checked per instance.
- Use an explicit list of accepted types. A new type must be rejected until someone adds it.
- When the two operand types differ, the existing mismatch message comes first. Report one diagnostic per expression.
- Use the real span of the argument, or of the comparison.
- Do not change codegen, the runtime or HIR shapes.

## 5. Impact and acceptance

The review tried a prototype of this rule in `semantic_gate`, stricter than section 3 because it also rejected `Option<I64>`:

- 1,380 tests passed. One failed, `option_i64_return_none_tag`, which section 3 leaves unchanged.
- None of the 106 tracked `.ldx` files was affected.

Acceptance:

- One negative test per "Reject" cell, checking code, key, parameters and span, and one inside a generic function.
- Positive controls for every "Unchanged" cell, including `F64` equality and text equality.
- One Malay/English twin for `print` and one for equality.
- `cargo test --locked`, `make quick` and `make integrity` pass.
- `mod_bc_baseline.sh verify` passes without a successor baseline.

## 6. Follow-up and stop conditions

Add to LEX-00, for the owner to place: structural equality, and `print` for `F32` and `F64` with exact, repeatable decimal output.

Stop and ask when an existing test or `.ldx` file must change, a baseline record changes, or another silent wrong result is found.

*End of directive.*
