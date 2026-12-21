# Owner decision — MOD-11 manifest, coordinator cap, banners and test path

**Decision ID:** `OD-MOD-BC-11-MANIFEST-01` (amends `OD-MOD-BC-10-MANIFEST-01` §3 and the MOD-11 and MOD-12 card caps)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-11 Owner Question — codegen split II manifest and coordinator boundary"
**Base checked:** `origin/main` = `78d17dba88722a6dd16e1812a328b015f388e09f` (MOD-10, PR #220)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-11-manifest-20261221.md`, first commit of the MOD-11 PR.

---

## 1. Findings (owner side, on `78d17db`)

1. **Memory plans.** `OD-MOD-BC-10-MANIFEST-01` §3 listed the plans both as "stays" and under the MOD-11 `memory` concern. That contradiction was my error. The `memory` row is the intended one.

2. **Coordinator size, counted from `split_items` line ranges.** The coordinator keeps the header, uses and module lines (1–37); the options, artifact and public constants (76–96); the Linux syscall constants (151–158); `CodegenBackend` (225–233); and the compile functions with `output_write_error` (262–472, which includes the detached block-2 banner). That comes to **286 lines**. Then:

   | Additional items | Lines |
   |---|---|
   | `IndexFailureAction`, `index_failure_action`, `runtime_failure_action` (MOD-12 target policy) | +51 |
   | `RuntimeFailure` + impl and the emergency records | +69 |
   | about 9 new `mod` lines and 3–4 `pub use` lines | +13 |

   With the MOD-12 items kept but the failure concern moved, the coordinator is about **350 lines**. Reaching 300 in MOD-11 would mean moving the MOD-12 target-policy items twice (into `failure.rs` now, into `codegen/target/` later). **Rejected.**

3. **Banners.** The text banner (2402–2411) is attached to the whole block-3 `impl` (2412). The I/O banner (3497–3507) is attached to the first I/O `const`. Both blocks move **whole**, so each banner moves with its item to `text.rs` and `io.rs`, where it describes the code correctly. **No detach is needed. Option E is rejected:** detaching would leave about 20 lines of orphan banner in the coordinator. The block-2 banner (detached in MOD-10) stays in the coordinator; it is already on the MOD-13 cleanup list.

## 2. Decisions

1. **Plans: Option A.** `MemoryIntegrityPlan` and `PhysicalMemoryAccessPlan` move to `memory.rs` together with their `impl`s. Re-export them `pub` by `facade:`.
2. **Cap: neither C nor D as written.** The MOD-11 acceptance cap is **`src/codegen.rs` ≤ 360 lines**. MOD-12 must bring it to **≤ 300** once the target-policy items leave. Both are binding acceptance gates.
3. **Banners: no preparation commit.** Move block 3 and the I/O group as whole items. If any mismatch appears on those moves, stop and send the exact output.
4. **Tests: `src/codegen/tests.rs`**, by M2, the same reading as MOD-07 and MOD-09.

## 3. Manifest (binding; anything not named stays)

| Destination | Items |
|---|---|
| `numerics.rs` | `compare_to_i64`, `i64_to_bool`, `bool_to_i64` (the 28-line `impl` block at 234–261), `emit_float_binary`, `working_to_float`, `emit_float_cast`, `lower_numeric_cast`, `wrap_to_width` |
| `expressions.rs` | `emit_hir_expr` (unchanged; MOD-D3 decomposes it later) |
| `calls.rs` | `emit_hir_call` |
| `aggregates.rs` | `local_array_info`, `emit_hir_array_literal_init`, `emit_hir_index_load`, `emit_hir_index_slot`, `emit_hir_index_store`, `array_llvm_type`, `int_to_array_ptr`, `emit_array_copy`, `emit_index_bounds_guard`, `register_hir_struct` (with its attached "Struct registration" divider), `emit_hir_struct_constructor` |
| `failure.rs` | `enum RuntimeFailure` + `impl RuntimeFailure`, `pub fn index_oob_emergency_record`, `pub fn runtime_emergency_record`, `index_oob_failure_fn`, `index_oob_failure_fn_for`, `text_capacity_failure_fn`, `text_failure_fn`, `runtime_failure_fn_for` |
| `memory.rs` | `MemoryIntegrityPlan` + impl, `PhysicalMemoryAccessPlan` + impl, `emit_hardware_zone`, `emit_mmio_volatile_write`, `emit_mmio_volatile_read` |
| `text.rs` | the whole block-3 `impl`, with its banner |
| `io.rs` | the I/O constant group (`LINUX_X86_64_SYS_READ`/`OPEN`/`PREAD64`/`CLOSE`, the `IO_*` constants, `IO_NAMES`, `io_code`, with the banner) and the whole block-4 `impl` |
| `tests.rs` | the inline `mod tests` |

**Stays in `src/codegen.rs`:**

- the header, uses and module lines;
- `CodegenOptions`, `CodegenArtifact`, and the three public failure constants;
- the Linux syscall constants (151–158), `IndexFailureAction`, `index_failure_action` and `runtime_failure_action`. These are reserved for MOD-12 `codegen/target/`.
- `CodegenBackend`;
- `compile_lowered`, `compile_lowered_with_gate`, `compile_validated`, `output_write_error`;
- the block-2 banner.

## 4. Visibility, façade, tests

- **Child declarations:** private `mod NAME;` (T1).
- **Moved private items:** they get `pub(super)` by `--wiring` where used outside their file. This includes `RuntimeFailure` and the I/O constants used by the coordinator or by tests.
- **Coordinator imports:** private `use CHILD::…;` lines by `--wiring`, for example `use failure::RuntimeFailure;` for `runtime_failure_action`.
- **Inline tests.** If the extracted tests use moved private free items through `use super::*;`, add `#[cfg(test)] use CHILD::{…};` in the coordinator by W1. The tests stay byte-identical.
- **Façade** (`--facade --surface-base 78d17db`, two-commit rule when a child needs both replacement and addition):
  - `pub use memory::{MemoryIntegrityPlan, PhysicalMemoryAccessPlan};`
  - `pub use failure::{index_oob_emergency_record, runtime_emergency_record};`

  Show the coverage table for every `pub` item of `src/codegen.rs` at base.

## 5. Standard items (no questions needed)

- `move_paths`: register the eight children and `tests.rs`; CODEOWNERS `/src/codegen/` already exists.
- Non-compiling runs: per `OD-MOD-BC-08B-DIVIDERS-02` §3.
- Reader inventory and retargets: per `OD-MOD-BC-09-READERS-01` §3.
- Classification repin: per `OD-MOD-BC-CLASSIFICATION-METADATA-01` and `OD-MOD-BC-10-METADATA-01`. Every site whose function moves changes `file`/`anchor.file`/`line`; the rest change `line` only.
- `mod_bc_baseline.sh`: unchanged (the coordinator stays).

## 6. Acceptance

- equivalence `verify` twice;
- runtime failure-ID tests unchanged;
- freestanding `nm -u` unchanged;
- `architecture_fitness` passes with edges unchanged;
- `cpb3_api_freeze`, `make quick`, `make integrity`;
- `wc -l src/codegen.rs` at most **360**;
- PR body: the coverage table, the reader table and the metadata table;
- `size-exception` under D-MOD-2;
- external review, push, PR titled `MOD-11: …`. No merge.

**Stop if:**

- an item outside §3 must move;
- the cap cannot be met without moving a MOD-12 item;
- any public path changes.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
