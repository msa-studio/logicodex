# Runtime Profiles

Logicodex compiles `.ldx` programs to native executables. A **runtime profile**
selects which runtime-ABI surface a program may use at link time. Profiles let
the language stay minimal by default while leaving room for richer runtimes
later, without making any of them mandatory.

Select a profile with `--profile` on `compile`:

```
logicodex compile app.ldx --profile std      # default
logicodex compile app.ldx --profile bare
```

`check --profile NAME` refuses what `compile` refuses because of the profile, with the
same message. It has no default and does not try to generate code or to link.

## Status

| Profile   | Runtime surface                          | Status            |
|-----------|------------------------------------------|-------------------|
| `bare`    | `print` only                             | **Real**          |
| `std`     | `print` + `sleep` + `yield`              | **Real** (default)|
| `safe`    | `std` + capability enforcement           | Runtime-pending   |
| `actor`   | `std` + `spawn`/`join`/`channel`         | **Real** (`--profile actor`) |
| `service` | `std` + local reactor/health/metrics     | Runtime-pending   |

"Real" means the runtime is implemented and proven end-to-end (compile → link →
run). "Runtime-pending" means the language surface is parsed and type-checked,
and in some cases code-generated, but has no runtime backend yet — so `compile`
stops with an honest, actionable error rather than emitting a broken executable.

## What each profile means today

### `bare` — Real
No runtime beyond the `print` builtin (`logicodex_print_i64`, a direct `write`
syscall in the linked runtime assembly). This is the most minimal surface and
matches Logicodex's native/freestanding identity. Note: because `sleep`/`yield`
live in the same runtime assembly, they happen to be linkable here too; `bare`
is about *intent* (depend on nothing beyond print).

### `std` — Real (default)
Adds two real runtime builtins, both backed by direct Linux syscalls in
`os::runtime_assembly()` — **no Rust std runtime is linked into the generated
executable**:

- `SLEEP(ms)` → `logicodex_sleep(i64) -> i64`, via `nanosleep(2)`
- `YIELD()`   → `logicodex_yield()  -> i64`, via `sched_yield(2)`

Proven end-to-end: `PAPAR 1; YIELD(); SLEEP(300); PAPAR 2;` compiles, links, and
runs, with a measured ~0.3s pause confirming `nanosleep` fires.

### `safe` — Runtime-pending
Intended to add local capability checks on top of `std`. Capability *types*
exist in the codebase, but there is **no runtime enforcement** yet, so claiming
a working `safe` profile would be dishonest. `compile --profile safe` fails early
with that explanation.

### `actor` — Real
Adds `spawn`, `join` and channels on top of `std`. `--profile actor` links the audited
C file `src/runtime/runtime_actor.c` with `-lpthread`; no Rust std runtime is linked.
Signatures, waiting rules and failures (runtime error 1008) are in `ABI.md`; the scope
of channels is in `docs/CAPABILITY_MATRIX.md`.

Under any other profile, a program that uses an actor or a channel passes `check`, and
`compile` stops before code generation with a message that names `--profile actor`.

### `service` — Runtime-pending
Intended to add a local single-node reactor with health/metrics endpoints. Not
implemented. A future implementation may adapt the working sharded epoll reactor
from the Lxdge project (see `LXDGE_EXTRACTION.md`). No HA/clustering is planned
for this profile — local single-node only.

## Design rules

- bare/std must never depend on a heavy runtime or Rust std being linked in.
- A profile is only marked "Real" once it is proven end-to-end and guarded by a
  test in the suite.
- Pending profiles fail loudly and honestly; they never silently degrade or emit
  a program that crashes or fails to link with an opaque error.
