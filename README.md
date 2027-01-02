# Logicodex
+------------------------------------------------------------------+
|  v0.46.0-alpha — Research-grade systems language prototype       |
|  Not for production. See current-authority.md before planning.   |
+------------------------------------------------------------------+

**A deterministic systems programming language with a zero-runtime core,
compile-time capability checking, and bilingual (Malay/English) syntax.**

> Note on versioning: the engine crate is versioned `0.46.0-alpha` (Cargo);
> project-milestone docs use a separate `v1.4x` axis. They are different axes,
> not a contradiction.

## Stage B closure status (2026-12-16)

MEM-B, CPB-3 and Stage B are formally closed for the owner-approved implemented boundary. See `docs/governance/stage-b-memory-track-closure.json`, `docs/governance/stage-b-pr30-evidence-package-20261214.json` and the canonical D19 archive under `docs/governance/stage-b-d19-final-audit-20261216/`. Deferred capabilities remain deferred; MOD-BC follows post-merge verification.

---

## Identity: Zero Runtime Core, Optional Runtime Profiles

Logicodex is **zero-runtime by default, runtime-capable by profile**. The core
language lowers to a portable semantic IR and emits native code with no mandatory
runtime linked in. Features that genuinely need a scheduler/state/sandbox (actors,
channels, sandboxed I/O, runtime capability enforcement) are **opt-in profiles**,
not part of the core. See `docs/architecture/runtime-doctrine.md`.

---

## What's actually working (verified)

The compiler runs a single pipeline: source → lexer → parser → AST → **HIR
lowering (the sole execution path)** → semantic gate → LLVM codegen → native
object/executable.

| Capability | Status | Detail |
|---|---|---|
| Bilingual lexer (MS/EN) | Working | Malay + English keywords |
| Parser | Working | Expressions, declarations, functions, types |
| HIR lowering | Working | The **sole** execution path (historical provenance: v1.21 AST codegen retired) |
| Semantic analysis | Working | Name/scope/type checks, FFI-unsafe gate |
| Type checker | Working | `I32/I64/F32/F64/Bool` + full fixed-width ints `I8/I16/I32/I64/U8/U16/U32/U64` (wrap at every boundary) |
| LLVM codegen → native | Working | Emits `.ll`/`.o` and links a native executable on x86_64 Linux |
| Variables, arithmetic, booleans | Working | See `examples/01a`–`01c` |
| Control flow | Working | if/else (`JIKA…MULA…TAMAT MELAINKAN`), while (`SELAGI`), loop (`ULANG`) + break/continue |
| Functions & recursion | Working | `FUNGSI … MULA … PULANG …; TAMAT` |
| `for`, `else if`, compound assignment | Working | `for i in 0..<n` or `1..=n` (`UNTUK i DALAM 0..<n`), `+=` and the others |
| Structs & enums | Working | `BENTUK` construct/field-access, `PILIHAN` variants that can hold values |
| `match` | Working | `PADAN`; every variant must be covered, or a `_` arm |
| `Option`, `Result` and `?` | Working | `Some`/`None` and `Ok`/`Err` (`ADA`/`TIADA`, `JADI`/`RALAT`) |
| Generic functions, enums and structs | Working | Type arguments come from the annotation or the values; typed integer parameters (`const N: I64` / `TETAP N: I64`) size `[T; N]` and `STR[N]` |
| Function references | Working | `FN(I64) -> I64`, without capture |
| Modules and `const` | Working | `import name;`, public functions, structs, enums and constants |
| Fixed arrays and text | Working | `[T; N]`, the fill `[v; N]` (`[None; N]` too) and `STR[N]`; no heap |
| Diagnostics | Working | Permanent `LDX-` codes with a position; English by default, `--lang ms` for Malay |
| Compile-time capability check | Working | `check` validates each `Service requires` gate against the standard vocabulary |

All of the above are exercised by the test suite and by the check-gated programs
in `examples/`.

## Not yet built (honest)

These are **runtime-profile** work per the doctrine — labelled, not pretended:

- Actor runtime — `spawn` and `join` execute under `--profile actor`; channels
  are available in the documented bounded scopes. The default profile remains
  runtime-free.
- Channels / async / sandboxed I/O — file and console I/O exist only on hosted Linux x86_64 behind compile-time `--grant` authorization (#167); `--grant` is not a runtime sandbox
- Runtime capability **enforcement** (compile-time validation works; runtime gate does not)
- Capability provider-topology (`docs/architecture/capability-topology.md`)
- WASM linking — emits a `wasm32` object, but final `.wasm` needs `wasm-ld` (not bundled)
- Freestanding x86_64 **boots in QEMU** (multiboot1 -> long-mode -> serial -> clean exit); runtime in shared crate `logicodex-os`. All 4 freestanding gaps closed: IDT-256+32 handlers, panic->UART, SSE2, MMIO codegen complete (`ZON_PERKAKASAN` + `HW reg: ty = ALAMAT n;` -> volatile load/store to inttoptr(address)). **End-to-end `.ldx` -> bootable kernel works:** a `.ldx` program compiles to a freestanding object, links with the `logicodex-os` runtime, and boots in QEMU running its own code (CI-guarded via `make boot-e2e`; tested with structs, recursion, functions, if/else, nested loops). Deferred: full crt0 (zero-BSS/.data, trigger-based)
- Network reactor / sharded runtime (`src/net` is quarantined in `research/quarantine/net/`, not compiled)
- Raylib FFI is not wired into the HIR path
- Float support is limited to `F32`/`F64` literals, explicit casts, and same-type arithmetic and comparisons (#165, #175); no libm or implicit int/float conversion. `xor` is integer xor.
- `utama` is not an entry point (F-ENTRY-002): use `main` or top-level statements, which synthesize `main`. `examples/poc/03-native/hello_native.ldx` still defines only `utama`; it is rewritten in a separate change

## Testing

CI is the authority for test results: see the `ci.yml` workflow and run `cargo test` locally. This README carries no test count. Some
tests are ignored (g1/g10/g14 string-test crt0, deferred — see #3; the live kernel uses a multiboot _start). Two drift-resistant phase
gates guard behaviour via the real binary:

- `tests/e2e_pipeline.rs` — compiles/checks fixtures through the CLI
- `shipped_examples_pass_semantic_check` — every `examples/*.ldx` must pass `check`

---

## Maturity matrix

Tiers: **FULL** (working, tested) · **PARTIAL** (works for some cases, gaps) · **SKELETON** (types/triple only).

| Capability | Tier |
|---|---|
| Bilingual lexer, parser, AST | FULL |
| Type checking + fixed-width ints (I8–U64) | FULL |
| HIR lowering (sole execution path) | FULL |
| Compiler pipeline → native exe | FULL |
| Bilingual diagnostics | FULL |
| Benchmark framework, validator tiering | FULL |
| Compile-time capability vocabulary check | PARTIAL (runtime + provider-topology pending) |
| Actor model | PARTIAL (real `spawn`/`join` under `--profile actor`; broader scheduler features deferred) |
| Sharded runtime / network reactor | PARTIAL (`src/net` is quarantined in `research/quarantine/net/`, not compiled) |
| WASM backend | PARTIAL (emits object; no linker) |
| Freestanding x86_64 | PARTIAL (boots in QEMU; **end-to-end `.ldx`->kernel proven + CI-guarded**; runtime in `logicodex-os`; 4 gaps closed incl. full MMIO; crt0 tests g1/g10/g14 deferred) |
| Raylib FFI | PARTIAL (not wired to HIR) |
| CI/CD | ACTIVE (full suite and freeze-exit stability evidence accepted) |
| Deterministic execution | SKELETON |
| Freestanding aarch64 / riscv64 | SKELETON |
| Self-hosting, package manager, LSP | SKELETON |

Current authority and work sequence:
`docs/architecture/current-authority.md`. Long-term direction and stage
placement: `docs/architecture/master-roadmap.md`. Historical phase detail and
issue links remain in `ROADMAP_v2.md` as provenance only.

---

## Quick start

```bash
# Linux x86_64: install the system packages and the pinned LLVM, and export its
# llvm-sys variables (details in CONTRIBUTING.md; macOS: see CONTRIBUTING.md)
sudo apt-get install -y build-essential libzstd-dev libxml2-dev pkg-config
eval "$(scripts/dev/install_llvm_pinned.sh)"

# Build the compiler
cargo build

# Semantic-check a program
./target/debug/logicodex check examples/01a_variables.ldx

# Compile to native and run
./target/debug/logicodex compile --emit-ir examples/00_sanity.ldx
./examples/00_sanity        # prints 42
```

### Hello (current syntax)

<!-- doc-test: output 42 -->
```ldx
print 42;
```

A slightly larger program in Malay syntax:

<!-- doc-test: output 7 -->
```ldx
FUNGSI tambah(a: I32, b: I32) -> I32 MULA
    PULANG a + b;
TAMAT
BINA hasil: I32 = tambah(3, 4);
PAPAR hasil;
```

The language tour is in [`docs/HANDBOOK.md`](docs/HANDBOOK.md).

Most statements may end at a line ending or with `;`; `import`, `const` and
`extern` declarations still require `;`. Blocks use `MULA … TAMAT` (or `{ … }`). See `examples/`
for one verified program per language feature — these are kept correct by the
phase-gate test.

### Default tools

```bash
printf '30\n5\n12\n' > numbers.txt
./target/debug/logicodex tool sort numbers.txt    # 5, 12, 30 on three lines
./target/debug/logicodex tool list
```

`tool sort|count|tolerance|bytes` runs a program written in Logicodex that is
part of the compiler binary (hosted Linux x86_64, needs the system linker).
Limits: `sort` 10,000 numbers; `count` 1,000 different lines of at most 64
bytes; 4096 bytes per input line and file name; 64 bytes for a number, minimum
or maximum. Exit codes: 0 done, 1 `tolerance` failed or invalid line, 2 argument
or unknown tool, 3 file not found or no permission, 4 not UTF-8, 5 read or write
error, 6 limit reached, 7 `sort` line is not a number, 8 the tool could not be
built or started, 128 + n ended by signal n. Details are in
[`docs/HANDBOOK.md`](docs/HANDBOOK.md) section 13.

### Targets

`compile --target <native|host|freestanding|wasm>` (default `native`).
`native` produces a runnable executable; `freestanding` emits an object that the
`logicodex-os` runtime links into a bootable x86_64 kernel (see `make boot-e2e`);
`wasm` emits an object needing external linking. Targets sit under the runtime
profiles described in the doctrine.

Linking behavior (OBS-ENTRY-1): native `compile` links an executable unless
`--object-only` is given, including with `--emit-ir`; a library unit without an
entry point therefore fails to link on native. Freestanding and wasm emit an
object or module and never link.

```bash
# Compile a .ldx program to a freestanding object, link it into the kernel,
# and boot it in QEMU (asserts the program's own serial output):
make boot-e2e        # examples/freestanding/showcase.ldx -> 10 20 55 17 36
make boot-evidence   # examples/freestanding/minimal.ldx  -> clean boot
```

---

## Documentation map

| Document | Purpose |
|---|---|
| [`docs/architecture/current-authority.md`](docs/architecture/current-authority.md) | Single entry point for current invariants, debt disposition, and work sequence |
| [`docs/architecture/master-roadmap.md`](docs/architecture/master-roadmap.md) | Sole long-term roadmap: direction and stage placement (Stages A–H); not an execution sequence |
| [`docs/DOCUMENTATION_POLICY.md`](docs/DOCUMENTATION_POLICY.md) | Doc tiers + the documentation phase gate |
| [`docs/architecture/runtime-doctrine.md`](docs/architecture/runtime-doctrine.md) | Zero-runtime core + optional profiles |
| [`docs/architecture/hir-decision.md`](docs/architecture/hir-decision.md) | Why HIR is the sole execution path |
| [`docs/architecture/cpb-self-hosting-runway.md`](docs/architecture/cpb-self-hosting-runway.md) | CPB runway toward self-hosting |
| [`docs/architecture/compiler-subset.md`](docs/architecture/compiler-subset.md) | Minimum compiler subset for self-hosting runway |
| [`docs/architecture/stdlib-core-design-doctrine.md`](docs/architecture/stdlib-core-design-doctrine.md) | Modern, legacy-aware stdlib/core design doctrine |
| [`docs/architecture/capability-topology.md`](docs/architecture/capability-topology.md) | What capability checking does / defers |
| [`ROADMAP_v2.md`](ROADMAP_v2.md) | Historical phase baseline and maturity history, provenance only |
| [`CHANGELOG.md`](CHANGELOG.md) | Version history |
| [`examples/`](examples/) | One verified program per feature |

> Other documents (`SPECIFICATION.md`, the `docs/guide` book, the
> `docs/white-paper` book, grammar/syntax analyses) are mid-repair and may still
> reflect older syntax. They are being brought current under the documentation
> phase gate; treat `examples/` and this README as the syntax source of truth
> until then.

---

## Governance

Phase-gated development: capabilities do not advance without review against
documented criteria. **v0.46.0-alpha is a research prototype** — suitable for
language-design feedback and compiler research, **not** for production or
security-critical workloads.

---

## License

Logicodex is licensed under the **Mozilla Public License 2.0 (MPL-2.0)**.

> This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
> If a copy of the MPL was not distributed with this file, You can obtain one at
> https://mozilla.org/MPL/2.0/.

Versions prior to the licensing update were distributed under MIT OR Apache-2.0;
the previous license files are retained for historical reference but no longer
apply to current or future distributions.

SPDX-License-Identifier: MPL-2.0

© 2025 Mohamad Supardi Abdul (mymsastudio@gmail.com). All rights reserved.

## Current CPB foundation status

Logicodex is moving from aspirational stdlib APIs to evidence-backed,
contract-verified foundations.

Trusted contract-backed core modules currently include:

- `core.assert`
- `core.math`
- `core.bits`
- `core.bool`
- `core.compare`
- `core.range`
- `core.prelude`
- `core.text`
- `core.option`
- `core.result`

Important scope limits:

- `core.prelude` is explicit-import only, not a magic auto-prelude.
- `core.text` proves empty/non-empty text helpers, not full string manipulation.
- `core.option` and `core.result` are generic language types; individual
  contract-backed library helpers may still have narrower coverage.
- Collections are `CompilerFoundationPartial`: fixed local arrays are proven,
  but `core.array`, `core.slice`, `Vec`, `List`, and heap collections are not
  production-ready.
- I/O is limited to whole-file and console operations on hosted Linux x86_64
  with `IoError` (#163, #167) and `std.path` (#168); high-level IO and a runtime
  capability sandbox remain deferred.

See:

- `docs/stdlib/core-trust-state.md`
- `docs/architecture/cpb-next-roadmap-blockers.md`
