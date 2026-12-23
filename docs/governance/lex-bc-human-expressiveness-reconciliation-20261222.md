# Owner direction — human expressiveness in LEX-BC, reconciled

**Decision ID:** `OD-LEX-BC-03`
**Date drafted:** 2026-12-22
**Source:** the owner's "LEX-BC Human Expressiveness Design Instruction", 2026-12-22 (the Instruction)
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `b64e66991b50dd1374aa9a2bbf05ac6ecad72861`
**Extends:** `OD-LEX-BC-01`, `OD-LEX-BC-02`, `OD-LEX-00-01`. It replaces none of them.
**Commit this file verbatim as:** `docs/governance/lex-bc-human-expressiveness-reconciliation-20261222.md`, in the LEX-BC RFC PR

## Owner approval

| Item | Owner entry |
|---|---|
| Sections 1 to 5: the Instruction as reconciled | **ACCEPT** |
| Section 6: line endings added to P0-7 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 21:50 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve, including section 6 |
| Scope of signature | This direction only. It does not merge any PR, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Result

The Instruction fits the current direction. It adds a design principle and a way to judge the eight P0 capabilities. It adds no capability, no PR and no gate.

> **Write like pseudocode. Compile with engineering precision.**

This restores an existing principle. `SPECIFICATION.md` section 1.2 already names Progressive Disclosure: "Beginner starts simple, expert gets full control".

This file is the working record. Do not commit the Instruction separately, so that there is one authority.

---

## 2. Adjustments to the Instruction

| Instruction | Current state | Reconciled rule |
|---|---|---|
| Assess candidates "at LEX-00" | LEX-00 is accepted and closed by `OD-LEX-00-01` | Do the assessment in the RFC. Do not reopen LEX-00. |
| Supplements directives 01 and 02 | `OD-LEX-00-01` now fixes the P0 contents and order | That file also governs. Where the texts differ, it wins. |
| Favour low-cost candidates that remove friction | P0-8, P0-7 and DF-7 already come right after the LEX-D8 change | Order unchanged. The principle supports it. |
| Ordinary code should not need technical ceremony | Function signatures need types; local types are inferred | Keep both. A signature is a contract. No general type inference. |
| One authoritative dictionary | Also required by P0-8 | Unchanged |
| Numeric and bit operations stay in NCL-BC | Same | Unchanged |
| Other surface grammars are out of scope | Same in `OD-LEX-BC-02` section 7 | Unchanged |
| Hidden effects are not allowed | DF-11: `match` repeats its value's side effects | LEX-HF-5 comes first. Readable code must not hide a wrong result. |

No conflict was found with `semantic_gate`, canonical HIR, `LayoutEngine`, the memory model or the numeric rules. One proposal conflicts with an existing dictionary policy; section 6 puts it to the owner.

---

## 3. How close the language is today

The Instruction's own example was tested on the base commit. This version **compiles and prints `Lulus`** for 65:

```text
FUNGSI tentukan_status(markah: I64) -> STR[16] MULA
    JIKA markah >= 80 MULA
        PULANG "Cemerlang"
    TAMAT
    JIKA markah >= 50 MULA
        PULANG "Lulus"
    TAMAT
    PULANG "Gagal"
TAMAT
```

It differs from the pseudocode in the signature types, the block markers and the spelling `PULANG`.

Friction found by running programs:

| What a person writes | Result today | Where it is solved |
|---|---|---|
| `MELAINKAN JIKA …` (`else if`) | Rejected; needs a nested block | P0-7 |
| `n += 1`, `'/'`, `UNTUK i DALAM 0..n` | Rejected; a program writes `47` for `/` | P0-7; the Malay `for` spelling is a glossary proposal |
| `PADAN x MULA …` | Rejected; only the English `match` works | P0-8 |
| A variable named `c` | Rejected; `C` is reserved | P0-8 |
| `KEMBALIKAN 0` | Not a dictionary word; `PULANG` is | P0-8 glossary proposal |
| `SEBALIKNYA JIKA …` | Used in `examples/poc/01-calculator/calc_malay.ldx`, but not in the dictionary | P0-8 glossary proposal |
| `fungsi main()` in lower case | Error: "expected ; after expression", which hides the cause | P0-1 (DF-7) |
| A missing `;` | The error prints a raw line break as the found text | P0-1 (DF-7) |
| `x = x + 1` with no `;` | Rejected, while `BINA x = 3` with no `;` is accepted | Section 6 |

`calc_malay.ldx` and `calc_expert.ldx` do not compile today. In P0-8, make both compile or mark them as historical.

---

## 4. Rules for the RFC

1. State the principle in the RFC introduction, in one short paragraph.
2. **One language.** Ordinary and advanced code use the same grammar, compiler and meaning. There is no beginner mode.
3. **Shorter code never hides** a copy, an allocation, a mutation, a failure or a repeated evaluation.
4. Every new form expands to an existing canonical meaning, or the RFC states the new meaning in full.
5. Malay reserved words stay uppercase. A new spelling needs a glossary entry approved by the owner. Synonyms are added only when an existing program or document already uses them, or the owner asks.
6. An error names the user's own words, states what was expected, and points to the right line. For an unknown word at the start of a statement, suggest the nearest reserved word when the match is clear.

---

## 5. Assessment in the RFC

For each of the eight capabilities, add one short block with these seven questions from the Instruction: readability, ceremony, progressive complexity, composability, diagnostic clarity, semantic transparency, and cost and impact. One or two sentences each. There is no score and no threshold.

Add paired examples for these exit workloads only:

| Pair | Shows |
|---|---|
| Status function (section 3) | Ordinary code, Malay and English |
| Token classifier | `match`, literals, `for`, compound assignment |
| Generic sort with a comparator | Generics and function references |
| Binary record decoder | Advanced code: views, typed errors, exact widths |

Each pair gives the program that compiles on the RFC base, or the missing capability; the intended form, marked **illustrative**; what became simpler; and what stays explicit and why.

The handoff to the owner is one page: where the principle was applied, which capabilities serve it best, tradeoffs, items deferred or rejected, and decisions needed. The bilingual, negative and regression tests already required for LEX-BC cover this work. Do not create a second set.

---

## 6. Owner decision, accepted: a line ending may end any ordinary statement

**Today the rule depends on the word used.**

| Ends without `;` | Needs `;` |
|---|---|
| `BINA`, `CREATE`, `PAPAR`, `PULANG`, `HENTI`, `LANGKAU` | `LET`, `PRINT`, `RETURN`, `BREAK`, `TERUS`, every assignment, every call |

`TERUS` and `LANGKAU` mean the same thing but follow different rules. An English program gets almost none of the convenience.

**This is deliberate policy, not a defect.** `beginner_statement_policy` in `dict/core_map.json` states it, and the test `keeps_expert_let_semicolon_mandatory` pins it. Changing it needs the owner.

**Decision:** add this to P0-7.

- A line ending may end a `let`, assignment, call, `print`, `return`, `break` or `continue`, in either language.
- `;` stays valid everywhere. Existing programs do not change.
- Hardware, raw-address and other critical blocks still require `;`.
- A line that ends inside `(` or `[` continues on the next line. Today a call cannot be split across lines at all.
- Outside brackets a statement never continues on the next line, so `x = a` followed by `- b` is not joined.

**Evidence.** In every form tested, a statement split across lines is rejected today, so no accepted program was found whose meaning would change. A local prototype of the first three rules made the rejected line-ending cases above compile. In the full test suite, 1,432 passed and 3 failed:

- one is the test that pins the current policy;
- two are the source-language allow-list checks, which found an entry for `src/parser/cursor.rs` that is no longer needed.

MOD-01 `verify` also differed. At least one already-rejected file, `lib/core/memori.ldx`, now fails at a later position. The other differences were not listed. The bracket rule was not prototyped.

**Conditions:**

- The RFC specifies it fully and lists every changed baseline record. A changed `ir` or `run` record is a stop.
- The policy text in the dictionary and the pinned test change in the same card.
- The number of capabilities stays at eight. Expect about one extra card inside P0-7.

**Reason:** it removes the most frequent difference between Logicodex and pseudocode, and it gives both languages the same rule.

---

## 7. Limits

- This file authorizes design text in the LEX-BC RFC only. It does not authorize implementation, dictionary changes, roadmap changes or a merge.
- The work order in `OD-LEX-00-01` section 5 does not change. LEX-HF-5 is still first.
- Send an `OWNER-QUESTION` if a readable form needs a ninth capability, a new semantic rule outside P0, or a change to a memory or numeric guarantee.

*End of direction.*
