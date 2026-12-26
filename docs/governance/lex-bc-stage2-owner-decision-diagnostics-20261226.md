# Owner decision — one error code, text only at the front (cards 9 and 10)

**Decision ID:** `OD-LEX-BC-STAGE2-02`
**Date:** 2026-12-26
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `025a3f7` (PR #258)
**Amends:** `OD-LEX-BC-STAGE2-01` section 5, cards 1, 9 and 10
**Commit this file verbatim as:** `docs/governance/lex-bc-stage2-owner-decision-diagnostics-20261226.md`, in the next PR that is opened after PR #258

## Owner approval

| Item | Owner entry |
|---|---|
| Section 2: one permanent code for each error | **ACCEPT** |
| Section 3: no text below the front | **ACCEPT** |
| Section 4: one place makes the text; one language by default, English | **ACCEPT** |
| Section 5: work in cards 9 and 10 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-26, 07:15 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to put the four items in cards 9 and 10 |
| Scope of signature | Cards 1, 9 and 10 as amended here. It does not merge any PR, change the card order or authorize a query slice. |

---

## 1. Direction and present state

The owner's direction: the lower layers carry one error code and its data. English or Malay text is made only at the front, for the person who reads it.

Most of the compiler already works this way. A `Diagnostic` holds a category, a catalog key, named fields and a position. Runtime failures print only a number, for example `logicodex-rt:1001`. These parts do not follow the direction yet:

| Place | Problem |
|---|---|
| `src/lexer/error.rs`, `src/parser.rs`, `src/semantic/registry.rs`, `src/driver.rs` | text in both languages is made when the error is created; no code is printed and `--lang` has no effect |
| the "HIR lowering failed" heading | always in both languages |
| `src/hir/lowering/module.rs`, `already_reported` | reads the English text to make a decision |
| `src/codegen.rs`, `src/semantic_gate.rs` | print the English text directly |
| `Debug` of `Diagnostic` | makes both texts; it is the source of the dumps for imported modules |
| `DiagnosticCode` | one category covers many different errors, so a user cannot look up one error |

---

## 2. One permanent code for each error

- Each catalog message that can be shown as an error has one code, `LDX-` and four digits. It is stored as `id` beside the key in `dict/messages.json`.
- The code is the same in every language, target and profile.
- A code is never changed and never used again, also when its message is retired. New messages take the next free number.
- A test fails when a code is missing, repeated, changed or removed compared with the committed list.
- `DiagnosticCode` stays as the internal category, and its public API does not change. The front shows the `LDX` code.
- Runtime numbers (`logicodex-rt:1001`) do not change.

---

## 3. No text below the front

- The lexer, parser, module loader, lowering, `semantic_gate`, layout, FFI and code generation return the code, the fields and the position. They do not make, join, print or read message text.
- A decision never depends on message text. The check in `module.rs` uses the category and the field.
- `Debug` of `Diagnostic` shows the category, key, fields and position, without text.
- Internal compiler errors keep a developer detail in English, as today.

---

## 4. The front

One module makes the text, `src/driver/render.rs` or its successor. The shown form is:

```text
code: LDX-0123
span: main.ldx:1:1-1:17
Error: Binding type mismatch: expected Bool, got I64
```

- `code:` and `span:` stay as labels, so that tools which read them need little change. The file name replaces `file 0`.
- **Default language: English.** `--lang ms` gives Malay and `--lang both` gives both, as today's default.
- The environment variable `LOGICODEX_LANG` sets the default for a user or a class. `--lang` wins over it. An invalid value is an error, not a silent default.
- The language applies to every line that the compiler prints for the user, with the headings and the success lines.
- CHANGELOG and the guide state the new default and how to get Malay.

---

## 5. Work in the cards

### Card 9: codes, one front, readable types

The result and examples of card 9 in `OD-LEX-BC-STAGE2-01` stay. Added:

- Section 2 and section 4 complete, except the file name in `span:`, which may come with card 10.
- **Examples:** the same error shows the same code with `en`, `ms` and `both`; `en` shows no Malay word and `ms` no English message; no flag gives English; `LOGICODEX_LANG=ms` gives Malay; `--lang en` wins over it; `LOGICODEX_LANG=xx` is an error; two different errors that share `UnsupportedConstruct` today show different codes.

### Card 10: data only below the front, real positions

The result and examples of card 10 stay. Added:

- Section 3 complete. Lexer, parser and module-loader errors are ordinary diagnostics with a code and a position.
- **Examples:** `let x = ;` with `--lang en` shows a code, a position and English only; an unfinished text and an unknown character do the same; an error in an imported module shows its file name and no dump; the position of a `match` over `STR` is its arm, and of `while x != "q"` its condition; "Enum variant was not found" keeps the position of the arm.
- **Proof:** a repository check rejects `message_en`, `message_ms`, `message_in` and `render_pair` outside the front module and tests.

### Baseline for both cards

- `check` and `gate_check` change; list the records by group. `hir` may change in card 10 only for positions. A changed `ast`, `ir`, `nm`, `run` or `tokens` record is a stop.
- Both languages stay covered. A capture row with language `both` passes `--lang both`. The locked capture harness may be changed once in each card for this and for the new `code:` and `span:` values. The PR body lists the change and the new lock hash.
- Expected texts in tests may change only from both languages to one, or to the new form. The meaning that a test checks stays.

Each card may be split where every part passes all tests.

---

## 6. Correction to card 1

The position of the new `match` error for `STR`, and of `while x != "q"`, moves from card 1 to card 10. `0:0` is accepted for these two until then.

**Not authorized:** a machine-readable output format (`OD-TOOL-QUERY-01`, card Q1), a new language besides Malay and English, or a change to runtime numbers.

*End of decision.*
