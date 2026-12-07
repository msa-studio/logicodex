# RFC-B-IO: Stage B Files and I/O

Status: `APPROVED_DECISIONS_IO_1_IO_7_D15` — decisions fixed by owner `adyabd79`
at section 12 of
[`../governance/stage-b-master-decisions-and-pr-plan.md`](../governance/stage-b-master-decisions-and-pr-plan.md)
(section 4.4 and D15 in section 3.2; machine-readable in
[`../governance/stage-b-decisions-final.json`](../governance/stage-b-decisions-final.json)).
Written by plan card PR-03 (docs only). Implementation is authorized only
through plan card PR-17; nothing in this RFC is implemented by PR-03.

Supersedes: [`std-file-io-boundary.md`](std-file-io-boundary.md) (CPB blocker
record). That record stays in force as the description of the current
implemented surface until PR-17 replaces its negative guard
(`tests/p1b5_file_io_boundary.rs`) with positive tests.

Baseline: `8c767a8` (#151).

## 1. Scope

Whole-file text read and write, stdin line read, stdout and stderr text write,
and a file-existence probe, on hosted Linux x86_64 only. The caller supplies
every buffer. No handle type, no heap, no libc.

Out of scope (plan section 10 future register; the implementing agent stops if
any is needed): file handles, streaming or partial reads, seek, directories,
metadata, binary I/O, heap buffers, libc or runtime-library calls, regions,
non-Linux and WASI hosted targets, `std.path` operations (PR-18), `PAPAR` text
output (PR-08).

## 2. Decisions

### IO-1 — Hosted Linux x86_64 capability and target gate

The I/O intrinsics exist only when both hold:

1. the target is hosted Linux x86_64;
2. the A17-1 I/O gate grants the required capability (amendment A17-1, see
   [`../governance/stage-b-pr17-amendment-a17-1.md`](../governance/stage-b-pr17-amendment-a17-1.md);
   it replaces the earlier reference to an "existing capability gate", which did
   not exist). The gate is a target class plus three grants: `console`
   (`stdin_read_line`, `stdout_write`, `stderr_write`; granted by default on
   hosted Linux x86_64), `storage.read` (`file_read_text`, `file_exists`) and
   `storage.write` (`file_write_text`), both denied by default and granted by
   `[capabilities] storage_read/storage_write = true` in `logicodex.toml` or by
   `--grant storage.read,storage.write`. The target class is derived in
   `main.rs` from the real LLVM triple.

`--grant` is supported on `check` and `compile` only; there is no `run`
subcommand in PR-17 (amendment A17-2.2; `logicodex run` is FUT-36). Grants
authorize I/O at compile time, checked by `semantic_gate`. They are not a
runtime sandbox: a compiled program performs the I/O its source contains, and
the executable performs no grant check when it runs.

Freestanding targets and every other target (including other hosted targets)
are rejected at compile time with the planned diagnostic
`IoUnavailableOnTarget` (plan section 5.3; allocated by PR-17). A missing
capability is rejected with `IoCapabilityDenied`. `semantic_gate` performs both
checks, target first, then grant; codegen's defensive invocation does not create a second
authority. A freestanding object must gain no undefined symbol, allocator or
libc call from this feature.

### IO-2 — `IoError`

> **Amendment A12-1.3 (PR-12).** `IoError` is a compiler-provided built-in enum,
> registered by the compiler next to `Option` and `Result`; it is **not** defined
> in `lib/core/io_error.ldx`, because Module System Stage 0 cannot export enums
> and the PR-17 intrinsics must return a type the compiler already knows. The
> type itself moves from PR-17 to PR-12 (PR-12 adds no I/O intrinsic); users
> cannot redeclare it (`DuplicateDefinition`). PR-17 keeps the I/O intrinsics and
> replaces the legacy `lib/core/io_error.ldx` by a documentation-only stub (or
> removes it). Variants below are unchanged. See
> [`../governance/stage-b-pr12-amendment-a12-1.md`](../governance/stage-b-pr12-amendment-a12-1.md).

`IoError` is a plain enum, provided by the compiler (see the amendment above),
with exactly these variants, in this order:

| Variant | Meaning |
|---|---|
| `NotFound` | path does not exist (`ENOENT`) |
| `PermissionDenied` | access refused (`EACCES`, `EPERM`) |
| `TooLarge` | content does not fit the caller buffer capacity N |
| `InvalidUtf8` | bytes read are not valid UTF-8 |
| `EndOfInput` | `stdin_read_line` at end of input with no bytes read |
| `Interrupted` | `EINTR` persisted past the retry bound (IO-6) |
| `Other` | every other failure, including NUL in a path (IO-7) |

It carries no payload and has no raw errno. Its ownership class is Copy under D5 (no Affine payload). Results
use `Result<I64, IoError>`; the `Ok` value is the byte count.

### IO-3 — Whole-file operations, no handles

Stage B has no file handle type. Every operation opens, transfers and closes
the descriptor inside one intrinsic call, so no handle lifetime or
close-on-drop policy exists. A descriptor opened by an intrinsic is closed on
every path out of that intrinsic, including every `Err` path.

### IO-4 — Intrinsics

Names are English in code; Malay aliases live only in `dict/` (NR-1).

| Intrinsic | Result | Behavior |
|---|---|---|
| `file_read_text(path, UBAH buf: STR[N])` | `Result<I64, IoError>` | Reads the whole file into `buf`; `Ok(n)` with `buf` holding n bytes. If the file exceeds N bytes: `Err(TooLarge)` and `buf` is left empty (no partial content). |
| `file_read_at(path, offset: I64, UBAH buf: STR[N])` | `Result<I64, IoError>` | IO-9 (A28-2): reads from byte `offset` into `buf`; see IO-9 below. |
| `file_write_text(path, text)` | `Result<I64, IoError>` | Creates or truncates the file and writes all of `text`; `Ok(n)` bytes written. |
| `file_exists(path)` | `Bool` | `true` iff `open` for read succeeds (then closes). Any failure, including `PermissionDenied`, yields `false`; this probe has no error channel. |
| `stdin_read_line(UBAH buf: STR[N])` | `Result<I64, IoError>` | Reads one line into `buf` without the trailing newline; `Ok(n)`. `Err(EndOfInput)` at EOF when no byte was read; a final line with no newline is returned as a line. `Err(TooLarge)` if the line exceeds N, with `buf` left empty; IO-8 (A28-2): the rest of that line, up to and including the newline (or EOF), is then read and discarded, so the next call starts at the following line. |
| `stdout_write(text)` | `Result<I64, IoError>` | Writes all of `text` to fd 1; `Ok(n)`. |
| `stderr_write(text)` | `Result<I64, IoError>` | Writes all of `text` to fd 2; `Ok(n)`. |

Rules common to the table:

- A short `write` is continued until all bytes are written; progress is not
  counted against the `EINTR` bound.
- `stdout_write`/`stderr_write` map `EPIPE` and every other errno to
  `Other`. They do not invoke the D1 failure policy, which covers runtime
  checks only.
- `stdin_read_line` consumes no more bytes than the line and its newline
  (one `read` of one byte at a time), so an `InvalidUtf8` failure leaves
  later lines unread. A `TooLarge` failure consumes the rest of the over-long
  line and its newline (IO-8, A28-2) and no more. Bytes already consumed are
  not pushed back.
- Whole-file read needs one extra byte of stack scratch to detect N+1 bytes
  without a heap; this is a stack local inside the lowering, not a buffer
  visible to the program.
- On every `Err` return `buf` has length 0. On `Ok(n)` `buf` has length n and
  n ≤ N.

### IO-9 — `file_read_at` (A28-2)

`file_read_at(path: STR[P], offset: I64, UBAH buf: STR[N]) -> Result<I64, IoError>`
(Malay primary name `fail_baca_pada`). Grant `storage.read`, hosted Linux
x86_64 only, class-U rejection on other targets through the IO-1 gate, and the
same parameter modes as `file_read_text`. Lowering is inline `open` +
`pread64` (syscall 17) + `close`: no new runtime file and no heap.

| Case | Result | `buf` |
|---|---|---|
| bytes available at `offset` | `Ok(n)`, `n` ≥ 1: bytes copied, ending at the last complete UTF-8 scalar that fits in N. The caller advances `offset` by `n`; no offset state is kept | the decoded text |
| `offset` at or past EOF | `Ok(0)` | empty |
| `offset` < 0 | `Err(Other)`, checked before any syscall | empty |
| invalid UTF-8 inside the bytes read, or a scalar cut off by EOF | `Err(InvalidUtf8)` | empty |
| bytes available but no complete scalar fits in N | `Err(TooLarge)` | empty |
| open or read failure | the IO-6 `errno` mapping used by `file_read_text` | empty |

A scalar cut off by the buffer end (not EOF) is not an error: the copy stops
before it. One extra byte of stack scratch probes whether the file continues
past the window.

### IO-5 — UTF-8 validation

Every byte sequence read by `file_read_text` and `stdin_read_line` is
validated as UTF-8 (Unicode scalar values; no overlong forms, no surrogates,
nothing above U+10FFFF) before it becomes text. On failure the result is
`Err(InvalidUtf8)` and `buf` is left empty. A file of N bytes that is valid
succeeds; the check runs on the bytes within N only, after the `TooLarge`
decision, so `TooLarge` takes precedence over `InvalidUtf8` when both apply.
Text passed to `file_write_text`, `stdout_write` and `stderr_write` is
already valid by the `STR[N]`/literal invariants of RFC `core.text` Stage 2
and is not revalidated.

### IO-6 — Raw syscalls, bounded `EINTR` retry

Lowered to raw Linux x86_64 syscalls, no libc, no runtime library. Numbers
match the existing constants in `src/os/syscall.rs` (`SYS_READ`, `SYS_WRITE`,
`SYS_OPEN`, `SYS_CLOSE`) and the Linux x86_64 table:

| Syscall | Number | Used by |
|---|---|---|
| `read` | 0 | `file_read_text`, `stdin_read_line` |
| `write` | 1 | `file_write_text`, `stdout_write`, `stderr_write` |
| `open` | 2 | `file_read_text`, `file_write_text`, `file_exists` |
| `close` | 3 | every operation that opened a descriptor |

No other syscall is permitted. `open` flags: read `O_RDONLY` (0); write
`O_WRONLY|O_CREAT|O_TRUNC` (0x241) with mode 0644 (0o644). stdin, stdout,
stderr are descriptors 0, 1, 2. PR-17 must confirm every number and flag value
against the Linux x86_64 syscall table and record the evidence in its PR body.

Errno mapping: `ENOENT` (2) → `NotFound`; `EACCES` (13), `EPERM` (1) →
`PermissionDenied`; `EINTR` (4) → retry; anything else → `Other`.

Retry: each individual `open`, `read`, `write` call that returns `EINTR` is
retried at most 8 consecutive times (compile-time constant, not configurable).
The ninth consecutive `EINTR` yields `Err(Interrupted)` (`file_exists`:
`false`). `close` errors are ignored after a successful transfer and never
override the primary result; `close` is not retried on `EINTR`.

### IO-7 — Paths

Paths are text values: a `STR[N]` or a string literal. A path is passed to
`open` as bytes followed by a NUL terminator built in stack scratch inside the
lowering. A path containing a NUL byte yields `Err(Other)` before any syscall
(`file_exists`: `false`). The path must fit the lowering's scratch limit; a
longer path yields `Err(Other)`. No path normalization, no `std.path`
semantics, no relative-path policy beyond what `open` itself does.

### D15 — Caller buffer capacity rules

File and stdin reads write into a caller-provided `UBAH buf: STR[N]`
(D7 parameter passing mode; D8 owned fixed-capacity text). Reads never exceed N.

1. `buf` is borrowed mutably for the call (`UBAH`); the caller keeps ownership.
   The argument must be a mutable `STR[N]` local or field place; a literal
   or rvalue is rejected by the existing D7 mode checks.
2. N is the compile-time capacity of the argument's type; no intrinsic
   allocates, grows, or resizes `buf`.
3. The bytes written are at most N, and `buf` length is set to the count read.
   Capacity exhaustion is never a runtime failure under D1 (no ID 1002 from
   I/O): it is `Err(TooLarge)`, with `buf` empty.
4. After the call `buf` is still a valid, initialized `STR[N]` on both `Ok`
   and `Err` (length 0 on `Err`). It is usable again by the caller; an I/O call
   moves nothing.
5. `file_write_text`, `stdout_write`, `stderr_write` take `text` as a read-only
   (borrow-like) argument; the argument is not consumed. A `STR[N]` passed as
   `text` remains usable afterward.
6. The same `STR[N]` may not be passed both as `buf` and as another argument
   of the same call (aliasing rule, D7).
7. `Result<I64, IoError>` is `Copy`; no Affine value crosses the result.

## 3. Constraints

- English names in code; Malay aliases only in `dict/core_map.json`; message
  text only in `dict/messages.json` (NR-1, NR-2).
- No heap, no libc, no new runtime symbol; freestanding output unchanged.
- HIR is canonical; `semantic_gate` is the sole meaning authority; LLVM is the
  sole production backend.
- No new runtime ID: I/O failures are values, not D1 runtime failures.
- Planned diagnostic `IoUnavailableOnTarget` is allocated by PR-17.

## 4. Tests required by PR-17

In `tests/std_io_stage_b.rs` with fixtures: valid UTF-8, invalid UTF-8, empty,
exactly N bytes, N+1 bytes.

- every IO-4 function: success and each `IoError` variant reachable for it;
- read never exceeds N; `TooLarge` leaves `buf` empty (exactly N succeeds, N+1
  fails);
- invalid UTF-8 (`InvalidUtf8`, `buf` empty) and `TooLarge` precedence;
- stdin EOF (`EndOfInput`), final line without newline, line longer than N;
- bounded `EINTR` retry (8 retries then `Interrupted`) and short-write
  continuation;
- NUL in a path and over-long path (`Other`);
- freestanding and other-target rejection (`IoUnavailableOnTarget`);
- capability denied path for `Storage.Read`, `Storage.Write`, `UI.Papar`;
- D15 Affine rules across I/O calls: `buf` usable after `Ok` and `Err`, no
  move of `buf`, `text` not consumed, same-place aliasing rejected;
- `nm -u` on a freestanding object shows no new undefined symbol; no
  `malloc`/libc call in hosted I/O object code.

## 5. Stop conditions

PR-17 stops and reports if it needs: a handle type, a heap buffer, a libc or
runtime-library call, a syscall outside section IO-6, an `IoError` variant not
in IO-2, a file, keyword, flag, or dependency outside its card, an existing
assertion or pinned span to change, or a plan section 10 concept.

## 5a. Implementation notes (PR-17)

Implemented under amendment A17-1 and audit response AUD-1
([`../governance/stage-b-audit-response-aud-1.md`](../governance/stage-b-audit-response-aud-1.md)).
These notes record choices the decisions above leave open; none changes a
decision.

- **Result instance.** The monomorphizer forces the built-in
  `Result<I64, IoError>` instance (and the `IoError` enum) whenever an I/O
  intrinsic is called, so an unannotated `match stdout_write(t) begin ... end`
  and `let r = ...` work. This is the owner-authorized bounded monomorphizer
  extension of 2026-12-03. It adds no scalar-ABI, codegen, types or layout
  change: the result is the existing `{ tag, Ok payload, Err payload }` instance
  struct, and a program that calls no I/O intrinsic has no instance and an
  unchanged HIR. A user function with the same name as an intrinsic is not an
  intrinsic call.
- **Lowering.** Each intrinsic calls one module-internal helper
  (`__ldx_io_*`, internal linkage) built on first use; one `syscall` asm site
  (`__ldx_io_syscall`) issues `read`/`write`/`open`/`close` (0/1/2/3) and
  `__ldx_io_retry` applies the IO-6 bound (8 retries, nine attempts). A helper
  returns the byte count or `-(tag + 1)` for the IO-2 variant index.
- **Short writes.** The write loop continues until all bytes are written; a
  zero-byte result for a non-empty range cannot progress and is `Other`.
- **`file_exists` on a directory.** `open(dir, O_RDONLY)` succeeds, so the probe
  returns `true`; `file_read_text` of a directory fails at `read` (`EISDIR`) and
  `file_write_text` of a directory fails at `open` (`EISDIR`), both `Other`.
- **Path limit (IO-7).** The scratch is 4096 bytes including the NUL: a path of
  4096 bytes or more is `Other`, as is a path with a NUL byte; both before any
  syscall. `STR[N]` allows N up to 4096.
- **`stdin_read_line` `TooLarge`.** Detected on byte N + 1 of the line; that byte
  is consumed and the rest of the input is left unread (the unread remainder of
  the over-long line is the next line).
- **Closed descriptors.** A closed stdout or stdin is `EBADF`, mapped to `Other`
  (never `EndOfInput`).
- **Defensive codegen error.** Codegen refuses an I/O call on a non-hosted
  target with an internal error; it does not decide availability.

## 6. Non-claims

Implemented by PR-17 on its branch; this becomes current only when PR-17
merges. Not claimed: MEM-B closed, Stage B / CPB-2L closed, release.

## 7. Traceability

| Item | Source |
|---|---|
| IO-1..IO-7, D15 | plan sections 4.4, 3.2; `stage-b-decisions-final.json` |
| Implementation card | plan PR-17 |
| Planned diagnostic | plan section 5.3 |
| Syscall constants | `src/os/syscall.rs` |
| Superseded record | `std-file-io-boundary.md` |
