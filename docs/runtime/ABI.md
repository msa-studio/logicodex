# Runtime ABI

Logicodex codegen lowers certain language constructs to calls into a small,
stable C-ABI runtime. This document is the contract for those symbols: their
signatures (as emitted by codegen), and their current implementation status.

All symbols use the C calling convention and operate on `i64` (Logicodex's
single integer width) and `*const i8` (C strings, used for actor/channel names).

## Symbol table

| Symbol                          | Signature                          | Status            | Backend |
|---------------------------------|------------------------------------|-------------------|---------|
| `logicodex_print_i64`           | `(i64) -> void`                    | **Real**          | `write(2)` syscall (runtime asm) |
| `logicodex_sleep`               | `(i64 ms) -> i64`                  | **Real**          | `nanosleep(2)` syscall |
| `logicodex_yield`               | `() -> i64`                        | **Real**          | `sched_yield(2)` syscall |
| `logicodex_spawn`               | `(ptr entry, i64* running) -> i64` | **Real**          | `pthread_create` (runtime_actor.c) |
| `logicodex_spawn_ctx`           | `(ptr entry, ptr words, i64 size, i64* running) -> i64` | **Real** | an actor with arguments, which are copied (runtime_actor.c) |
| `logicodex_join`                | `(i64* running) -> i64`            | **Real**          | waits for the count of the name (runtime_actor.c) |
| `logicodex_channel_create`      | `(i64 capacity) -> i64`            | **Real (same-scope)** | `malloc` + mutex/condvar (runtime_actor.c) |
| `logicodex_channel_send`        | `(i64 handle, i64 val) -> i64`     | **Real (same-scope)** | blocking, pthread cond (runtime_actor.c) |
| `logicodex_channel_recv`        | `(i64 handle, i64* out) -> i64`    | **Real (same-scope)** | blocking, pthread cond (runtime_actor.c) |
| `logicodex_channel_try_send`    | `(*const i8 name, i64 val) -> i64` | Reserved          | — (Phase B) |
| `logicodex_channel_try_recv`    | `(*const i8 name) -> i64`          | Reserved          | — (Phase B) |
| `logicodex_timeout_recv`        | `(*const i8 name, i64 ms) -> i64`  | Reserved          | — (Phase B) |

"Real" = implemented and proven end-to-end. "Reserved" = codegen emits calls to
this symbol, the signature is fixed, but no runtime defines it yet. Compiling a
program that reaches a reserved symbol is blocked early with an honest error (see
PROFILES.md), so the reserved symbols never reach the linker today.

## Implemented symbols (detail)

### `logicodex_print_i64(i64) -> void`
Pre-existing. Prints a base-10 integer followed by a newline via a direct
`write(2)` syscall. Defined in `os::runtime_assembly()` (Linux) and, separately,
by the freestanding kernel runtime (which provides its own UART-backed shim).

### `logicodex_sleep(i64 ms) -> i64`
Sleeps for `ms` milliseconds. Builds a `struct timespec { tv_sec; tv_nsec; }` on
the stack (`tv_sec = ms / 1000`, `tv_nsec = (ms % 1000) * 1_000_000`) and invokes
`nanosleep(2)`. Returns 0. Interrupted sleeps are not resumed in this phase.
Lowered from `SLEEP(expr)`.

### `logicodex_yield() -> i64`
Yields the CPU via `sched_yield(2)`. Returns 0. Lowered from `YIELD()`.

### `logicodex_spawn(entry, running) -> i64` and `logicodex_spawn_ctx(entry, words, size, running) -> i64`

Start the actor body on a new, detached OS thread with `pthread_create(3)`.

- `entry` is a function pointer, never a name: `__actor_<name>` for an actor
  without parameters, else the wrapper `__actor_<name>__ctx(words)`.
- `words` holds one 64-bit word for each argument and `size` is its size in bytes.
  The runtime copies it before it returns, so an actor keeps its arguments after
  the function that spawned it has returned. The wrapper loads each argument in its
  own type.
- `running` is the address of a counter that the compiler owns, one global for each
  actor name. The actor is counted before its thread exists and is counted out when
  its body ends.

### `logicodex_join(running) -> i64`

Waits until no actor of the name runs: every one that was started before the call,
from any function. With none it returns at once, so a second `join` is harmless. An
actor that joins its own name would wait for itself; that is a failure.

### Failures

Each function gives `0`, or a negative code that says where it failed
(`LX_ERR_INVALID_ENTRY`, `LX_ERR_INVALID_ARG`, `LX_ERR_INVALID_HANDLE`,
`LX_ERR_C_RUNTIME`, `LX_ERR_OS`). Compiled code checks every status. On a negative
one the program writes `logicodex-rt:1008` to standard error and ends with exit code
70. No program continues after a failure of the actor runtime.

### A full stack

The runtime assembly sets a handler for signal 11 before `main` and gives it a stack
of 64 KB. Each actor gives it 32 KB of its own stack. When an access within one page
of the stack pointer fails, the stack is full: the program writes `logicodex-rt:1009`
to standard error and ends with exit code 70. For every other cause the handler
restores the default action, and the program ends with signal 11. A C library that
sets its own handler for signal 11 replaces this report.

The runtime is the audited C file `src/runtime/runtime_actor.c`, linked with
`-lpthread` only under `--profile actor`.

## Channel symbols (detail)

### `logicodex_channel_create / _send / _recv` (Channel B.1)

Real **within a single scope** under `--profile actor`. `Channel::baru(N)`
allocates an SPSC bounded ring buffer (an i64 buffer + pthread mutex + two
condvars) and returns the channel pointer reinterpreted as an i64 handle. The
sends block while full, recvs block while empty. A capacity that is not positive or
cannot be allocated stops the program (see "Failures").

The runtime follows the handle as an address, so in the language it has a type of its
own, `Channel`. The semantic gate accepts `send` and `recv` only on a `Channel`; no
integer becomes one, and a `Channel` takes no arithmetic, cast, comparison or
`print`. It can be passed to functions and actors, returned and stored. Backed by
runtime_actor.c.

**Scope of B.1:** SPSC, bounded, blocking, `I64` messages.

**Cross-actor (Channel B.1b) — Real, via explicit capture.** An actor declares a
channel parameter and SPAWN passes the handle:
`ACTOR pengeluar(ch: Channel<...>) MULA ch.send(123); TAMAT` with
`SPAWN pengeluar(ch)`. Codegen builds a ctx buffer of the captured i64 handle(s),
emits a wrapper `__actor_<name>__ctx(words)` that loads them and calls the real
actor, and dispatches via `logicodex_spawn_ctx`. An actor takes scalars and channels
ONLY (no general closure, object capture, or borrow model). A channel used inside
an actor body WITHOUT being a declared parameter is still rejected at check time
(clear diagnostic, never a silent deadlock).

Still NOT built: `free`/`close`/`drop`, `timeout`, `select`, MPSC, broadcast.

The reserved `channel_try_send`/`channel_try_recv`/`timeout_recv` (by-name forms
above) still have no runtime; blocking send/recv (B.1) came first, and the
non-blocking/timeout variants will be revisited (and likely moved to the
by-handle ABI) when backpressure is designed.

Until then, the compiler refuses to build programs that use them, so a reserved
symbol never produces an "undefined reference" at link time.

## Platform notes

- The real backends live in `os::runtime_assembly()` for **Linux** (`src/os/linux.rs`),
  which is what CI (ubuntu) and normal WSL builds use.
- The non-Linux fallback (`src/os/mod.rs`) and Windows (`src/os/windows.rs`)
  currently provide only `print`. `sleep`/`yield` on those targets are a
  documented gap.
- The **freestanding** target provides its own `print` shim and does not link the
  Linux runtime assembly; `sleep`/`yield`/actor are not available there yet.

## Freestanding objects

What a kernel must do before it calls `main` of an object from
`--target freestanding --object-only` on x86_64:

1. Turn on SSE: set `OSFXSR` and `OSXMMEXCPT` (bits 9 and 10) in CR4, clear `EM`
   (bit 2) and set `MP` (bit 1) in CR0. `F64` and copies use SSE registers; without
   this they stop with an invalid opcode. `freestanding/src/main.rs` shows it.
2. Provide `logicodex_print_i64(i64)` when the program prints. An object calls no other
   function that the program does not declare, also no `memcpy` or `memset`.
3. Read a 64-bit integer from `main`. It is 0 for a program without `return`.
4. Give it a stack that is large enough. There is no check: error 1009 exists only
   for hosted Linux programs.

The code keeps nothing below its stack pointer, so an interrupt may use the same stack.
An interrupt handler that uses SSE registers must save them first.
