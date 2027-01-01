# Owner decision: DGO-BC cards D2 and D3

**Decision ID:** `OD-DGO-BC-SELECT-01`
**Date:** 2027-01-01
**Addressed to:** the reviewer and the implementation agent (Awang)
**Report:** `docs/governance/reviews/dgo-bc-review-report.md` (PR #301)
**Base:** main `4b74aca`, tree `3fcdddb0ca3ca5832064ae07f3d5d9bee72d5820`
**Extends:** `OD-POST-LEX-PLAN-01`, `OD-AUDIT-20261231-01`, `OD-MOD-BC-LEX-ALIGN-01`
**Commit this file verbatim as:** `docs/governance/dgo-bc-selection-owner-decision-20270101.md`, in the D2 PR

## Owner approval

| Item | Owner entry |
|---|---|
| D2: documentation repair and R1 | **SELECTED** |
| D3: a small script for successor baselines (R3, reduced) | **SELECTED** |
| R2, orientation index | **NOT SELECTED**. A run already answered correctly from three files; a shorter authority file helps more |
| R4, list of Malay texts | **NOT SELECTED**. No saving was shown |
| D4 | Not used |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written approval of 2027-01-01, 08:26 MYT (UTC+08:00) |
| Scope of signature | The selection above. Sections 1 to 5 are directions prepared for the Owner; they are in force when the Owner gives this file to the agent. This decision does not merge a PR and does not authorize Stage C or a release |

Order: D2, then D3. One PR each. Neither changes `src`, `lib`, `dict`, the tools, the language or a MOD-01 record.

## 1. Card D2, part A: documentation repair

| # | File | Change |
|---|---|---|
| A1 | `docs/architecture/current-authority.md` | Move the three notes above the main heading, and everything from `### CPB-2S status record` to the line before `## Residual debt disposition`, to `docs/archive/current-authority-history-20270101.md` |
| A2 | The same file | Put one table `## Closed milestones and decisions in force` in that place: Stage A, Stage B, MOD-BC and LEX-BC, each with its closure record; the Stage B decision register and the diagnostic identity registry, both still in force; the naming rule NR-2; the approved RFCs that the track table names |
| A3 | `README.md` | Move the Stage B closure note below the title block |
| A4 | `docs/stdlib/core-trust-state.md`, two places | Say that `[]T` is accepted as a parameter view, and is rejected in the other positions. Take the positions from the compiler and its tests, not from this line |
| A5 | `docs/DOCUMENTATION_POLICY.md`, lines 90 to 92 | Say what `tests/documentation_examples.rs` checks today, and that other documents are still checked by hand |
| A6 | `docs/white-paper/src/appendix-rujukan.md`, `ch08-governance.md` | Point the broken link to `docs/archive/WHITE_PAPER_v121.md` |

Rules for A1:

- The moved text stays word for word. Only relative links change, so that they work from the new folder. Show this in the PR: compare the removed lines with the archive file after the links are normalized.
- The archive file starts with a note: historical, not in force, and where the current record is. It must not contain the heading `Active owner-locked sequence`.
- The first line that begins with `Status:` in `current-authority.md` stays `Status: Active`; the Gatekeeper reads it.
- Before the move, list each statement in the old text that is still a rule, and its place after the move. A rule without a place: stop and report.
- Target: `current-authority.md` at 11,000 bytes or less (today 20,652). A rule is never removed to reach it.

## 2. Card D2, part B: one source for the active sequence (R1)

The list in `current-authority.md` is the only copy. `verify_authority_docs.py` and its test no longer contain the text of a card. The gate checks the form and the authority of each line instead. Form:

```text
1. `D3` | ACTIVE | successor-baseline script | `OD-DGO-BC-SELECT-01`
```

The section holds these lines after D2 is merged, in this order:

| Cards | State | Work | Decision |
|---|---|---|---|
| `D3` | ACTIVE | successor-baseline script | `OD-DGO-BC-SELECT-01` |
| `O1`, `O2`, `O3` | NEXT | optimization for native builds | `OD-POST-LEX-PLAN-01` |
| `F-09` | NEXT | diagnostic for a full stack | `OD-AUDIT-20261231-01` |
| `O4` | NEXT | OPT-2, review only | `OD-POST-LEX-PLAN-01` |
| `DIAG-1` | NEXT | one diagnostics PR for the LEX-BC findings | `OD-DGO-BC-SELECT-01` |
| `C1`, `C2`, `C3`, `C4` | NEXT | compiler interface | `OD-POST-LEX-PLAN-01` |
| `C5` | NEXT | RFC for ARG-1 and IO-1, then STOP | `OD-POST-LEX-PLAN-01` |
| `N0`, `N1` | DOCUMENTS | NCL-BC inventory and RFC, then STOP; may run beside a code card | `OD-POST-LEX-PLAN-01` |

`DIAG-1` is a new name for the item that was called "LEX-BC findings". `F-09` comes after O3, so that its cost is measured alone against the O3 results.

The gate fails when:

1. a line does not have the form, or the numbers are not 1, 2, 3 and so on;
2. a state is not `ACTIVE`, `NEXT` or `DOCUMENTS`;
3. there is not exactly one `ACTIVE` line, or it is not the first line;
4. a card stands in two lines;
5. a decision ID is not declared as `**Decision ID:**` in exactly one file below `docs/governance`;
6. a card ID does not appear as a whole word in that decision file;
7. the section is missing or empty, or a second document has its heading. This check exists and stays.

Each of the seven has a negative self-test that uses invented card names and a temporary folder. Show red and green for each. All other checks of the gate stay as they are.

This is not the same control as before. The old gate locked the exact words, so each change needed three files, and it protected an old status as well as a correct one. The new gate does not notice a changed description. It does notice a card that no Owner decision names. The Owner accepts this exchange.

**Rule for a status change.** The PR that completes a card removes that card from its line, and marks the next authorized card `ACTIVE`. A line with no card left is removed. No separate status PR is made. When the next step needs the Owner, the line stays `NEXT` and check 3 allows a list without an `ACTIVE` line only if the section has the line `Waiting for the Owner: <reason>`. Write this rule in `current-authority.md`.

## 3. Card D3: `scripts/dev/mod_bc_successor.py`

It does the steps that section B3 of `OD-MOD-BC-LEX-ALIGN-01` leaves to the hand. The rules of B3 do not change.

| Command | What it does |
|---|---|
| `compare` | Captures twice into scratch folders, requires two identical runs, and lists each changed, added and removed record with its lane, path, variant and changed fields. Writes nothing in the repository |
| `write <ID> --decision <ID> --reasons <file>` | Does `compare`. Then copies the five members unchanged to `baseline-history/<ID>/`, writes `successor.json` and `SHA256SUMS`, and writes the new baseline members with a new `digest.json` |
| `check <ID>` | Read-only. Checks the sums of the folder, and that `successor.json` declares exactly the difference between its predecessor and the successor. The successor is the baseline, or a folder given with `--successor` |

Requirements:

- **No file in `harness-lock.json` changes.** The script starts the same capture test, with the same environment, as `mod_bc_baseline.sh`. If this cannot be done without a change to a locked file, stop and report.
- `write` needs a clean tree and a reason for every changed, added and removed record. A reason can name a group by lane and path. A record without a reason, and a reason that matches no record, are both errors.
- `write` refuses an ID that exists. It never changes an older history folder.
- `perf.json` is never replaced. A change in `corpus.json` or `env.json` is an error, unless an option declares it; the option and the reason go into `successor.json`.
- After any error, the repository is as it was before.
- The folder has the layout and the schema `mod-bc-successor-v1` of `AUD-ACTOR-1`. Older folders use several layouts. They stay as they are, and `check` says that it does not support them.
- The result is accepted only by the existing `mod_bc_baseline.sh verify`. The script does not replace it.
- Python standard library only.

Tests, in `scripts/dev/test_mod_bc_successor.py`, with small invented records in a temporary folder and without a compiler: each command, each refusal above, an interrupted `write`, and two captures that differ. Run `check AUD-ACTOR-1` against the real baseline once and put the output in the PR. Add the self-test to the quick and the full integrity gates, beside the others.

No migration, no compression, no new archive format. Size: about 400 lines with tests is enough. If it needs much more, stop and report.

## 4. After D3: comparison and closure

In the D3 PR, add a section `After` to the report:

- the orientation prompt of report section 2, unchanged, three runs, same model if it is available: files, bytes, tokens, time and errors, beside the old values;
- the size of `current-authority.md` before and after, and the number of files that a status change touches;
- for the successor script: the steps by hand before and after. Claim no time that was not measured.

A result that is not better is reported as such. Write the correct answers before the runs.

D3 ends with a stop. The list then has no `ACTIVE` line and says `Waiting for the Owner: closure of DGO-BC`. O1 starts after the Owner closes DGO-BC.

## 5. LLVM 23.1.x: correction

Section 2 of `OD-AUDIT-20261231-01` asks for a passing MOD-01 `verify` after a move of the LLVM pin. That cannot happen without a successor baseline: `env.json` and `perf.json` contain the exact version, and `toolchain/llvm.lock.json` is in the harness lock. The third condition is therefore read as follows:

- `records.jsonl` and `corpus.json` stay byte-identical. If one changes, stop and report.
- The same PR updates the harness lock, and writes a successor baseline with the new `env.json` and a new measurement in `perf.json`. This is the only case in which `perf.json` is replaced.

The approval of any 23.1.x version stays. No such move is part of D2 or D3.

## 6. Gates for each PR

`cargo fmt --check`, clippy, `make integrity`, `make integrity-release`, MOD-01 `verify`, and the link check of D1 (living documents: zero broken links after D2). Changelog: one line for each PR. Label `size-exception` above 500 lines. The reviewer checks each PR before the merge.

## 7. Stop and report if

- a moved text contains a rule that has no place in the new file;
- a gate must become weaker than section 2 says;
- a MOD-01 record changes;
- a locked harness file, a verbatim decision or an old history folder must change;
- one of the two cards needs a second PR.

---

*End of decision.*
