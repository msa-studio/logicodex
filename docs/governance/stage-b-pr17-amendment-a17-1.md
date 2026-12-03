# Logicodex Stage B — Amendment A17-1: PR-17 I/O target and capability gate (plus related scope notes)

**Date:** 2026-12-03
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `2ad6e41a7441d855dc6a0fc21a38129e3ad71d20` (#166, PR-16 merged). Merged since the last amendment: #162 (PR-13), #163 (PR-12), #164 (PR-14), #165 (PR-15), #166 (PR-16).
**Commit as:** `docs/governance/stage-b-pr17-amendment-a17-1.md` (first commit of the PR-17 branch)
**PR order:** unchanged. This amendment widens PR-17's scope, corrects RFC-B-IO IO-1, and adds one scope item to PR-26 and one to PR-24.
**Status:** OWNER DECISION — effective when committed or handed to the agent by the owner.

---

## 1. Why PR-17 stopped (verified)

| Fact | Evidence at `2ad6e41` |
|---|---|
| RFC-B-IO IO-1 says "the **existing** capability gate grants `Storage.Read`, `Storage.Write`, `UI.Papar`" | `docs/architecture/rfc-stage-b-io.md`, IO-1 |
| **No such capability model exists.** The only gate is the FFI symbol allowlist `CapabilityPolicy { builtin_symbols, allowed_symbols, allowed_libraries, default_deny }` | `src/ffi.rs:104-140`; fed by `lod::policy_for_source` from `[dependencies.c.*].allow` (`src/lod.rs:149-174`) |
| `semantic_gate` does not know the target. Target lives only in codegen (`CompilationTarget::{Native, Freestanding, Wasm}`) | `src/codegen.rs:68,161-189` |
| `SemanticContext` is built by struct literal in 14 places | `src/main.rs:815,1115,1215`; `src/semantic_gate.rs:~2640,~3597`; `tests/cpb2_callable_semantic_consumers.rs:83,1332`; `tests/cpb2_assignment_return_compatibility.rs:192`; `tests/cpb2_diagnostic_boundary_matrix.rs:25` |

The capability names in IO-1 came from the master plan, which assumed a capability model that the code does not have. That is a planning error, not an agent error. The agent was right not to invent a model.

---

## 2. Decision A17-1.1 — minimal I/O gate inside `semantic_gate`

Awang's option 1 is accepted, with the grant policy below.

### 2.1 One new context field

`SemanticContext` gains **one** field (so every existing literal adds one line):

```rust
pub io_gate: IoGate,

pub struct IoGate {
    pub target: TargetClass,
    pub grants: IoGrants,
}
pub enum TargetClass { HostedLinuxX86_64, HostedOther, Freestanding, Wasm, Unspecified }
pub struct IoGrants { pub storage_read: bool, pub storage_write: bool, pub console: bool }
impl IoGate { pub fn deny_all() -> Self { /* Unspecified, all false */ } }
```

Names are English (NR-1). `IoGate::deny_all()` is what test contexts and plain-HIR validation use.

### 2.2 Target class derivation (in `src/main.rs`)

- `CompilationTarget::Freestanding { .. }` → `Freestanding`; `CompilationTarget::Wasm` → `Wasm`.
- `CompilationTarget::Native` → inspect the **actual LLVM target triple** used for the build (the default triple of the target machine), not the compiler's host `cfg!`: `x86_64-*-linux-*` → `HostedLinuxX86_64`; anything else → `HostedOther`.
- `semantic_gate` receives the class; it never computes it.

### 2.3 Grant policy (zero-trust for the filesystem)

| Capability | Covers | Default on `HostedLinuxX86_64` | How to grant |
|---|---|---|---|
| `console` | `stdin_read_line`, `stdout_write`, `stderr_write` | **Granted** (same authority `PAPAR` already has) | — |
| `storage.read` | `file_read_text`, `file_exists` | **Denied** | manifest or CLI flag |
| `storage.write` | `file_write_text` | **Denied** | manifest or CLI flag |

Grant sources (either is enough; both are additive, no source can remove a default):

1. **Manifest** — `logicodex.toml` beside the source, read by the existing `lod` path:
   ```toml
   [capabilities]
   storage_read = true
   storage_write = true
   ```
   Unknown keys in `[capabilities]` are a manifest error (fail closed).
2. **CLI** — `--grant storage.read,storage.write` on `check`, `compile` and `run`. Unknown names are a CLI error.

Why default-deny for storage: filesystem access is an authority the program author grants explicitly, consistent with the project's zero-trust FFI rule. Console stays granted because `PAPAR` already writes to stdout without a grant; denying `stdout_write` would be inconsistent.

### 2.4 Check order and diagnostics

For every call to an I/O intrinsic, `semantic_gate` checks, in order:

1. `io_gate.target != HostedLinuxX86_64` → **`IoUnavailableOnTarget`** (names the intrinsic and the target class).
2. Required grant missing → **`IoCapabilityDenied`** (names the intrinsic, the missing capability, and both ways to grant it).

Both are new `DiagnosticCode`s with catalog templates in `dict/messages.json` (NR-2). They join the PR-22 identity freeze. Codegen keeps only a defensive internal error if it ever meets an unchecked I/O call; it adds no meaning (single authority).

### 2.5 RFC-B-IO correction

PR-17 amends RFC-B-IO IO-1: replace "the existing capability gate" with the A17-1 I/O gate (target class + three grants, defaults and sources as above). The rest of RFC-B-IO is unchanged.

---

## 3. Options not taken

| Option | Why not |
|---|---|
| 2 — target checks in codegen | Puts meaning outside `semantic_gate` (violates single authority and RFC-B-IO) |
| 3 — land I/O intrinsics first, gating later | Would merge unguarded file writes into `main`; the gate is a safety requirement, not polish |
| Default-grant everything on hosted Linux | Simpler, but drops zero-trust for filesystem effects; the CLI flag keeps it convenient |

---

## 4. PR-17 file scope (replaces the PR-17 file list; IO-2..IO-7 unchanged)

| File | Change |
|---|---|
| `docs/governance/stage-b-pr17-amendment-a17-1.md` | This document (first commit) |
| `docs/architecture/rfc-stage-b-io.md` | IO-1 corrected (2.5) |
| `src/semantic_gate.rs` | `IoGate` types, field, `deny_all()`; target + grant checks; internal literals updated |
| `src/main.rs` | Target-class derivation from the real triple; `--grant` flag for `check`/`compile`/`run`; pass `IoGate` into all three `SemanticContext` constructions |
| `src/lod.rs` | Parse `[capabilities]` (`storage_read`, `storage_write`); unknown key → manifest error |
| `src/hir.rs` | Register I/O intrinsics (English names) |
| `src/codegen.rs` | Raw-syscall lowering per IO-4..IO-7; defensive internal error only |
| `src/os/syscall.rs` | Verified Linux x86_64 numbers for `open`, `read`, `write`, `close` (and any used) |
| `src/span.rs`, `dict/messages.json` | `IoUnavailableOnTarget`, `IoCapabilityDenied` and other I/O templates |
| `dict/core_map.json` | Malay aliases for I/O intrinsics (NR-1) |
| `lib/core/io_error.ldx` | Replace the legacy non-compilable file with a documentation-only stub (or remove it if `make integrity` allows; record which) — A12-1 §4 |
| `tests/std_io_stage_b.rs` + fixtures | New |
| Existing tests | SR-1 mechanical only: add `io_gate: IoGate::deny_all()` to `SemanticContext` literals in `tests/cpb2_callable_semantic_consumers.rs`, `tests/cpb2_assignment_return_compatibility.rs`, `tests/cpb2_diagnostic_boundary_matrix.rs`; callable-metadata updates forced by new intrinsics |

Commit order: (1) amendment; (2) `IoGate` field + `deny_all()` + mechanical literal updates (no behaviour change; full suite green); (3) target derivation + grants + `--grant` + manifest; (4) intrinsics + syscalls; (5) tests and evidence.

---

## 5. Required tests (add to the PR-17 card list)

1. Each I/O intrinsic with `target = Freestanding`, `Wasm`, `HostedOther` (direct-context tests) → `IoUnavailableOnTarget`; freestanding CLI compile of an I/O program → same.
2. `file_read_text` without grant → `IoCapabilityDenied` naming `storage.read`; with `--grant storage.read` → accepted; with manifest `storage_read = true` → accepted. Same for `file_write_text` / `storage.write`.
3. `stdout_write` / `stderr_write` / `stdin_read_line` accepted with no grant on hosted Linux x86_64.
4. `--grant unknown.cap` → CLI error; `[capabilities] network = true` → manifest error.
5. `IoGate::deny_all()` context rejects every I/O intrinsic (denied path proof).
6. Target class from the real triple: a unit test that maps sample triples (`x86_64-unknown-linux-gnu` → `HostedLinuxX86_64`, `aarch64-unknown-linux-gnu` → `HostedOther`, `x86_64-apple-darwin` → `HostedOther`).
7. Existing tests unchanged except the SR-1 literal additions.
8. All IO-4..IO-7 tests from the master-plan card (success, every `IoError`, `TooLarge` empty buffer, invalid UTF-8, EOF, D15 Affine rules, freestanding `nm -u` unchanged).

Stop conditions added: a grant mechanism beyond manifest + flag becomes necessary; any change to FFI `CapabilityPolicy` behaviour; target class computed from host `cfg!`.

---

## 6. Related scope additions (order unchanged)

### 6.1 PR-26 gains by-value array parameters (A26-1)

`tests/core_array_stage1.rs:110-120` pins that a by-value array parameter (`function first(xs: [I64; 3])`) **passes `check` but fails in codegen** ("Call parameter type does not match function signature"). Two problems: AR-1 promises by-value array passing, and a program accepted by `semantic_gate` is rejected by codegen (meaning split across two layers).

**Decision:** PR-26 (P0 type-checking evidence, array row) also implements by-value fixed-array parameters: the callee receives the caller's array by value (the callee gets its own copy; the caller's array is unchanged), in `src/codegen.rs` only, without `llvm.memcpy`. PR-26 inverts the pin under SR-3 (`DEFECT-PIN-INVERTED`) and adds tests: callee mutation does not affect caller; nested array of `I8`; array of struct; text arrays still rejected. Entry gate for PR-26 unchanged.

Until PR-26 merges, the pinned behaviour stays; MEM-B/Stage B cannot claim AR-1 complete.

### 6.2 PR-24 gains CI policy repair

PR-15 (#165) merged with **PR Size Check** and **Policy Summary** FAIL despite a size exception, and PR-16 (#166) merged while **Documentation Gate** was still pending. Repeated merges over red or pending checks erode the gates.

**Decision:**

- Immediately (no PR needed): every merge until PR-24 must carry, in the PR body, `Check waivers: <check name> — <reason> — owner-approved`. Merging with a check still **pending** is not allowed.
- PR-24 (which already adds a CI job) also fixes the size-exception path so that an approved exception makes PR Size Check and Policy Summary pass, and adds a test fixture proving it.

### 6.3 PR-22 and PR-29

- PR-22 freezes `IoUnavailableOnTarget`, `IoCapabilityDenied`, and the grant names `console`, `storage.read`, `storage.write`.
- PR-29 predicate 8.1.5 gains: I/O denied-path and target-rejection tests.

---

## 7. Future register additions

| ID | Item | Trigger | Target |
|---|---|---|---|
| FUT-31 | Fine-grained capabilities (per-path, read-only directories, network, env, process) and a unified capability model shared with FFI | Stage C capability/V3 work | C |
| FUT-32 | Capability grants for libraries and imported modules (transitive grants, audit report) | `lod` beyond MVP | C |
