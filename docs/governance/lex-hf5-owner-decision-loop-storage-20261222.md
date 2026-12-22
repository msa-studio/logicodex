# Owner decision — LEX-HF-5: loop storage, match scope and struct copies

**Decision ID:** `OD-LEX-HF5-STORAGE-01`
**Date drafted:** 2026-12-22
**Answers:** `lex-hf5-owner-question-01-20261222.md`
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `b64e66991b50dd1374aa9a2bbf05ac6ecad72861`. Commit `67da8c7` is not on the remote, so your patches were tested on this base.
**Extends:** `OD-LEX-00-01`
**Commit this file verbatim as:** `docs/governance/lex-hf5-owner-decision-loop-storage-20261222.md`, first commit of the LEX-HF-6 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: loop storage in its own PR, LEX-HF-6, merged first | **ACCEPT** |
| Section 3: LEX-HF-5 and the scope rule for `match` arms | **ACCEPT** |
| Section 4: DF-14, tests and design note only | **ACCEPT** |
| Section 5: order and limits | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 22:56 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to write his approval |
| Scope of signature | This decision only. It does not merge any PR, authorize the DF-14 fix, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Answers

| Question | Answer |
|---|---|
| 1. Loop storage | **B**, extended to `recv`. A separate PR, merged before LEX-HF-5. |
| 2. Scope leak | **Accept the rejection**, and apply the same rule when the matched value is a variable or literal. |

Stopping was correct. The prototype mentioned in `OD-LEX-00-01` section 2.3 had the same stack growth and did not detect it.

**Why B and not A.** The stack growth exists on `main` without LEX-HF-5, and `OD-LEX-BC-02` section 8 keeps a new defect out of an open PR. It also keeps the evidence clean: LEX-HF-6 changes `ir` records, and LEX-HF-5 changes none.

---

## 2. LEX-HF-6: loops must not grow the stack (DF-13)

### 2.1 Defect

Storage reserved inside a loop is not released until the function returns. These valid programs crash on the base commit:

| In a loop of 1,000,000 to 3,000,000 turns | Base | Your patch 2 | Version below |
|---|---|---|---|
| `let` of `I64`, text, array or struct | Crash | Correct | Correct |
| `match` with a payload binding: `Option`, generic enum, `stdout_write` result | Crash | Correct | Correct |
| `ch.recv()` in the body | Crash | **Crash** | Correct |
| `ch.recv()` in the `while` condition | Crash | **Crash** | Correct |

### 2.2 Required change

- **`src/codegen/statements.rs`:** inside a loop, reserve the `let` slot with the existing helper `create_entry_alloca_typed` (`src/codegen/context.rs`). Do not repeat its code. Outside a loop, nothing changes.
- **`src/codegen/expressions.rs`:** reserve `recv_out` with the existing `create_entry_alloca`, always. A `while` condition is emitted before the loop is registered, so a loop-only test would miss it.
- **Do not move `__ctx_<actor>` or `__handle_<actor>`.** A spawned actor may still read its context after the turn ends. Report in the PR body what `SPAWN` in a loop does today.

### 2.3 Your open question: reused addresses

You asked whether a program could keep the address of a loop-local value. In the programs tested, results were the same before and after the change, except where the base crashed.

- Arrays and text are copied on assignment, so reuse is safe.
- Struct and generic enum values do share storage. They already did so on the base, because their storage was already reused. That is DF-14 in section 4, not an effect of this change.
- A `let` always has an initializer, so no value from an earlier turn can be read.

### 2.4 Accepted effects

- Line repoints in `nr2-message-classification.json` for the two files. Text and class must not change.
- A successor MOD-01 baseline for `ir` records only. Name every changed record in the PR body. Your four are expected; the `recv` change may add fixtures that use channels. Any changed `run`, `check`, `ast`, `hir` or `tokens` record is a stop.
- Record the baseline as LEX-HF-1R did, without changing the pinned harness.

With the version above, 1,432 tests passed and 3 failed. All three are the line checks.

### 2.5 Tests

- Every row of the table in 2.1, with enough turns to exceed an 8 MiB stack.
- `while` and `loop`, nested loops, and `break` and `continue`.
- A shadowed name in an inner block keeps its own value.
- A freestanding build has no new undefined symbol.

---

## 3. LEX-HF-5: patch 1 is accepted, with one addition

After LEX-HF-6 merges, rebase and apply patch 1.

**Every `match` arm is a scope.** A name declared in an arm is not visible after the `match`. An `if` body already works this way.

Patch 1 stops the leak for `match f()` but keeps it for `match v`, where `v` is a variable. One rule must cover both. When the only remaining statement is a `let`, keep it inside the scoped block.

This was tested with patch 1: 1,435 existing tests passed, MOD-01 `verify` passed with no changed record, and both leak programs were rejected with `UnknownName`.

- Record the rejection in `CHANGELOG.md` as a compatibility delta.
- Add your 3,000,000-turn program from section 1 as a test. It has two conditional arms, so it covers the gap you found.
- Add both leak programs as negative tests.
- The other requirements in `OD-LEX-00-01` section 2 stand.

---

## 4. DF-14: struct and enum copies are not copies

Found while checking section 2.3. It is present on the base and on the Stage B baseline `5c6dc80a`.

**Contract.** Owner decision D5: a struct whose fields are all Copy is Copy, and "Assignment and `let b = a` copy". D7: a default parameter leaves the caller's argument unchanged.

**Today.** The compiler copies the address, so two names share one value. No diagnostic is given.

| Program | Prints | Correct |
|---|---|---|
| `let q: P = p; q.x = 5; print p.x;` with `p.x` = 1 | `5` | `1` |
| `q = p; q.x = 5; print p.x;` | `5` | `1` |
| `let q: P = xs[0]; q.x = 5; print xs[0].x;` | `5` | `1` |
| `o.p = p; p.x = 5; print o.p.x;` | `5` | `1` |
| `f(p)`, where `f` sets `q.x = 9` on its default parameter | caller sees `9` | `1` |
| `xs[i] = P(i + 10, 1)` for `i` = 0, 1, 2 | `12 12 12` | `10 11 12` |
| Keep `M::A(i)` from turn 0 of a loop, read it after the loop | `2` | `0` |
| The same with a struct that owns text, which is **moved** | `2` | `0` |

Fixed arrays of integers are correct in the same tests.

**This is critical** under `OD-LEX-BC-01` section 3.4: a silent wrong result that breaks an accepted memory rule. The fix touches how struct values are stored in locals, fields, array elements and parameters, so it is not authorized blind.

**Authorized now, as LEX-HF-7 preparation:**

1. Failing tests for every row above, plus nested structs, struct returns, `INOUT`, `SINK`, `Option` and `Result` payloads, and a Malay twin.
2. A design note of at most two pages, sent to the owner:
   - which storage each struct place owns, and where bytes are copied;
   - whether array elements hold an address or the struct itself, and whether `LayoutEngine` or any ABI changes;
   - reuse of the array rules in `A26b2-1` Q26B2-2: callee copy, and explicit copy loops with no `memcpy`;
   - how a moved struct keeps its value when its source storage is reused in a loop;
   - affected baseline records, frozen items and existing programs that depend on sharing.
3. A recommendation on `q = 9` for a default parameter. D7 calls it read-only, but the compiler accepts it and changes only the callee's copy. Do not change it now.

**Then stop.** Implementation needs a separate owner decision.

---

## 5. Order and limits

1. **LEX-HF-6** (DF-13). Its first commits add this file and `OD-LEX-00-01`.
2. **LEX-HF-5** (DF-11, DF-12).
3. **LEX-HF-7** (DF-14), after the owner approves its design.
4. The docs-only correction may go at any point.
5. Performance base measurement waits for LEX-HF-7, because copies change runtime cost.

RFC drafting continues. The RFC must treat DF-14 as fixed, since P0-3, P0-4 and P0-5 depend on real struct copies. LEX-BC implementation cannot start before LEX-HF-7 merges.

**Not authorized:** the DF-14 fix, HIR shape changes, layout or ABI changes, LEX-BC features, or a merge.

**Stop and send an `OWNER-QUESTION` when** LEX-HF-6 changes a record outside lane `ir`, a program that ran correctly gives another result, or another silent wrong result is found.

*End of decision.*
