# Owner decision — MOD-10 item manifest (codegen split I)

**Decision ID:** `OD-MOD-BC-10-MANIFEST-01`
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-10 Owner Question — Codegen split item manifest"
**Base checked:** `origin/main` = `a05203e38d3b7d771d2440bce0ba2c0ea173ea5f` (MOD-09, PR #219)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-10-manifest-20261221.md`, first commit of the MOD-10 PR.

---

## 1. Findings (owner side, on `a05203e`)

1. **Layout.** `src/codegen.rs` holds four `impl<'ctx> LlvmCompiler<'ctx>` blocks:

   | Block | Lines | Contents |
   |---|---|---|
   | 1 | 278–479 | 14 members |
   | 2 | 731–3719 | 52 members |
   | 3 | 3731–4814 | owned text |
   | 4 | 4861–6122 | I/O |

   It also holds a trait impl `FieldValueAsWorking` (6790–6849) and inline tests (6124–6788).

2. **New blocker: banners attached to `impl` headers.** The top-level banner at lines 721–730 has no blank line before `impl` at 731. So `split_items` attaches it to the impl, and `impl_parts` makes it part of the **header key**. I confirmed this: the key starts with `// ====…`, while a plain child `impl<'ctx> LlvmCompiler<'ctx>` gets the key `impl<'ctx> LlvmCompiler<'ctx>`. Moving block-2 members into child files would therefore fail M1 as "moved to a different header". The same applies to the text banner on block 3 (lines 3721–3730) in MOD-11. Block 1 has no banner.

3. **No bare paths to child modules.** `codegen.rs` contains no bare `types::`, `context::`, `abi::`, `functions::`, `statements::` or `control_flow::` paths. All crate paths are absolute.

4. **`LlvmCompiler` is reached only inside `codegen.rs`.** It is still `pub` in `pub mod codegen`, so its public path must be preserved.

## 2. Preparation: detach the block-2 banner (`chore:`, pre-approved)

Commit `chore(mod-10): detach codegen banner from LlvmCompiler impl`, before the first `move:`. Insert **one empty line** between line 730 (the closing `// ====…` line of the banner) and `impl<'ctx> LlvmCompiler<'ctx> {` at line 731. The banner then stays in the coordinator as unchanged top-level text.

**Gate (show each output in the PR body):**

1. `git diff --numstat PREV..HEAD` prints exactly `1	0	src/codegen.rs`.
2. `git diff --ignore-blank-lines PREV..HEAD | wc -c` prints `0`.
3. `git diff -U1 PREV..HEAD` shows the one `+` line empty, with the `// ====…` line directly before it and the `impl` line directly after it.
4. `cargo fmt --check` passes. This commit may sit in a non-compiling run (`OD-MOD-BC-08B-DIVIDERS-02` §3), but it compiles here anyway.

**Standing rule:** this "banner detach" commit (one empty line between a top-level comment banner and the inherent `impl` it heads, when that impl's members will be split) is pre-approved under the same gate. It covers MOD-11 (block 3) as well. Editing or deleting a banner is never covered.

## 3. Manifest (binding)

| Destination | Items |
|---|---|
| `src/codegen/context.rs` | `struct LoopTarget`; `pub struct LlvmCompiler` (whole struct). From block 1: `new`, `with_target`, `with_callables`, `with_callable_signatures`, `current_block_has_terminator`, `create_entry_alloca`, `create_entry_alloca_typed`. From block 2: `local_ptr`. |
| `src/codegen/types.rs` | From block 1: `type_id_to_llvm`, `basic_type_fn_type` (the method). From block 2: `resolve_struct_llvm`, `int_llvm_type`, `narrow_int_primitive`, `float_primitive`, `bits_storage_type`, `is_bool_type`, `local_storage_type`, `hir_type_to_llvm`, `aggregate_field_llvm`, `unit_type_id`. Top-level: `pub fn basic_type_fn_type`, `pub fn wrap_width_int_type`. |
| `src/codegen/abi.rs` | From block 1: `declare_extern_func`, `declare_runtime_func`. From block 2: `bits_to_abi_value`, `float_abi_to_working`, `narrow_for_storage`, `widen_from_storage`. Top-level: `trait FieldValueAsWorking` and its `impl … for LlvmCompiler` (moved whole). |
| `src/codegen/functions.rs` | From block 2: `expect_frozen_function`, `declare_hir_function`, `emit_hir_function`, `wrap_native_entry_point`, `emit_hir_extern_function`, `predeclare_callables`. |
| `src/codegen/statements.rs` | From block 2: `emit_hir_block`, `emit_hir_stmt`. |
| `src/codegen/control_flow.rs` | From block 2: `emit_hir_if`, `emit_hir_while`, `emit_hir_loop`. |

### Stays in `src/codegen.rs` in MOD-10

**Public API and contracts:**

- the plans, options, artifact and public constants;
- `RuntimeFailure` and its impl, `IndexFailureAction`, the failure-action functions, the Linux syscall constants, and the emergency-record functions (MOD-11 failure / MOD-12 target policy);
- `pub trait CodegenBackend` (D-MOD-4: contract only until FUT-40);
- `compile_lowered`, `compile_lowered_with_gate`, `compile_validated`, `output_write_error`.

**MOD-11 concerns:**

| Concern | Items |
|---|---|
| numerics | `compare_to_i64`, `i64_to_bool`, `bool_to_i64`, `emit_float_binary`, `working_to_float`, `emit_float_cast`, `lower_numeric_cast`, `wrap_to_width` |
| expressions | `emit_hir_expr` (unchanged; MOD-D3 later) |
| calls | `emit_hir_call` |
| aggregates | `local_array_info`, `emit_hir_array_literal_init`, the `emit_hir_index_*` functions, `array_llvm_type`, `int_to_array_ptr`, `emit_array_copy`, `emit_index_bounds_guard`, `register_hir_struct`, `emit_hir_struct_constructor` |
| failure | `index_oob_failure_fn`, `index_oob_failure_fn_for`, `text_capacity_failure_fn`, `text_failure_fn`, `runtime_failure_fn_for` |
| memory | `emit_hardware_zone`, `emit_mmio_volatile_write`, `emit_mmio_volatile_read`, `MemoryIntegrityPlan`, `PhysicalMemoryAccessPlan` |
| text | all of block 3 |
| I/O | all of block 4, with its constants |

**Inline tests:** stay inline. MOD-11 extracts them to `src/codegen/tests.rs` by M2, the same reading as MOD-09.

Hardware zone and MMIO go to MOD-11 `memory.rs`, not to `functions.rs`. This differs from your proposal: they are memory-access emission, not callable emission.

Any item not named in this section stays in the coordinator. Moving it needs an OWNER-QUESTION.

## 4. Visibility and wiring

- **Child declarations:** in `src/codegen.rs`, declare every child as private `mod NAME;` (T1 forbids `pub(super) mod` in a top-level file).
- **`LlvmCompiler` and `LoopTarget` fields:** insert `pub(super)` on each private field. From `codegen::context`, this gives reach `crate::codegen`, which is the base reach. Use `--wiring`; no R1 is needed for a direct child. Fields that are already `pub` stay as they are.
- **Moved methods:** those called from the coordinator or a sibling get `pub(super)`. Methods already `pub` (`with_target`, `with_callables`, `with_callable_signatures`) stay unchanged.
- **Moved free functions and the trait:** they get `pub(super)` where they are used outside their file. The coordinator and siblings reach them through private paths (`types::wrap_width_int_type` and similar).
- **Façade:**
  - `pub use context::LlvmCompiler;`
  - `pub use types::{basic_type_fn_type, wrap_width_int_type};`

  Both run with `--facade --surface-base PR_BASE`. Show the coverage table (§2.1 of `OD-MOD-BC-08A-BOUNDARIES-01`).
- **Name rule** (as in MOD-09): `crate::types`, `crate::abi` and `inkwell::context` exist alongside the new `codegen::types`, `codegen::abi` and `codegen::context`. Moved code keeps its absolute paths. Stop if any line would make a bare `types::`, `abi::` or `context::` refer to a different module than at base.

## 5. Readers (`OD-MOD-BC-09-READERS-01` §3)

Your inventory is accepted as the starting list. Retarget each reader so the scanned text equals the base text, with no scope loss.

- `scripts/dev/mod_bc_baseline.sh` line 90 (harness-locked) is unchanged. `src/codegen.rs` stays the coordinator, so `touch` still triggers the rebuild.
- `version_reference_hygiene_runtime.py`: keep `src/codegen.rs` and add every `src/codegen/*.rs`.
- `validate_freestanding.py` (line 163): retarget to the coordinator plus the children, preserving what it reads.

Any predicate, count or anchor change means stop.

## 6. Commit sequence

1. `docs:` — this decision.
2. `chore:` — `move_paths` (the six children) and CODEOWNERS `/src/codegen/`.
3. `chore:` — the banner detach (§2).
4. `move:` commits by destination; default mode, zero mismatches, non-empty ranges. They may form one non-compiling run.
5. `wire:` — `--wiring --surface-base PR_BASE`. The run ends here and the tree compiles.
6. `facade:` — `--facade --surface-base PR_BASE`.
7. `fmt:` — only if needed.
8. `test:` — the reader retargets.

**Acceptance:**

- the equivalence harness `verify` passes twice, with `records.jsonl` byte-identical (this covers "normalised IR identical");
- freestanding `nm -u` is unchanged; show the before and after output;
- `architecture_fitness` passes with `allowed-edges.json` unchanged;
- `cpb3_api_freeze`, `make quick`, `make integrity`;
- the reader inventory table is in the PR body;
- `size-exception` under D-MOD-2;
- external review, push, PR titled `MOD-10: …`. No merge.

**Stop if:**

- an item outside the manifest must move;
- any `pub` item loses its public path;
- the banner detach does not make M1 pass with zero mismatches.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
