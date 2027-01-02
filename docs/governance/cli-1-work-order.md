# Work order: CLI-1, quiet output, timings and `check --profile`

**Date:** 2027-01-02
**For:** the implementation agent (Awang)
**Authority:** `OD-CLI-01` ([decision](cli-owner-decision-20270102.md))
**Starts when:** `current-authority.md` marks `CLI-1` `ACTIVE`

## 1. Goal

A build can be quiet, can show where its time goes, and `check` can test the profile that the build will use. Without a new option nothing changes, except the text of `--secure`.

## 2. Options

| Option | Commands | Meaning |
|---|---|---|
| `-q`, `--quiet` | `compile`, `check` | No status lines after success. Errors, warnings, the linker's own output, files and exit codes stay as they are |
| `--timings` | `compile`, `check` | One block on stderr after the work, also with `--quiet` and also after a failure |
| `--profile NAME` | `check` (new) | Same names as `compile`. **No default:** without it, `check` does what it does today |

`-s` stays `--secure`. `test`, `tokens`, `tool`, `logo` and `self-check` do not change.

### `check --profile`

`check` then also reports what `compile` refuses because of the profile, before it generates code: a profile without an implementation, actors without `--profile actor`, and a service. One function holds these tests, and both commands call it. The result and the message are the same in both. It is no proof that code generation or linking succeeds; the help text says so.

### `--timings`

```text
native x86_64-unknown-linux-gnu, profile std, optimized
  front end      2.1 ms
  code          40.0 ms
  optimize      45.7 ms
  link          21.9 ms
  total        110.2 ms
```

The numbers are an example.

1. `front end`: read, dictionary, parse, modules, lowering and `semantic_gate`. `code`: LLVM module, its check and the object file. `optimize`: the passes and the check after them. `link`: runtime files and linker. `total` is measured on its own.
2. A step that did not run has no line. A step that failed has its time and the word `failed`; later steps have no line.
3. The first line shows what was really used: `optimized` only when the passes ran (not for `--no-optimize`, freestanding, WebAssembly, or an object with a helper name). `check` shows the profile only when it was given, and nothing about optimization.
4. Use `std::time::Instant`. Without the option, take no time. The times are in no file, IR or object.

## 3. The change

1. `driver::compile` has twelve arguments. Put `language`, `quiet` and `timings` in one small struct and pass it in the place of `language`. No global state and no new crate. No test calls `driver::compile` today; check this again.
2. `say` gets the struct and returns at once when `quiet` is set. Error and warning lines do not go through it.
3. `codegen` returns the time of the passes, or nothing when they did not run. It prints nothing.
4. `--secure` (K4): remove `compute_module_hash`, the hash in the file and in the message, and the verification steps that compare it. The file says: "No integrity check is done. This file is a plan." Correct every document that says more.

## 4. Messages

All texts are in the catalog in English and Malay. The Malay texts need the Owner's approval with a review record before the merge. Proposed:

| Key | English | Malay |
|---|---|---|
| `cli.security_plan_written` | Security plan written to {path}; it is only a plan, no integrity check is done | Pelan keselamatan ditulis ke {path}; ini hanya pelan, tiada semakan integriti dibuat |
| `cli.timing_front` | front end | bahagian depan |
| `cli.timing_code` | code | kod |
| `cli.timing_optimize` | optimize | optimum |
| `cli.timing_link` | link | paut |
| `cli.timing_total` | total | jumlah |
| `cli.timing_failed` | failed | gagal |

For the words of the first line (`profile`, `optimized`, `not optimized`) propose keys in the same way.

## 5. Tests

First commit: `tests/cli1_output.rs`, through the real program, with its red result on `main` in the PR text. Every case compares stdout, stderr and the exit code.

1. `compile --quiet` and `-q`: both outputs are empty, and the program runs with the right result. The same for `--object-only`, `--emit-ir`, freestanding, WebAssembly and `--secure`: the same files as without it.
2. `--quiet` with a source error, a missing file, a bad dictionary, an unknown grant and a linker that fails (`LOGICODEX_LINKER`): stderr and exit code are equal to those without it.
3. `--quiet` keeps a warning (a service with a capability that is well formed and not standard, through `check`).
4. Without the new options, both outputs are as on `main` for a success and a failure of each command.
5. `--timings`: the lines that must be there and those that must not, for `compile`, `--no-optimize`, `--object-only`, freestanding, WebAssembly, `check`, a source error and a linker error. Each time is a number that is not negative; the sum of the steps is not more than `total`, apart from rounding. No test compares a time with a limit.
6. Two builds, with and without `--timings`, give the same bytes.
7. `check --profile`: an actor program with `std` is refused with the message of `compile`, and accepted with `actor`; `safe` and `service` are refused; without the option the program is accepted, as today.
8. `--secure`: no hash in the file or in the message, and the sentence of section 3.
9. Both languages, for each new text.

## 6. MOD-01

Only the `help` lane may change (`sub:compile` and `sub:check`), with a successor `CLI-1-HELP`. Another change: stop and report it.

## 7. Documents

The handbook gets one short section: the three options, and the advice to use `check` while editing. One changelog line; it names the hash of `--secure` openly. The PR removes `CLI-1` from the sequence and marks `C1` `ACTIVE`.

## 8. Left for C1

C1 chooses the option for JSON and its channel. It must say what happens with errors in the command line itself: `clap` prints those, not our catalog. Nothing in this card writes or prepares JSON.

## 9. Before the review

`cargo fmt`, `make integrity`, `make integrity-release`, MOD-01 `verify`. Draft PR from `main`, pushed after the first commit and after each step.

## 10. Stop and report

A public function that must change for a caller outside the repository; a status line that a tool or test needs; a change of the semantic path; a real need for `--log`.
