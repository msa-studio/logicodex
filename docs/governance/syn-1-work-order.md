# Work order: SYN-1, dictionary safety

**Date:** 2027-01-02
**For:** the implementation agent (Awang)
**Authority:** `OD-SYNTAX-01` ([decision](syntax-refinement-owner-decision-20270102.md)), points S1 and section 3

## 1. Goal

A user dictionary (`--dict`) adds words. It never changes or removes one. Today it can do both, without a message:

| Dictionary entry | Effect today |
|---|---|
| `PLUS` gets the spelling `-` | `print 5 - 3;` prints `8` |
| `LET` gets the spelling `if` | `if` no longer starts a condition |
| `text_clear` gets the name `text_len` | a call of `text_len` calls another function |
| `IF` gets an empty spelling | `print 1 @ 2;` takes memory without a limit |
| `IF` gets `ka lau` or `9x` | accepted, and never matches |

## 2. First commit: the tests

`tests/syn1_dictionary_safety.rs`, all through the real program (`check` and `compile` with `--dict`). Run them on `main` first and put the red result in the PR text. The endless case runs under `timeout` and `ulimit -v`.

1. The five rows above: each one is refused before a source is read.
2. `for`, `in`, `Some`, `None`, `Ok`, `Err` with another target: refused. With the same target: accepted.
3. A keyword that takes the name of a built-in function, and a function name that takes a keyword: refused.
4. Two entries with one spelling and two targets, in both orders; the same JSON key twice: refused, with the same message each time.
5. An identifier entry whose `canonical` is no name of the built-in dictionary: refused.
6. Accepted: `kalau` for `IF`, used in a program that runs; a full copy of `dict/core_map.json` with one new word; the old format with a list of `identity` and `lexemes`; an empty dictionary.
7. Several conflicts: all are reported, sorted by spelling.
8. A variable with a normal name still works when a dictionary is given.

Tests of today that use `--dict` must stay green: `tests/v2_dictionary_identity.rs` (a full copy in which `BINA` is replaced by `CIPTA`), `tests/lex_stage2_card4_leftovers.rs` (an old dictionary that lists `C`), and three others. In the first one `BINA` keeps its meaning now: the user dictionary no longer removes it.

## 3. The change

All in `src/lexer/`.

1. `Lexicon::merge` compares instead of replacing. It collects every conflict and changes nothing when there is one. The two `remove` loops and the `retain` go away, with their comment.
2. One function decides whether a spelling is a word. It uses the same rule as the scanner for an identifier; do not write the rule twice.
3. A symbol from a user dictionary is accepted only when the built-in dictionary has it with the same target.
4. The built-in dictionary passes the same checks in a test, except the rule for symbols.
5. The scanner ignores an empty symbol, or cannot hold one. Test it without the loader.
6. Duplicate JSON keys: `serde_json` keeps the last one in silence. Read the two maps with a visitor that refuses a repeated key. No new crate.

`CInterop` with the spelling `C` stays as it is: it is skipped.

## 4. Messages

Proposed texts. The Malay texts need the Owner's approval, with a review record, before the merge. Codes come from the registry in the normal way.

| Key | English | Malay |
|---|---|---|
| `lexer.dictionary_conflict` | dictionary {path}: `{spelling}` already means {existing}, so it cannot mean {requested}; choose a spelling that is not used yet | kamus {path}: `{spelling}` sudah bermaksud {existing}, jadi ia tidak boleh bermaksud {requested}; pilih ejaan yang belum digunakan |
| `lexer.dictionary_spelling` | dictionary {path}: `{spelling}` is not a word; begin with a letter or `_`, then use only letters, digits and `_` | kamus {path}: `{spelling}` bukan perkataan yang sah; mulakan dengan huruf atau `_`, kemudian guna huruf, digit dan `_` sahaja |
| `lexer.dictionary_target` | dictionary {path}: `{spelling}` points to `{requested}`, which the language does not have | kamus {path}: `{spelling}` menunjuk kepada `{requested}`, yang tiada dalam bahasa ini |

`{existing}` and `{requested}` are the main spelling of the word, such as `if`, not the internal name `If`. An error in a dictionary has no source position; use the form of `lexer.dictionary_parse`.

## 5. Documents

The handbook gets one short section: add a word, what is refused, and one example of each. Say that a user dictionary no longer hides a built-in word: this is a change for people who used that. One changelog line, in the same words.

## 6. Out of scope

An override option, new characters in identifiers, upper and lower case rules, a new command, new words in the built-in dictionary (`SYN-3`), ranges (`SYN-2`).

## 7. Before the review

`cargo fmt`, `make integrity`, `make integrity-release`, MOD-01 `verify` (no record may change; if one does, stop and report it). This PR removes `SYN-1` from the sequence and marks `F-09` `ACTIVE`. Draft PR from `main`, pushed after the first commit and after each step.

## 8. Stop and report

A dictionary of the repository that needs to change a meaning; a built-in dictionary that fails its own rules; a change that reaches the parser or the gate.
