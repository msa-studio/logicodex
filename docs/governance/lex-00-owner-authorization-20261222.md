# Owner authorization — LEX-00 accepted, LEX-HF-5 and LEX-BC RFC drafting

**Decision ID:** `OD-LEX-00-01`
**Date drafted:** 2026-12-22
**Answers:** `LEX-00-report-post-HF4-20261222.md`, "Owner decisions required", items 1 to 10
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `b64e66991b50dd1374aa9a2bbf05ac6ecad72861` (LEX-HF-4, PR #233)
**Extends:** `OD-LEX-BC-01`, `OD-LEX-BC-02`
**Commit this file verbatim as:** `docs/governance/lex-00-owner-authorization-20261222.md`, first commit of the LEX-HF-5 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: LEX-HF-5 | **ACCEPT** |
| Section 3: answers 1 to 10 | **ACCEPT** |
| Section 4: P0-1 to P0-8 as the RFC scope | **ACCEPT** |
| Section 5: work order and limits | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 21:04 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to enter his approval |
| Scope of signature | This authorization only. It does not merge any PR, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Result

The LEX-00 report is accepted as the inventory for the RFC, with the additions in this file.

| Work | Status under this authorization |
|---|---|
| LEX-HF-5 (DF-11, DF-12) | Authorized, first |
| Docs-only correction | Authorized |
| Performance workloads and base measurement | Authorized |
| LEX-BC RFC, docs only | Authorized to draft |
| LEX-BC implementation | **Not authorized** |

**Checked on the base commit:** full `cargo test` 1,435 passed, 0 failed, 5 ignored. MOD-01 `verify` PASS. HF-3 and HF-4 cases behave as decided. Hosted CI, boot tests and a complete `make integrity` were not verified in this check.

---

## 2. LEX-HF-5: `match` evaluates its value more than once

The report did not include these two defects. Both occur on the base commit and on the Stage B baseline `5c6dc80a`, so the earlier hotfixes did not cause them. Both meet the critical test in `OD-LEX-BC-01` section 3.4.

### 2.1 Defects

**DF-11. The matched expression runs again for every test and every payload read.** The cause is `value_ast.clone()` in `src/hir/lowering/matching.rs`.

```text
function s(INOUT n: I64) -> I64 begin
    n = n + 1;
    return n;
end
function main() -> I64 begin
    let k: I64 = 0;
    match s(k) begin
        3 => begin print 30; end,
        2 => begin print 20; end,
        1 => begin print 10; end,
        _ => begin print 99; end
    end
    print k;
    return 0;
end
```

| Program | Today | Correct |
|---|---|---|
| The program above | `20`, then `2`: the wrong arm runs | `10`, then `1` |
| `match f()`, where `f` returns `Some(3)` and `None` is the first arm | `f` runs 3 times | Once |
| `match f()` with only a `_` arm | `f` never runs | Once |

**DF-12. A `match` with only a `_` arm loses its body when the body has two or more statements.** Nothing is reported. This also happens when the matched value is a plain variable.

Generic enums with variant arms already evaluate once. A generic enum with only a `_` arm has both defects.

### 2.2 Required behaviour

- The matched expression is evaluated exactly once, before any arm is tested, even if the only arm is `_`.
- The selected arm runs all its statements.
- Arm selection for programs without side effects does not change.

### 2.3 Method

Bind the value to one compiler temporary when it is not a plain variable or literal, and test that temporary. Keep the arm body when there is no conditional arm.

- No HIR shape change and no new diagnostic.
- The temporary's name must not collide with a user name. Test this.
- `return`, `break` and `continue` inside arms, and the missing-return check, must keep working.

A local prototype limited to `matching.rs` corrected every case above. The full test suite passed and MOD-01 `verify` reported **no changed record**. It is evidence, not the required implementation.

### 2.4 Tests

- Call counts for integer, plain enum, `Option<I64>`, `Result<I64, I64>`, generic enum, index and arithmetic expressions.
- The `INOUT` program above.
- `_`-only arms with one, two and zero statements.
- Nested `match`, `match` in a loop with `break` and `continue`, and `match` as the last statement of a function.
- One matched value for each ownership class that `match` accepts today: no double move, and no newly rejected program.
- One Malay twin.

`CHANGELOG.md` records a compatibility delta: side effects in a matched expression now occur once.

---

## 3. Answers

**1. LEX-D8: accepted.** One breaking change to the frozen AST and HIR enums, as the first LEX-BC card. After it, additive variants only.

- It adds the missing spans and marks the listed enums `#[non_exhaustive]`.
- The RFC lists every enum, variant and field that changes.
- It ships with a migration note, a test that fails if a frozen variant disappears, and the two tightened `Span::unknown()` assertions.
- The successor baseline may change `ast` records only. Any changed `ir`, `run` or `check` record is a stop.

**2. LEX-D9: accepted as final.** S-1 to S-6 stand as implemented. `+ - *` keep wrapping. S-6 gains one sentence: a matched expression is evaluated once, before its arms.

**3. DF-6: a non-exhaustive `match` becomes a compile error, in P0-3.** Today the missing case is skipped silently.

| Matched type | Rule |
|---|---|
| Plain and generic enums, `Option`, `Result` | Every case, or `_` |
| Integers, `Bool` and text | `_` is required. `true` and `false` are not valid patterns today; the RFC may add them. |
| An arm after `_`, or a repeated arm | Compile error. Today `_` written first does not win, and the last of two `_` arms wins. |

The RFC lists every repository program that this rejects. The diagnostic names the missing cases.

**4. DF-4: support user structs and enums in generic enums, in P0-3.** Until then they stay rejected. The misleading "type not found" message is fixed under DF-7.

**5. P0 contents:** section 4. Your P0-1 row differs from the review: DF-4 and DF-6 belong to P0-3, and DF-9 belongs to P0-1.

**6. Placement.**

- **Structural equality: P1**, not P0. Tagged data and generic structs must settle first. It enters only with workload evidence and an owner decision.
- **Exact `F32`/`F64` printing: NCL-BC**, with the rules in section 9 of the report.
- Both stay rejected until then.

**7. `let`: bindings stay reassignable.**

- You reported no written rule. There is one: `dict/core_map.json` describes `LET` as "immutable" and `MUT` as a marker for future use. The compiler, tests and examples all reassign `let`, so the description is wrong.
- Correct the description in P0-8, with the other dictionary work. Do not edit the dictionary earlier.
- `MUT` stays reserved. Immutable names are covered by `const` in P0-2. An immutable `let` needs its own owner decision.

**8. Performance: plan approved.**

- Follow section 7 of the report, steps 1 to 4. Measure the base before the first LEX-BC card.
- Compile time and runtime: Δ ≤ max(2%, N). When N is above 10%, report the result and do not gate on it.
- Release binary size: report the change per card. Growth above 5% across LEX-BC goes to the owner.
- A miss is listed for the owner under `OD-MOD-BC-PERF-PRACTICAL-01`. It is not an automatic stop.
- Send the HF-2 performance result that `OD-LEX-BC-02` section 2.3 required. If it was never measured, say so and measure `e7cea2f` against its parent.

**9. Library classification and docs correction: approved.**

- The table in section 8 of the report is accepted. `core/io_error`, `core/thread`, `core/gate` and `std/net` contain only comments; this was confirmed.
- Correct these in one docs-only PR:
  - the DF-2/DF-3 swap in the HF-2 entry of `CHANGELOG.md`;
  - the slice and `core.io_error` entries in `stdlib-migration-status.md`;
  - the array entry in `core-trust-state.md`;
  - the module lists in guide chapters 1 and 17, `docs/HANDBOOK.md` and `SPECIFICATION.md`.
- Do not move, delete or edit a library file in that PR. Archiving is a later owner decision.

**10. Review and probes: supplied with this file.**

| File | SHA-256 |
|---|---|
| `logicodex-lex-bc-independent-review-20261222.md` | `3078e06c85d1f9147d79036adb8d6a6ba59ae7c624c98981c2790d1d02fe18c7` |
| `logicodex-lexbc-probes-20261222.tar.gz` | `3c7a5c4d765932ba904b950b6debfc54c2bab26c409e269ab2ab2371939868ec` |

- Reconcile the review's inventory row by row in an RFC appendix. Where the review and the live tree differ, the live tree wins.
- The review predates the hotfixes, so its DF-1, DF-2, DF-3, DF-5 and DF-8 rows are history.
- Do not commit either file. The RFC cites them by name and hash.
- The 2026-12-17 review is not needed. The 2026-12-22 review replaces it as input.

---

## 4. RFC scope

These eight capabilities are selected for the RFC. The owner's final scope approval is the RFC approval. A ninth enters only if one leaves.

| # | Contents |
|---|---|
| **P0-1** Integrity completion | DF-9: full 64-bit payload in `Option<I64>` and `Result<I64, I64>`, and no silent conversion to or from `I64` (FUT-26). DF-7: no internal names, debug dumps or `0:0` positions in diagnostics. |
| **P0-2** Modules and `const` | Exported types, constants and generic functions; one monomorphization over the module graph (FUT-27) |
| **P0-3** Tagged data | Multi-field variants, `LayoutEngine` tagged union, exhaustive `match`, `?`, DF-4, DF-6 |
| **P0-4** Generic structs | Integer parameters, element places (FUT-07), `replace` and `swap`; partial moves stay rejected |
| **P0-5** Parameter-only views | Arrays and text; cannot be stored, returned or captured. Needs the D7/D12/AR-1 amendment. |
| **P0-6** Function references | No capture; parameter modes are part of the type; no extern C references |
| **P0-7** Small surface set | `else if`; compound assignment; `for i in a..b`; character, byte and hex literals with `_`; postfix index chains. Targets and bounds are evaluated once. |
| **P0-8** One dictionary | Malay spellings, contextual keywords, the `LET` description |

**Order**

```text
LEX-D8 enum change
  -> P0-8, P0-7, DF-7
  -> P0-2, then DF-9
  -> P0-3 and P0-6 (may interleave)
  -> P0-4, then P0-5
  -> workloads and closure
```

DF-9 waits for P0-2 because imported modules do not take part in monomorphization today.

**The RFC must contain**

1. For each capability: syntax, canonical AST shape, Malay and English twins, typing and ownership rules, defined failures, and what stays rejected.
2. The LEX-D8 change list and the D7/D12/AR-1 amendment text.
3. The affected-program list for DF-6 and DF-9, and the compatibility delta of each capability.
4. Cards with size, files, frozen items, tests and baseline effect. Keep 24 to 38 cards as an estimate, and mark it so.
5. The exit workloads from the master roadmap, each mapped to the capabilities it proves.
6. The Malay glossary, as a proposal for separate owner approval.
7. The review reconciliation, and the crosswalk to D2–D4 and FUT items.
8. Every UNKNOWN in the report, either resolved or kept with a reason.

---

## 5. Work order and limits

1. **LEX-HF-5**, one PR.
2. **Docs-only correction**, one PR.
3. **Performance workloads and base measurement**, one PR, after LEX-HF-5 merges.
4. **LEX-BC RFC**, one docs-only PR, based on `main` after LEX-HF-5. Drafting may start now.

**Then stop.** Implementation starts only when the owner approves the RFC and `current-authority.md` names LEX-BC.

**Not authorized:** LEX-BC features, including small syntax; the LEX-D8 enum change itself; changes to `master-roadmap.md` or `dict/`; moving library files; reopening Stage B or MOD-BC; a release.

**Stop and send an `OWNER-QUESTION` when:**

- LEX-HF-5 changes any MOD-01 record, needs an HIR shape change or rejects a program that works today;
- you find another silent wrong result or memory corruption;
- a capability cannot be specified without a ninth capability;
- the live tree contradicts this file.

*End of authorization.*
