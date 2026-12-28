# Owner decision: a plain enum is its own type (card 15b)

**Decision ID:** `OD-LEX-BC-STAGE2-03`
**Date:** 2026-12-28
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `cb7cd5c` (`main` after PR #272)
**Amends:** `OD-LEX-BC-STAGE2-01`: adds card 15b between cards 15 and 16
**Commit this file verbatim as:** `docs/governance/lex-bc-stage2-owner-decision-enum-identity-20261228.md`, in the first commit of the card 15b PR

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: card 15b and its place | **ACCEPT** |
| Section 3: the rules | **ACCEPT** |
| Section 4: baseline and stop conditions | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-28, 09:15 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written approval of card 15b |
| Scope of signature | Card 15b only. It does not merge any PR and does not authorize Stage 3, P0-4, P0-5, a query slice, NCL-BC or a release. |

---

## 1. The defect

An enum without values is lowered to `I64` (`src/hir/lowering/module.rs`, `lower_type`), and its name is lost. Only a variant or a direct call that is written in place is compared by name. On `cb7cd5c`, with `E` = `A, B, C` and `D` = `X, Y`, these programs compile and run:

| Program | Result today |
|---|---|
| `let e: E = 77; match e ...` with every variant | the last arm runs |
| `let d: D = D::Y; let e: E = d;` | `e` is `E::B` |
| `e = e + 5; match e ...` | the last arm runs |
| `d == e` | compares two different enums |
| `Err(d)` or `Err(9)` for `Result<I64, E>` | accepted |
| `let f: FN(D) -> I64 = ue;` where `ue` takes an `E` | accepted |

This is a silent wrong result. It is older than Stage 2; card 14 made it visible. An exhaustive `match` is only sound when the value is a variant of its enum. Native libraries will use enums such as `IoError`, so it is closed before NCL-BC.

## 2. Card 15b: enum identity

- **Place:** after card 15, before the card 16 report. Card 15 continues unchanged.
- **Result:** a plain enum is a type of its own in HIR and in `semantic_gate`. The representation at run time stays the same number.
- **First step:** list the existing programs and tests that would be newly rejected, with the count, in the PR body. A test may be corrected when it depends on the defect; say why for each one.

## 3. Rules

**Accepted, with the same result as today**

| Form | Note |
|---|---|
| `match` on an enum value | as after card 13 |
| `==` and `!=` between two values of the same enum | |
| `e as I64` and `e as U8`: an enum to any integer type | the way to get the number |
| `print e` | prints the number, as today |
| A constant of enum type, `const K: E = E::B;` | |
| An enum as a parameter, result, local, field, element, payload, actor argument or `FN(...)` parameter | |
| An enum in an `extern` signature | passed as today; it is reviewed with the Stage C FFI work |

**Rejected**

| Form | Write instead |
|---|---|
| Another enum, or an integer, where an enum is expected: `let`, assignment, argument, call through a reference, result, field, array element, payload, constant, `FN(...)` type | a variant of the expected enum |
| An enum where an integer is expected, also as an index or a range bound | `e as I64` |
| `77 as E`, and a cast from one enum to another | a `match` that returns the variant |
| `e + 5`, `-e`, bit operations, `e < f` | `e as I64` first |
| `==` between two different enums, or an enum and an integer | compare values of one enum |
| A cast from an enum to a type that is not an integer | cast to `I64` first |

- The rules are the same for user enums, imported enums and `IoError`, in the root file and in imported modules, in both languages, and inside generic functions.
- Two enums with equal variants in different modules are different types.
- Messages show the enum name as written in source, not `I64`: `expected E, got D`, `FN(E) -> I64`.
- Use the existing diagnostics where their text is true, such as `LDX-0030`, `LDX-0107`, `LDX-0108`, `LDX-0069` and `LDX-0207`. One error for each fault. New Malay texts go to the owner as one file.
- `semantic_gate` decides. The name checks that lowering does today move to the gate, or stay only where they give the better message for the same rejection.
- The tag values stay `0, 1, 2 ...` in declaration order. Size, layout and calling convention do not change.
- The CHANGELOG lists each new rejection and what to write instead.

**Not in this card:** explicit tag values, a conversion from an integer that can fail, methods, or an enum with a chosen size.

## 4. Baseline and stop conditions

- `hir` records of programs that use a plain enum may change, with a successor baseline (`OD-MOD-BC-LEX-ALIGN-01` section B3).
- Stop and ask when an `ir` or `run` record changes, when a `.ldx` corpus file would be rejected or would have to change, or when the frozen API needs a breaking change. On `cb7cd5c` the plain enums in the `.ldx` files that compile were read, and none depends on the defect.

**Closing test:** each program of section 1 is rejected, and each accepted form of section 3 gives the result it gives today, in the root file and in an imported module, in both languages.

*End of decision.*
