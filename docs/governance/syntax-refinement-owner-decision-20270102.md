# Owner decision: syntax refinement before the compiler interface

**Decision ID:** `OD-SYNTAX-01`
**Date:** 2027-01-02
**Addressed to:** the reviewer and the implementation agent (Awang)
**Source:** the Owner's review draft "Syntax Refinement and Dictionary Safety", revision 03, of 2027-01-02
**Base checked:** `main` `11a9bb7` (PR #316), release build of the compiler
**Extends:** `OD-POST-LEX-PLAN-01`

## Owner approval

| ID | Decision | Owner entry |
|---|---|---|
| S1 | `SYN-1` (dictionary safety) runs directly after `O3`, before `F-09` | **APPROVED** |
| S2 | `SYN-2` (ranges) and `SYN-3` (words) run after `DIAG-1`, before `C1` | **APPROVED** |
| S3 | `..` changes in two steps, section 4. First `..<` and `..=`, while `..` is an error that names both. Step 2 needs its own decision | **APPROVED** |
| S4 | The words of section 5 are added, and no others | **APPROVED** |
| S5 | `^` and `^=` are removed in `SYN-3`; the message names `xor` | **APPROVED** |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written approval of all points on 2027-01-02, 12:57 MYT (UTC+08:00) | |
| Scope of signature | The points above. New Malay messages need their own approval. It does not merge a PR and does not authorize library code, Stage C or a release | |

Agreed by the Owner in the draft: the direction of dictionary safety, `xor` as a word, and the names `sqrt`, `pow` and `cbrt` for the library work.

**Order from now on:** `O3`, `SYN-1`, `F-09`, `O4`, `DIAG-1`, `SYN-2`, `SYN-3`, `C1` and the rest as before.

## 1. Result of the check

The goal and the order of the draft are good. The reviewer ran its claims on the real compiler:

| Claim of the draft | Result |
|---|---|
| A user dictionary can change the meaning of the language | **True.** With `-` mapped to `PLUS`, `print 5 - 3;` prints `8`. `if` can become `LET`. `text_len` can become another function. No message in any case |
| An empty spelling can hang the scanner | **True.** `print 1 @ 2;` takes memory without a limit until the process is stopped |
| A spelling with a space or a leading digit is accepted | **True**, in silence. It can never match |
| `..` excludes the end | True: `1..4` gives 1, 2, 3. A loop from high to low runs zero times |
| `and`, `or`, `not`, `xor` in small letters are missing | True. `AND`, `OR`, `DAN`, `dan`, `ATAU`, `atau` exist. `NOT`, `BUKAN` and `bukan` are missing |
| `^` is bitwise XOR | True, and `^=` exists too. `&=`, `\|=`, `<<=`, `>>=` also exist; `++` and `--` do not |
| `teks_tolak_bait` means "append a byte" | True; the Malay name is misleading |

Size of the change, without `docs/archive`: about 70 ranges in 25 `.ldx` files, about 210 in 26 Rust test files, 74 in 18 Markdown files. `^` is used in five `.ldx` files. No program of the repository has a variable with the name `or`, `not` or `xor`; one test text uses `and`.

## 2. Order of the work

One card is active at a time. Each card has a work order before it starts. `current-authority.md` holds the only copy of the sequence.

## 3. SYN-1: dictionary safety

**Rule:** a user dictionary adds words. It never changes or removes one.

1. Compare the whole user dictionary with the built-in one before any source is read. The same spelling with the same target is accepted and does nothing. Any other target is an error, also between keywords and identifier names.
2. A new spelling must be a word that the scanner can read as one identifier: a letter or `_`, then letters, digits or `_`. Empty text, spaces, a leading digit and new **symbols** are errors; only the compiler adds symbols. A full copy of the built-in dictionary with a few new words stays valid, because its symbols keep their target.
3. A spelling may not be the name of a built-in function, a constructor (`Some`, `None`, `Ok`, `Err`) or a loop word, unless it has the same target.
4. An identifier name must point to a name that the built-in dictionary knows.
5. Two entries of one user dictionary with one spelling and different targets are an error, for any order of the entries. Repeated JSON keys are an error.
6. The message names the file, the spelling, what it means now, what was asked for, and the next step. All conflicts are reported, sorted, not only the first. It uses the catalog; a new Malay text goes to the Owner before the merge.
7. The scanner itself refuses an empty spelling as well, so that no later change can bring the endless loop back.

**Tests**, through `--dict` and a real compilation: each row of the table in section 4.2 of the draft; the four cases of section 1 above; both dictionary formats; a good dictionary in which a beginner adds `kalau` for `if`. The endless case runs with a time and memory limit.

**Not in this card:** an override option, other letters than today's in identifiers, a new command.

## 4. SYN-2: ranges

### Meaning

| Spelling | Meaning | `1` to `4` gives |
|---|---|---|
| `a..<b` | up to `b`, without `b` | 1, 2, 3 |
| `a..=b` | up to and with `b` | 1, 2, 3, 4 |
| `a..b` | step 1: an **error**. Step 2: the same as `..=` | step 2: 1, 2, 3, 4 |

### Why two steps

The repository has no language version that a source file states. If `..` changes its meaning at once, every old program still compiles and gives other results: `for i in 0..n begin s += i; end` adds one number more, without a message. That is the worst kind of change, and the draft itself forbids it (section 5.4, point 3).

There is a second reason. People and AI agents who know Rust write `0..n` for "without the end". Ruby and Kotlin read it as "with the end". The two readings differ by one, so the spelling without `=` or `<` is the one that causes mistakes. In step 1 the compiler answers: "write `..<` to stop before the end, or `..=` to include it". Nothing is guessed, and every old program is found.

Step 2 is one small change, because `..` only joins `..=`. The Owner decides it after the experience with step 1. Keeping `..` as an error for ever is also a valid result.

### Work

1. Move all current uses to `..<`. Use the parser to find them, not a text replacement. Files in `docs/archive` and evidence files stay. Prove the move: the emitted IR of each moved program is byte-identical before and after.
2. Parser: `..<` and `..=` are each one unit without spaces. Test `1..<4`, `a.b..<c`, `1.0`, `x[1..<n]`, `..<=`, `...`.
3. One field in the AST and the HIR says whether the end is included. `semantic_gate` decides; the dictionary does not.
4. `a..=b` in a loop must not compute `b + 1`. Compare before the step, so that the loop ends also when `b` is the largest `I64`.
5. Parts: `x[a..=b]` is valid when `a <= b` and `b < length`; text also needs a character boundary after `b`. Check `b < length` before `b + 1` is formed. An empty part is written `x[a..<a]`. Error numbers stay 1001, 1003 and 1004.
6. Each end is evaluated once, from left to right, as today. A loop with a start behind its end runs zero times, as today. A part with a start behind its end stays an error, as today.

### Tests

The matrix in section 5.5 of the draft, and: every case as built, with `--no-optimize`, and against a simple model in the test; the end at the largest and the smallest value of the type; the old spelling in a loop and in a part gives the message with both suggestions. The MOD-01 lanes that change need a successor with one reason for each group.

## 5. SYN-3: words

| Meaning | Add | Exists already |
|---|---|---|
| Logical AND | `and` | `&&`, `AND`, `DAN`, `dan` |
| Logical OR | `or` | `\|\|`, `OR`, `ATAU`, `atau` |
| Logical NOT | `not`, `NOT`, `BUKAN`, `bukan` | `!` |
| Bitwise XOR | `xor`, `XOR` | `bit_xor`, `BIT_XOR`, `XOR_BIT` |
| Append a byte (Malay name) | `teks_tambah_bait` | `teks_tolak_bait` stays valid |

Not added: `kalau`, `cetak`, `kembali`, `sama`, `tidak_sama`, `bit_atau_eksklusif`. Each of them has a good Malay word today (`JIKA`, `PAPAR`, `PULANG`) or a clear symbol. After SYN-1 a user can add them in a dictionary of their own.

Rules:

1. A word has exactly the meaning, strength and order of its symbol. `not a == b` is read as `(not a) == b`. For two `Bool` values the result is the same as `not (a == b)`; for numbers it is a type error, not a silent surprise. Test both, and state it in the handbook.
2. `and`, `or`, `not` and `xor` become reserved. A program that uses one as a name gets a message that says so.
3. `^` and `^=` are removed. The message names `xor`; for `^=` it shows `x = x xor y`. When the left side contains a call or an index with an effect, the value must be stored first; the handbook shows how. No `xor=`.
4. `xor` on two `Bool` values stays an error. The message may name `!=`.
5. Update handbook, specification, capability matrix, both guides and the editor files. The word table in the handbook is made from `dict/core_map.json`, so it cannot differ.

**Library names:** `sqrt`, `pow` and `cbrt` are input for the library RFC (N1) and are not reserved words. No operator for powers.

## 6. Ease of use: how it is shown

Use a small, honest check in place of a study. Write twelve short tasks before the work: four for each card, with the expected output. A new agent session without knowledge of this plan solves them with the old and with the new compiler. Record: right at the first try, number of repairs, and the message that helped. Report the numbers with the words "small sample". This check can show a problem; it is not a proof of an improvement, and it is no merge condition.

## 7. Limits

One pull request for each card. No new range type, steps, backward ranges, `for item in array`, new operators or changed types. A point that needs new semantics stops and goes to the Owner. Work order, numbers and MOD-01 successor follow the rules of the other cards. The documents of this decision use the name "compiler interface (C1 to C4)", as `current-authority.md` does.
