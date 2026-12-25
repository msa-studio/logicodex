# Owner decision — LEX-BC Stage 2 opening, Malay glossary and cards

**Decision ID:** `OD-LEX-BC-STAGE2-01`
**Date:** 2026-12-25
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `a25cafad` (`main` after PR #256) and the Stage 1 report in PR #257 at `9b376e4`
**Extends:** `OD-LEX-BC-RFC-APPROVAL-01` section 4 and `OD-LEX-BC-CARD-01`
**Commit this file verbatim as:** `docs/governance/lex-bc-stage2-owner-decision-opening-20261225.md`, in card 1

## Owner approval

| Item | Owner entry |
|---|---|
| Section 1: Stage 1 report accepted; Stage 2 opens | **ACCEPT** |
| Section 2: Malay glossary | **ACCEPT** |
| Section 3: `STR` text safety | **ACCEPT** |
| Section 4: one word list | **ACCEPT** |
| Section 5: cards and order | **ACCEPT** |
| Status | **APPROVED AND SIGNED**; in force when PR #257 is merged |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-25, 23:03 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to prepare this document with his approval |
| Scope of signature | Stage 2 as listed here. It does not merge any PR or authorize Stage 3, P0-4, P0-5, a query slice, NCL-BC or a release. |

---

## 1. Stage 1 report and activation

The Stage 1 report is accepted as corrected in PR #257. Stage 2 opens when that PR is merged.

The first commit of card 1 updates `docs/architecture/current-authority.md`: Stage 2 is active under this decision. Stage 3, including P0-5, stays not authorized. The same commit repairs the 39-character commit value in `research/performance/lex-bc-stage1-final-20261225.json` and its SHA-256 in the report.

---

## 2. Malay glossary

| English | Malay | Decision |
|---|---|---|
| `match` | `PADAN` | approved |
| `for` | `UNTUK` | approved |
| `in` | `DALAM` | approved; `DARI` and `HINGGA` are not added |
| `const` | `TETAP` | already in use; moves to the dictionary |
| `public` | `AWAM` | already in use; moves to the dictionary |
| `else` | `SEBALIKNYA` | approved as a second spelling of `MELAINKAN` |
| `Some` / `None` | `ADA` / `TIADA` | approved |
| `Ok` / `Err` | `JADI` / `RALAT` | approved |
| `return` | `PULANG` only | `KEMBALIKAN` is not added |
| `replace` / `swap` | `ganti` / `tukar` | reserved for P0-4; not added in Stage 2, because the functions do not exist yet |

New Malay words are upper case only. No program in the repository uses one of them as a name. A user program that does will be rejected; the CHANGELOG must say so.

The guide (chapters 04 and 05) and `SPECIFICATION.md` still show `DARI` and `HINGGA`. Card 6 corrects them.

---

## 3. `STR` text safety

**Finding.** A `STR` value holds only the length of the text, not the text. `STR[N]` is correct. On the base:

| Program | Result today | Correct |
|---|---|---|
| `let x: STR = "hello"; print(x);` | `5` | `hello` |
| `let x: STR = "abc"; let y: STR = "xyz"; print(x == y);` | `1` (true) | `0` |
| `print("abc" == "xyz");` | `1` (true) | `0` |
| `let x: STR = "abc"; match x begin "xyz" => ...` | takes the `"xyz"` arm | does not take it |

A real text view needs an address and a length, and a rule for how long it stays valid. That is P0-5 work. Printing the text is therefore not a small repair.

**Decision.** Reject what cannot be correct. Until P0-5 is decided:

- `print` of a `STR` value is rejected, except for a text literal.
- `==`, `!=` and `match` that compare two `STR` values or literals are rejected, except a comparison with `""`, which is correct.
- `let`, parameter, return, field and element of type `STR` stay accepted.
- `STR[N]` does not change.
- The message tells the user what to write: a fixed size, for example `let x: STR[16] = "hello";`.

**Trial on `a25cafad`:** a check in `semantic_gate` gives this result. All 1,686 tests pass, `verify` passes with no changed record, and no program in `lib/`, `examples/` or the fixtures is newly rejected. `core.text` compares only with `""` and still works.

---

## 4. One word list

`dict/core_map.json` becomes the only list of words. This is the decision that `D-MOD-5` asked for.

- The built-in list in `src/lexer/lexicon.rs` is removed after every word in it is in the dictionary.
- A `--dict` file is laid over the embedded dictionary. A token that the file does not define keeps its embedded words. Existing `--dict` files continue to work.
- Every spelling that compiles today keeps compiling.

---

## 5. Cards

The form and rules are those of `OD-LEX-BC-CARD-01`. The agent has no line limit and decides the design. Every example is tested in the root file and in an imported module, in English and in Malay, unless the card says otherwise. Expected output is the acceptance test.

The order follows the approved stage. A card may start on top of the one before it. Card 14 may start after card 11, beside cards 12 and 13.

| Card | Result | From |
|---|---|---|
| 1 | Activation; `STR` text safety | section 3 |
| 2 | One word list | P0-8 |
| 3 | Malay glossary; ordinary words usable as names | P0-8 |
| 4 | Number and character literals; `else if` | P0-7 |
| 5 | Compound assignment | P0-7 |
| 6 | `for` over a range | P0-7 |
| 7 | Reading through any chain | P0-7 |
| 8 | Line endings; function after `extern` | P0-7 |
| 9 | Readable types and names in messages | DF-7 |
| 10 | Real positions; no debug dumps | DF-7 |
| 11 | Default parameters are read-only | D7 |
| 12 | Tagged data layout and payloads | P0-3 |
| 13 | `match` checked by `semantic_gate` | P0-3 |
| 14 | Function references | P0-6 |
| 15 | `?` | P0-3 |
| 16 | Stage 2 report, then stop | — |

### Card 1: activation and `STR` text safety

- **Examples:** the four programs of section 3 are rejected with one clear error at the right place. These keep working: `print("hello")`; `print` of `STR[8]`, of a `const` text and of a function result of type `STR[8]`; `x == ""`; `y == "abc"` with `y: STR[8]` prints `1`; `core.text`.
- **Baseline:** none.
- **Starting places:** `check_print_argument_types` and `check_equality_operand_types` in `src/semantic_gate/types.rs`. The trial gives position `0:0` for `match`; the card gives the real position.
- **Also:** correct the `PRINT` description in the dictionary and the row in RFC section 8.6.

### Card 2: one word list

- **Result:** section 4. No program changes its meaning.
- **Proof:** the token stream of every `.ldx` file in the repository is identical before and after. A `--dict` file with only one token still compiles an ordinary program.
- **Baseline:** none expected. A changed `tokens` record must be listed with its reason.

### Card 3: Malay glossary and ordinary words as names

- **Result:** the words of section 2 work. `read`, `buffer`, `c` and `result` can be names where they have no other role.

```text
FUNGSI bahagi(a: I64, b: I64) -> Result<I64, I64> MULA
    JIKA b == 0 MULA
        PULANG RALAT(1);
    TAMAT SEBALIKNYA MULA
        PULANG JADI(a / b);
    TAMAT
TAMAT
PADAN bahagi(12, 4) MULA
    JADI(n) => MULA PAPAR n; TAMAT,
    RALAT(e) => MULA PAPAR e; TAMAT
TAMAT
```

- **Examples:** the program above prints `3`, and so does its English twin; `ADA(5)` and `TIADA` in a `PADAN`; `let c: I64 = 4; print(c);` prints `4`, and the same for `read`, `buffer` and `result`.
- **Also:** `calc_malay.ldx` and `calc_expert.ldx` compile, or are marked historical. Correct the `LET` description: a binding can be assigned again.
- **Baseline:** `tokens` and `check` may change; list each record.
- **Not in this card:** `UNTUK` and `DALAM`. They enter with card 6.

### Card 4: literals and `else if`

- **Examples:** `0x1F` is `31`; `1_000` is `1000`; `'a'` is `U8` 97; `'ab'`, `''`, `'é'`, `0x`, `1__0` and `1_` are rejected; `let b: U8 = 0x1FF;` gives the existing range error; `if ... end else if ... end else begin ... end` takes one branch only, also with three links; the Malay twin uses `MELAINKAN JIKA` or `SEBALIKNYA JIKA`.
- **Fixed point:** `else if` gives the same HIR as the nested form written today.
- **Baseline:** `tokens`, `ast` and `check` may change.

### Card 5: compound assignment

- **Examples:** each of the ten operators gives the same result as its long form; `a[f()] += 1` calls `f` once; the value runs before the index; `a[9] += 1` out of range and `n /= 0` give the existing runtime errors; a field and an `INOUT` parameter work; a constant and a wrong type are rejected.
- **Baseline:** none for existing programs.

### Card 6: `for`

- **Examples:** `for i in 0..3 begin print(i); end` prints `0 1 2`; `UNTUK i DALAM 0..3 MULA PAPAR i; TAMAT` is its twin; `3..3` and `5..2` run nothing; `continue` advances; `break` stops; the bounds run once, left to right; the full `I64` upper bound does not overflow; assigning `i` is rejected; bounds of different types are rejected; a loop of 10,000,000 turns that contains a `let` keeps constant stack use.
- **Baseline:** none for existing programs.

### Card 7: reading through any chain

- **Examples:** `m[1][0]`, `p.v[1]`, `f()[1]`, `a[0].q.y` and `geo.make().v[2]` give the correct value; each index is checked; `f` runs once; the wrong index in the middle gives the existing runtime error.
- **Not in this card:** writing through a chain and `replace`/`swap` (P0-4).
- **Baseline:** none for existing programs.

### Card 8: line endings, and a function after `extern`

- **Result:** RFC section P0-7, "Line endings", in both languages. A plain function after an `extern "C" fn` line is parsed as a function.
- **Examples:** a program without `;` in each language; `begin n += 1 end`; a call split over lines inside `(`; `x = a` followed by a line `- b` is not joined; a line that ends after an operator is an error; hardware and raw-address blocks still need `;`; every existing program keeps its result.
- **Baseline:** `ast` and `check` may change. A changed `ir` or `run` record is a stop.

### Card 9: readable types and names in messages

- **Result:** a message shows what the user can write.
- **Examples:** `let x: Bool = 5;` says `expected Bool, got I64`; a struct is shown by its name, not `Struct(StructLayoutId(4))`; `STR[8]`, not `OwnedText { capacity: 8 }`; `Option<I64>` and `Result<P, I64>` in source form; `geo.BIG`, not `__ldx_mod_geo__BIG`.
- **Proof:** no message in the whole test suite contains `Primitive(`, `StructLayoutId(`, `OwnedText {` or `__ldx_mod_`.
- **Baseline:** `check` and `gate_check` change; the change must be text only.

### Card 10: real positions and no debug dumps

- **Examples:** an error in an imported module shows its file name, line and one message, not a `Diagnostic { ... }` dump; no user error shows `0:0`; a raw line break is shown as "end of line"; `let o = geo.zz(4); let q = o; match q ...` names `geo.zz` only.
- **Baseline:** `check` and `gate_check` change; list them by group.

### Card 11: default parameters are read-only

- **Examples:** in a function with a default parameter, `a = 9`, `q.x = 9`, `v[0] = 9` and passing `a` to an `INOUT` parameter are rejected. The message says to copy the parameter into a `let` first. `INOUT` and `SINK` parameters do not change. A write through a raw pointer parameter does not change.
- **Baseline:** none. The tests listed in RFC section 7.2 are changed.
- **Before coding:** repeat the search for affected programs, because P0-2 added modules after it was made.

### Card 12: tagged data layout and payloads

- **Result:** a plain or generic enum variant can hold several values of any sized type. The layout is a tag plus the largest payload, from `LayoutEngine` only.
- **Examples:** `enum E begin A(I64); B; end`; a variant with `(U8, I64)`; a payload that is a user struct, a user enum, an array and a `STR[N]`; an imported enum; `Result<I64, I64>` is 16 bytes; a payload of 64 bits keeps its minimum and maximum value; copying an enum and changing the copy does not change the original; an enum with a moved payload cannot be used again; a recursive enum is rejected.
- **Closes:** DF-4 and the 8-byte pre-pass sizes.
- **Baseline:** `hir` and `ir` change as listed in RFC section P0-1. A changed `run` record is a stop.
- **Split if useful:** the new layout for today's types first, with no new syntax; then the new payloads.

### Card 13: `match` checked by `semantic_gate`

- **Result:** RFC section P0-3, "Where `match` is checked" and "Exhaustiveness".
- **Examples:** a missing variant is rejected and named; an integer, `Bool` or text match without `_` is rejected; an arm after `_` and a repeated arm are rejected; an undefined matched value is rejected, also when the only arm is `_`; an arm of another enum is rejected; the matched value still runs once.
- **Closes:** DF-6 and the wildcard row of RFC section 8.6.
- **Baseline:** `hir` changes for programs with `match`; `ir` may change; a changed `run` record is a stop. The tests listed in RFC section 7.1 get a `_` arm.

### Card 14: function references

- **Result:** RFC section P0-6.
- **Examples:** a function passed as an argument; a local `FN(I64) -> I64`; a field, an array element and a return value; a function of another module; a generic function fixed by the expected type; an `INOUT` parameter through a reference changes the caller's value; the wrong parameter type, mode or return type is rejected and both signatures are shown; an `extern` function, a comparison and printing are rejected.
- **Baseline:** new members only.

### Card 15: `?`

- **Result:** RFC section P0-3, "`?`".
- **Examples:** success gives the value; `Err` and `None` return at once; the expression runs once; two `?` in one statement run left to right; a different error type, a function that returns neither type and the top level are rejected; an owned local is not used after a move.
- **Baseline:** none for existing programs.

### Card 16: Stage 2 report

At most two pages, in the form of the Stage 1 report. Every program in it is compiled and run first. Performance uses the committed runner and compares with `a25cafad`. It lists the decisions that Stage 3 needs, including P0-5 and the future of `STR` values. Then stop.

---

## 6. Rules for all cards

- The estimate is 16 PRs. A card may be split where each part passes all tests; the reason goes in the PR body.
- The stop conditions of `OD-LEX-BC-RFC-APPROVAL-01` section 5 stay. No second frozen-API break, no new runtime ID and no ninth capability.
- An example in this file that conflicts with the RFC is reported, not worked around. The RFC gives the meaning; this file gives the order and the tests.
- Each new rejection has a CHANGELOG line that shows what to write instead.

**Not authorized:** Stage 3, P0-4, P0-5, writing through element chains, a text view, a query slice, NCL-BC or a release.

*End of decision.*
