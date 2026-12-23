# Owner decision — LEX-HF-7: struct storage and copies (DF-14)

**Decision ID:** `OD-LEX-HF7-01`
**Date drafted:** 2026-12-23
**Answers:** `lex-hf7-design-note-20261223.md` (the Note)
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `472125c72688c4ef64c2a1d78c5f753a20b6f724`
**Extends:** `OD-LEX-HF5-STORAGE-01` section 4
**Commit this file verbatim as:** `docs/governance/lex-hf7-owner-decision-struct-storage-20261223.md`, first commit of the LEX-HF-7 PR, with the Note beside it

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: the Note's design, inline storage | **ACCEPT** |
| Section 3: two required additions | **ACCEPT** |
| Sections 4 to 6: open points, tests, limits | **ACCEPT** |
| Authorize the implementation of LEX-HF-7 | **YES** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-23, 14:31 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve, including the implementation of LEX-HF-7 |
| Scope of signature | This decision only. It authorizes the DF-14 fix within sections 2 to 6. It does not merge any PR, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Result

The design is accepted with two additions. The two array cases in the Note were reproduced (`9` and `5`).

**The defect is more serious than recorded.** It also reads stack memory of a function that has already returned. These programs print `3`, a value left by an unrelated call, instead of `7`. The Stage B baseline does the same.

| Program, followed by a call to an unrelated function | Prints | Correct |
|---|---|---|
| `q = P(7, 7)` on an `INOUT q: P` | `3` | `7` |
| `q.p = P(7, 7)` on an `INOUT q: Q` | `3` | `7` |
| `q[0] = P(7, 7)` on an `INOUT q: [P; 2]` | `3` | `7` |
| `return Q(P(7, 7), 3)`, then `o.p.x` | `3` | `7` |
| `return Some(i)` with `i: Option<U64>` | `0` | `7` |

So the Note's remark that a directly returned struct is already correct holds only for a struct with no struct inside it.

---

## 2. Accepted from the Note

- **Every struct place owns its bytes.** The storage table and the list of copy points in section 1 of the Note.
- **Inline storage** in fields, enum payloads and array elements. Pointer elements with side storage are rejected.
- A call or constructor result goes through its temporary first, then into the destination.
- No change to call signatures, `LayoutEngine`, HIR shapes, diagnostics or runtime IDs.
- Copy shapes come from the LLVM type, never from `total_size_bytes`.
- One recursive `emit_struct_copy`. `emit_array_copy` recurses for struct elements. No `memcpy`, `memmove`, `memset`, `malloc` or whole-aggregate load or store.
- A move copies the bytes. `semantic_gate` still marks the source as moved.

---

## 3. Required additions

### 3.1 Assignment through `INOUT` writes the caller's storage

The Note says an `INOUT` parameter has no storage of its own. State and implement the consequence: assigning to it, to its field or to its element copies bytes **into the caller's place**. The slot is never rebound to a temporary of the callee. Every row in section 1 must print the correct value.

### 3.2 A struct or array operand keeps its value until it is used

S-6 requires operands to run left to right. An aggregate operand is an address, and a callee copy happens only after **all** arguments have run. A later argument can therefore change an earlier one:

| Program | Prints today | Correct |
|---|---|---|
| `f(p, bump(p))`: `bump` sets `p.x = 9` through `INOUT`, `f` returns `q.x` | `9` | `1` |
| The same with `p: [I64; 2]` | `9` | `1` |
| `Q(p, bump(p))`, then `o.p.x` | `9` | `1` |
| `[p, mk(p)]`, where `mk` changes `p` | `9` | `1` |
| `xs[bump(p)] = p`, then `xs[0].x` | `9` | `1` |
| `f(p, setp(p))`: `setp` assigns a new struct | `1` | `1` |
| The same with `Option<U64>` | `1` | `1` |

The last two rows are correct today only because assignment rebinds the address. Section 3.1 would make them **wrong** without this rule.

**Rule.** When a struct or array operand is an existing place, and a later operand of the same call, constructor, array literal or indexed store contains a call, copy the operand into a temporary at its own turn. Otherwise no extra copy is made. `INOUT` arguments are never copied. Text already behaves correctly and does not change.

This includes integer arrays, because they share the call path. It is the only array change beyond struct elements.

---

## 4. Open points in the Note

| Point | Answer |
|---|---|
| Channels and `SPAWN` | Checked: struct and array values are rejected by both today. No work is needed; keep the rejection tests. |
| Recursive types | Checked: direct, mutual and array-based recursion are all rejected. |
| Struct layout sizes in the HIR pre-pass | They record 8 bytes per field and will be more wrong with inline storage. Do not use them for any size or limit. Correcting them belongs to P0-3; add it to the RFC. |
| `extern` calls, `Color`, `Vector2`, `Rectangle` | Must not change. Add the tests first. If one changes, stop. |
| `q = 9` on a default parameter | No change in LEX-HF-7; the write stays local to the callee. The RFC lists it as an owner decision. |

---

## 5. Tests and evidence

Your 15 tests stay. Add:

1. Every row of sections 1 and 3.2, each with an unrelated call before the value is read.
2. The two array cases in the Note.
3. `p = p`, `p = P(p.y, p.x)`, `p = g(p)`, `xs[0] = xs[1]`, and a swap of two structs and of two elements.
4. Nested struct, struct with text, struct with an array, array of structs with text, and `Option` inside `Option`, through `let`, assignment, parameter, return and `INOUT`.
5. A large element, for example `[Q; 64]`, and a struct loop of 3,000,000 turns.
6. A Malay twin of the main copy case.
7. The IR and `nm -u` scans of Q26B2-4 on native, freestanding and wasm.

**Baseline.** A successor MOD-01 baseline for `ir` records only. Name every changed record in the PR body. If `verify` reports `nm`, `run`, `check`, `ast`, `hir` or `tokens` changes, stop.

`CHANGELOG.md` records the compatibility delta. NR-2 updates follow `OD-LEX-HF6-NR2-01` section 3.

---

## 6. Limits and next steps

- One PR. `size-exception` is accepted if it is needed. Do not split it so that `main` holds a mix of address and inline storage.
- **Not authorized:** LEX-BC features, DF-4, copy elision or other optimization, ABI changes, or a merge.
- **Fix without asking** when a case follows sections 2 and 3 and stays in codegen. Add a test and list it in the PR body.
- **Stop and ask when** an extern case changes, an HIR or `semantic_gate` change is needed, a correct program is newly rejected, or a program that is correct today prints another value.

After the merge:

1. Measure the performance base. Report the runtime and binary-size cost of the copies; there is no gate for this PR.
2. Update the RFC (PR #236) to describe inline struct storage as the base for P0-3, P0-4 and P0-5, and send the final revision.

*End of decision.*
