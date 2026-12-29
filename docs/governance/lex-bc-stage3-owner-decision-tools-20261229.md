# Owner decision: the card 7 programs become the default Logicodex tools

**Decision ID:** `OD-LEX-BC-STAGE3-02`
**Date:** 2026-12-29
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `891626b` (PR #284, card 6)
**Extends:** `OD-LEX-BC-STAGE3-01`, card 7
**Commit this file verbatim as:** `docs/governance/lex-bc-stage3-owner-decision-tools-20261229.md`, in the first commit of card 7a

## Owner approval

| Item | Owner entry |
|---|---|
| Direction | The Owner asked on 2026-12-29 at 20:06 MYT (UTC+08:00) that the card 7 programs also become permanent tools of Logicodex, called when needed and present by default |
| Details in sections 1 to 5 | Prepared by the drafting assistant at that request. In force when the Owner gives this file to the agent |
| P0-5 | **NOT AUTHORIZED**. It needs its own yes after card 7c |
| Owner | Mohamad Supardi Abdul, GitHub account `msa-studio` |

This decision does not authorize a release, NCL-BC, Stage C, a query slice, a package manager or a general `run` command. LEX-BC is not closed.

---

## 1. Result

One command calls a tool that is written in Logicodex and is part of the compiler binary:

```text
logicodex tool list
logicodex tool sort numbers.txt
logicodex tool count names.txt
logicodex tool tolerance readings.txt 9.80 10.20
logicodex tool bytes report.txt
```

Card 7 becomes three PRs:

| Card | Result |
|---|---|
| 7a | The four programs, as `.ldx` source with tests. Proves the exit workloads |
| 7b | `logicodex tool`, which builds and runs them |
| 7c | Interim report and P0-5 packet, then **STOP** |

---

## 2. Card 7a: the programs

Each program is a small module with the logic and a short `main` that reads, calls the module and prints. The proof test and the tool use the same module.

| Tool | Module proves | Input | Output |
|---|---|---|---|
| `sort` | generic sort and search with a comparator (**required**, RFC section 5.5) | one `U64` number per line; optional number to find | the sorted numbers; with a number to find: its first position, from 1, or `not found` |
| `count` | fixed-capacity vector and map with owned text (**required**, RFC section 5.5) | one text per line | each different line and how many times it occurs, in order of first appearance |
| `tolerance` | typed errors, `match`, `?`, modules | one decimal number per line, at most 3 decimals; minimum; maximum | total, pass, fail, invalid, lowest, highest |
| `bytes` | checked buffer work on a whole file, in parts | any UTF-8 text file | bytes, lines, sum modulo 256, CRC-32 |

**Tests of the modules, in English and Malay, from an importing file:**

- `sort`: values above 2^63 and a user struct; empty, one element, full, equal keys, present and absent.
- `count`: insert, find, replace, remove, swap, empty, full, one below, at and above capacity; a use after move is rejected.
- `tolerance`: limits 980 and 1020 with 980, 1000, 1020, 979, 1021 and one invalid line give total 6, pass 3, fail 2, invalid 1, lowest 979, highest 1021. Also an empty input, all invalid, equal limits, and a minimum above the maximum.
- `bytes`: a file without a last line end, a file longer than one part, and a character of several bytes on the border of two parts. CRC-32 of `123456789` is 3421780262.

Expected results come from an independent model or a hand calculation in the Rust test, never from compiler output.

**Rules for a tool:**

- It never gives a partial or shortened result. Too many lines, a line that is too long or a number that does not fit stops it with a clear message and an exit code.
- Its limits are constants at the top of the file, and its help shows them. Start with at least 10,000 numbers for `sort`, and 1,000 different lines of at most 64 bytes for `count`.
- It only reads. It never writes, deletes or uses the network. It is built with `console` and `storage.read` only.
- Results go to standard output, one item per line. Messages go to standard error.

| Exit code | Meaning |
|---|---|
| 0 | done; for `tolerance`, no value failed and no line was invalid |
| 1 | done; for `tolerance`, at least one value failed or one line was invalid |
| 2 | wrong or missing argument |
| 3 | file not found, or no permission |
| 4 | the file is not UTF-8 text |
| 5 | another read error |
| 6 | a limit of the tool was reached |
| 7 | the input has a line that the tool cannot read as a number (`sort`) |

---

## 3. Card 7b: `logicodex tool`

- **Embedded:** the sources are in the compiler binary, because a release contains only that file. They work without the repository and without `LOGICODEX_STD`.
- **Run:** the command writes the sources to a new private temporary folder, builds with the normal compile path, runs the program in the user's current folder, passes on its output and exit code, and removes the folder, also after an error. Two calls at the same time do not disturb each other. `logicodex test` already builds and runs in this way; share that code.
- **Arguments:** the language has no program arguments today, and this decision adds none. The command sends the arguments to standard input, one per line, and closes it. The program reads them with `stdin_read_line`. An argument with a line end, or longer than the tool accepts, is exit code 2 before the build. A file name with spaces works.
- **Help:** `logicodex tool` and `logicodex tool list` show each name, one line of description and its arguments. An unknown name shows the list and gives exit code 2.
- **Language:** `--lang` applies to the messages of the command. New texts are in the message catalogue in English and Malay. Tool names stay in English.
- **Linker:** building needs the system linker, as `logicodex compile` does. When it is missing, say so in one clear message.
- **Source of truth:** one copy of each source in the repository. A test checks that the embedded text is that file, and that every tool builds and runs from an empty folder with no repository.
- **Surface:** one additive subcommand. No existing command, option, output or exit code changes. No cache, plug-in, download or user-installed tool.

---

## 4. Card 7c: report and P0-5 packet

As card 7 of `OD-LEX-BC-STAGE3-01` says. The byte buffer measurement of 64, 1,024 and 16,384 bytes, by value and by `INOUT`, uses the `bytes` module. Mark each number as measured or inferred. For each tool, state what P0-5 would remove: a copy, an `INOUT` that only reads, or a limit.

List the open findings: an array literal or fill is allowed only in a `let`; `[Some(250); 2]` does not take `Option<U8>` from the annotation; an owned record inside `Option` cannot be read in place; `a[1].f(5)`; the text for a missing field in `s.zz(1)`; `logicodex_sleep` in a message; the second diagnostic for `Ph<4294967300>`; files that are not UTF-8 cannot be read; and no program arguments.

Then stop for the Owner's decision.

---

## 5. Rules

- The rules of `OD-LEX-BC-STAGE3-01` section 5 stay. No new language feature, builtin or runtime ID. If a tool needs one, reduce the tool and report it.
- A compiler defect gets its own repair PR first.
- If the new `.ldx` files enter the MOD-01 corpus, declare them as new members under `OD-MOD-BC-LEX-ALIGN-01` section B3. No existing record changes.
- 7a and 7b stay in draft until the reviewer has checked them.
- README and HANDBOOK describe the tools in 7b, with the same limits and exit codes as this file.

*End of decision.*
