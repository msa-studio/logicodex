# Owner decision — MOD-12 target policy: Stage 1 move set, Stage 2 edit-design gate

**Decision ID:** `OD-MOD-BC-12-TARGET-01`
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-12 target policy boundary and exact API"
**Base checked:** `origin/main` = `b02f55f50ba85a6f1f392a16b9cb4347f50fa197` (MOD-11, PR #221)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-12-target-policy-20261221.md`, first commit of the MOD-12 PR.

---

## 1. Findings (owner side, on `b02f55f`)

1. **The "existing cross-check test"** is `syscall_numbers_match_the_linux_x86_64_table_and_the_os_module` in `src/codegen/tests.rs` (line 644). It pins the codegen syscall constants to literal values, and on Linux hosts compares them with `crate::os::syscall::linux`. `os::syscall::linux` is `#[cfg(target_os = "linux")]`, so codegen cannot read it on other hosts. That is why codegen keeps its own constants. "`os/` stays the single source" therefore means: no new authoritative table, and the codegen constants stay pinned by this test. It does not mean codegen imports `os::syscall`.

2. **Target-specific code lives in four places today:**

   | Location | What |
   |---|---|
   | `src/codegen.rs` 76–140 | 6 Linux constants, `IndexFailureAction`, `index_failure_action`, `runtime_failure_action` |
   | `src/codegen/io.rs` | `LINUX_X86_64_SYS_READ`/`OPEN`/`CLOSE` (`pub(super)`), `PREAD64` (private), and the inline-asm emitters `io_syscall_helper`, `io_syscall4_helper`, `io_syscall_helper_n` (private) |
   | `src/codegen/failure.rs` | `runtime_failure_fn_for`, with inline asm for `rt_sigprocmask`, `write` and `exit_group` |
   | `src/codegen/text.rs` line 340 | a match on `IndexFailureAction::LinuxX86_64Syscall` |

3. **What the move tools can and cannot do here:**
   - The coordinator items are private in `src/codegen.rs`, so R1 lets them reach `pub(in crate::codegen)` from `codegen/target/*`.
   - The `io.rs` items cannot move by tools. The `pub(super)` constants would become *narrower* (`crate::codegen::target`) when moved unchanged, and changing them is a replacement, which `--wiring` rejects. The private ones would need *widening*. Both are edits.
   - "A dummy target touches only `codegen/target/`" needs `io.rs`, `failure.rs` and `text.rs` to stop naming Linux specifics, which is also an edit.

4. **Classification sites:**
   - 2 class-I `ice` sites anchored in `runtime_failure_action`;
   - 2 class-I `ice` sites anchored in `io_syscall_helper_n`;
   - plus the sites in `runtime_failure_fn_for`.

   Any edit that moves these into new functions changes `anchor.function`. That is not pre-approved.

## 2. Answers

- **Representation: Choice A.** `TargetPolicy` is an enum with `match` dispatch, no trait object, and not public. It is declared `pub(super)` from `src/codegen/target/mod.rs`, which means reach `crate::codegen`.
- **Q1 — target selection: yes, exactly as today.** `Native` selects Linux x86_64 only when `arch == "x86_64"` and a triple component equals `"linux"`. Every other hosted triple, and wasm, fails closed with **byte-identical** error text.
- **Q2 — `RuntimeFailure` stays in `failure.rs`.** Only target-specific action selection and emission move.
- **Q3 — yes.** Generic `io.rs` code stays. Syscall numbers and the inline-asm syscall emission go to `codegen/target/linux_x86_64.rs`.
- **Q4 — `tests/codegen_target_policy.rs` is approved.** Its content is fixed in Stage 2 (§4).
- **Q5 — `src/codegen.rs` ≤ 300 lines** is binding on the final HEAD.

## 3. Stage 1 — move only (no further questions needed)

**Layout:**

- `src/codegen/target/mod.rs`
- `src/codegen/target/linux_x86_64.rs`
- `src/codegen/target/freestanding.rs`
- `src/codegen/target/wasm.rs`

Register these four paths in `move_paths`. `src/codegen.rs` declares private `mod target;` (T1).

**Move from `src/codegen.rs` (default mode, zero mismatches):**

| Destination | Items |
|---|---|
| `target/linux_x86_64.rs` | `LINUX_X86_64_SYS_WRITE`, `LINUX_X86_64_SYS_RT_SIGPROCMASK`, `LINUX_X86_64_SYS_EXIT_GROUP`, `LINUX_SIG_BLOCK`, `LINUX_KERNEL_SIGSET_BYTES`, `LINUX_X86_64_SIGPIPE_MASK` |
| `target/mod.rs` | `IndexFailureAction`, `index_failure_action`, `runtime_failure_action` |

**Wiring** (`--wiring --surface-base b02f55f`):

- R1 `pub(in crate::codegen)` on the moved items where they are used outside their file;
- R2 `pub(super) mod linux_x86_64;` in `target/mod.rs`;
- non-`pub` `use` lines in the users (`failure.rs`, `text.rs`, the coordinator);
- `#[cfg(test)] use …;` (W1) in the coordinator, so the extracted tests and the cross-check test still resolve by name. `tests.rs` stays byte-identical.

`freestanding.rs` and `wasm.rs` stay empty until Stage 2.

**Metadata:** the 2 `runtime_failure_action` sites change `file`/`anchor.file`/`line` under the standing rule.

**Stage 1 acceptance** (on the last Stage 1 commit):

- `verify` twice with zero diff;
- `cargo test --lib codegen`, including the cross-check test;
- `architecture_fitness`;
- `cpb3_api_freeze`.

Then **stop and send the Stage 2 edit design packet** (§4). Do not edit before it is approved.

## 4. Stage 2 — edit, gated by an Edit Design Packet (EDP)

Send `MOD-12-EDP.md` as an OWNER-QUESTION before any `edit:` commit. It must contain all of the following.

1. **`TargetPolicy` API.**
   - The variants. They must cover Linux x86_64, freestanding, wasm and unsupported hosted, with no other behaviour.
   - The selector, which absorbs `runtime_failure_action`'s target/triple logic.
   - Every method, with exact signatures, and which target file implements each arm.
2. **The call-site table.** Every edited line in `io.rs`, `failure.rs`, `text.rs` and the coordinator: old → new. Generic logic stays where it is; only target-specific constants, asm and matches are replaced by policy calls.
3. **The items that move into `target/`** in Stage 2: the `io.rs` syscall constants, the `io_syscall*` emitters, and the Linux failure-body asm from `runtime_failure_fn_for`. For each, give its new visibility. Nothing may be wider than `pub(in crate::codegen)`.
4. **The metadata plan.** Every classification site whose `anchor.function` changes: old → new function, with `key`, `class` and `text` unchanged and the site count unchanged. This list is what the owner approves, since it is not pre-approved.
5. **The test design for `tests/codegen_target_policy.rs`.** A source-scan test that fails if any Linux-specific token appears in `src/codegen/**` outside `src/codegen/target/**`. Tokens: the `LINUX_` prefix, `"syscall"` asm templates, `{ax}`/`{r10}` register constraints, `x86_64` triple parsing, and `LinuxX86_64` variant paths. `src/codegen/tests.rs` is exempt. List the exact token set, and show that the test fails on today's `main` and passes after Stage 2.
6. **Evidence plan:**
   - equivalence zero diff;
   - IR identical for hosted and freestanding fixtures;
   - QEMU freestanding run unchanged;
   - `nm -u` unchanged;
   - the cross-check test unchanged and green.

**Rules for the EDP:**

- No public path changes.
- No second syscall table.
- Error texts byte-identical.
- No behaviour change on any target.
- The coordinator at most 300 lines at the end.

**Stop at any point if:**

- a public path would change;
- a trait object or dynamic dispatch would be needed;
- a syscall number would be defined twice outside the pinned set;
- generic I/O logic would have to move;
- the cross-check test would need editing.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
