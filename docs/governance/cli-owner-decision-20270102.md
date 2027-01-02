# Owner decision: command-line work before the compiler interface

**Decision ID:** `OD-CLI-01`
**Date:** 2027-01-02
**Addressed to:** the reviewer and the implementation agent (Awang)
**Source:** the Owner's review draft "CLI Ergonomics and Compilation Observability", revision 01, of 2027-01-02
**Base checked:** `main` `59a0f7f` (PR #317); programs run with a release build of the compiler
**Extends:** `OD-POST-LEX-PLAN-01` and `OD-SYNTAX-01`

## Owner approval

| ID | Decision | Owner entry |
|---|---|---|
| K1 | One card, `CLI-1`, runs after `SYN-3` and before `C1` | **APPROVED** |
| K2 | It adds `--quiet` with `-q`, `--timings`, and `check --profile` | **APPROVED** |
| K3 | `--silent`, `--verbose` and `--quick` are not added. `--log` waits until `C2` has its result, and then needs its own decision | **APPROVED** |
| K4 | The false hash of `--secure` is removed | **APPROVED** |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written approval of all points on 2027-01-02, 15:14 MYT (UTC+08:00) | |
| Scope of signature | The points above. New or changed Malay messages need their own approval. It does not merge a PR and does not authorize library code, Stage C or a release | |

**Order from now on:** `SYN-1`, `F-09`, `O4`, `DIAG-1`, `SYN-2`, `SYN-3`, `CLI-1`, `C1` and the rest as before. The work order is [`cli-1-work-order.md`](cli-1-work-order.md).

## Reasons

| Option of the draft | Result | Reason |
|---|---|---|
| `--quiet`, `-q` | Added | Small, and useful for CI and for agents |
| `--timings` | Added | Shows the steps that ran, their time, and the target, profile and optimization that were used |
| `check --profile` | Added | An actor program passes `check` and is then refused by `compile` with the default profile. Checked |
| `--silent` | Not added | A second name for `--quiet` |
| `--verbose` | Not added | `--timings` shows almost the same facts |
| `--quick` | Not added | It is `--no-optimize` under another name. For the tool `count`, a build takes 123 ms and 77 ms without the passes; `check` takes 8 ms. For a small program the numbers are 30, 26 and 5 ms. For a fast edit cycle, `check` is the answer |
| `--log PATH` | Later | It carries most of the risk of the draft: paths that meet, files that are overwritten, a log that fails during a build. `compile app.ldx > build.log 2>&1` records the output today |
| `--diagnostics=json` | Stays in `C1` | No second format |
| `--color`, `--dry-run`, `--debug`, `--opt-level`, `--report` | Not in this work | As in the draft |

**`--secure` (K4).** The compiler writes a "module hash" and tells the user to compare it with a known good value. The hash is made from the **path** of the output file, not from its contents. Two different programs with the same output path got the same hash, `befdbca29d9aff3c`. A user who follows the text would accept a changed program. The option stays and writes its plan; the plan says that no integrity check is done. A real check is later work with its own decision.

**For `DIAG-1`.** The message `cli.actor_runtime_unavailable` says that actors have no runtime in this build and are "reserved for Phase B". That is out of date: `--profile actor` builds and links them. `DIAG-1` corrects it before `CLI-1` shows it from `check` as well.
