# LLVM promises table (OPT-1, card O1)

**Date:** 2027-01-01
**Measured build:** `6ff8c97d074d0328c8313a4e3e6f5b3e56840d82`
**Work order:** [`docs/governance/opt-1-o1-work-order.md`](../governance/opt-1-o1-work-order.md), section 3
**Status of this file:** first O1 checkpoint. Table only. No test, repair or source change is part of it.

Authority is not changed by this file. `current-authority.md` stays the entry point.

## 1. How to read this table

- One row for each place, or for one helper that all callers use. Functions are named, not lines.
- **Result** is one of: `KEEP`, `REPAIR`, or `REMOVE`. `KEEP` means that the promise is true and that the test in the evidence column shows it; `REPAIR` names the pull request that made it true.
- No O2 pass is enabled by this table. The tests run the same program as built and after `default<O2>` with the pinned tools.
- **Evidence** says `BASE pNN` when a baseline probe (section 2) ran on the unmodified build and
  matched the source-defined expectation. A baseline match is **not** an O2 result.
- Promise classes are split in two layers, see section 3.

## 2. Evidence used

All evidence was produced on the unmodified build at the base commit, with the pinned LLVM
(`LLVM_SYS_231_PREFIX`, 23.1.7). The
probe artifacts were measured from the committed build identified above; scratch-directory names are intentionally omitted from this authority document.

| Item | Result |
|---|---|
| Build (`build.log`) | `cargo build` finished; 43 warnings in the library, none about promises |
| Probes `p01`..`p12` (`baseline-results.txt`) | 12 of 12 exit code as expected. No wrong result, no memory error |
| `opt -passes='verify,lint'` over the 12 emitted `.ll` (`opt-verify-lint.txt`) | all `rc=0`. Findings: see section 7 |
| Source site counts (`promise-counts-by-class-file.txt`, `promise-sites-by-fn.txt`) | re-counted on the live tree at this commit; equal (section 5) |
| Emitted-IR token scan (`ir-token-scan.txt`) | see section 4 |

Probe list and expected exit code: `p01_div_min` 0, `p02_div_zero` 70 (`logicodex-rt:1006`),
`p03_shifts` 0, `p04_shift_neg` 70 (`1007`), `p05_float_int` 0, `p06_index_last` 0,
`p07_index_len` 70 (`1001`), `p08_index_wide` 70 (`1001`), `p09_index_neg` 70 (`1001`),
`p10_enum_match` 7, `p11_finite_volatile_free` 0, `p12_own_fn_names` 0.

This first round had no O2 run and no sanitizer. Later tests added them: the probes, the examples and
the lint in `tests/opt_o1_llvm_promises.rs`, and the limits, sanitizers and names in `tests/o1_*.rs`.

## 3. Two layers: what the builder writes, and what is in the `.ll`

1. **Source builder (this table, Part A and B).** What `src/codegen.rs`, `src/codegen/**` and
   `src/codegen/target/**` (without `tests.rs`) ask inkwell to build. This is what a reviewer can change.
2. **Post-backend emitted IR.** `compile_to_object` in `src/codegen.rs` calls
   `target_machine.write_to_file(...)` first and `module.print_to_file(...)` for `--emit-ir` after it.
   The backend is built at `OptimizationLevel::Aggressive` for object and freestanding targets and
   `Default` for wasm (`build_target_machine_with_arch` in `src/os/target.rs`). The printed `.ll`
   therefore is **not** what the builder wrote. It already contains things the builder never asked for:
   - `nuw nsw` on `shl` (observed: `p06`..`p09`, 2 each; text `%2 = shl nuw nsw i64 %acopy_i, 3`);
   - `align N` on every `load`, `store` and `alloca` (observed in all twelve probes, 3 to 31 each);
   - a `target datalayout` line (observed in the probes; the builder has no `set_data_layout` or `set_triple`).

   The builder has no `nsw`, `nuw`, `exact`, `align` setter or datalayout call (grep at this commit: 0).
   So these are **not** source promises. They are the backend's own conclusions, printed late.
   Any O2 harness that feeds the printed `.ll` to `opt` feeds a module the backend already changed.
   Whether to feed the printed `.ll` or an IR printed before `write_to_file` is a harness decision
   that belongs to the O1 test commit, and to O2 for the ordering of `--emit-ir`. It is noted here only.

## 4. Emitted-IR token scan, per probe

From `ir-token-scan.txt`. `attrs` are the attribute groups found. These are `.ll` counts (layer 2).

| Probe | inbounds | unreachable | align | nsw | volatile | asm | attribute groups (count) |
|---|---|---|---|---|---|---|---|
| p01_div_min | 0 | 4 | 31 | 0 | 0 | 3 | cold 2, nobuiltin 4, noreturn 2, nounwind 2 |
| p02_div_zero | 0 | 2 | 12 | 0 | 0 | 3 | cold 2, nobuiltin 3, noreturn 2, nounwind 2 |
| p03_shifts | 0 | 3 | 21 | 0 | 0 | 3 | cold 2, nobuiltin 4, noreturn 2, nounwind 2 |
| p04_shift_neg | 0 | 2 | 12 | 0 | 0 | 3 | cold 2, nobuiltin 3, noreturn 2, nounwind 2 |
| p05_float_int | 0 | 0 | 16 | 0 | 0 | 0 | nobuiltin 4, nounwind 3 (word count; see note) |
| p06_index_last | 3 | 2 | 17 | 2 | 0 | 3 | cold 2, nobuiltin 3, noreturn 2, nounwind 2 |
| p07_index_len | 3 | 2 | 17 | 2 | 0 | 3 | same as p06 |
| p08_index_wide | 3 | 2 | 17 | 2 | 0 | 3 | same as p06 |
| p09_index_neg | 3 | 2 | 17 | 2 | 0 | 3 | same as p06 |
| p10_enum_match | 0 | 0 | 3 | 0 | 0 | 0 | nobuiltin 2 |
| p11_finite_volatile_free | 0 | 0 | 5 | 0 | 2 | 0 | nobuiltin 2 |
| p12_own_fn_names | 0 | 0 | 6 | 0 | 0 | 0 | nobuiltin 4 |

Reading notes, not conclusions:

- `p05_float_int` has `nounwind` 3 and no `noreturn` or `cold`. Read in its `.ll`: two comment lines
  `; Function Attrs: ... nounwind ...` and one group `attributes #1 = { nocallback nocreateundeforpoison
  nofree nosync nounwind speculatable willreturn memory(none) }` on the declarations
  `@llvm.fptosi.sat.i64.f64` and `@llvm.fptoui.sat.i8.f64`. These are LLVM's own intrinsic attributes, not
  builder attributes (see row A12a). The token scan counts words, so comments count too.
- `p11_finite_volatile_free` has `volatile` 2 but its program has no device access: the program is
  a counted loop of 1,000,000 turns with no hardware zone. Read in its `.ll`: the two tokens are the
  module name in `; ModuleID = 'p11_finite_volatile_free'` and `source_filename`. No volatile
  instruction (row A18a). The probe is **not** an endless loop; it does not test B12 (row B12).
- `p10_enum_match` has no `unreachable` in its `.ll`. It does not reach the `LoweredExhaustiveMatch`
  `unreachable` of row A10. It is evidence only for a valid tag.

## 5. Discovered counts (source builder, layer 1)

Live count on the tree at this commit (`grep -c` over `src/codegen.rs`, `src/codegen/**`,
`src/codegen/target/**`, without `tests.rs`), equal to the baseline scan. These are the
numbers the guard manifest in section 8 carries.

| Class (token) | Total | By file |
|---|---|---|
| `inbounds` (`build_in_bounds_gep`) | 11 | `aggregates.rs` 8, `types.rs` 1, `text.rs` 1, `expressions.rs` 1 |
| `unreachable` (`build_unreachable`) | 9 | `control_flow.rs` 2, `aggregates.rs` 2, `text.rs` 2, `failure.rs` 1, `numerics.rs` 1, `functions.rs` 1 |
| attribute create (`create_enum_attribute`) | 4 | `failure.rs` 1, `functions.rs` 1, `abi.rs` 1, `codegen.rs` 1 |
| attribute add (`add_attribute`) | 6 | `failure.rs` 1, `functions.rs` 1, `abi.rs` 1, `codegen.rs` 3 |
| constant global (`set_constant`) | 2 | `text.rs` 1, `aggregates.rs` 1 |
| global add (`add_global`) | 3 | `text.rs` 1, `aggregates.rs` 1, `expressions.rs` 1 |
| volatile (`set_volatile`) | 2 | `memory.rs` 2 |
| inline asm (`create_inline_asm`) | 5 | `target/linux_x86_64.rs` 5 |
| int to pointer (`build_int_to_ptr`) | 13 | `aggregates.rs` 5, `statements.rs` 2, `text.rs` 2, `io.rs` 1, `calls.rs` 1, `context.rs` 1, `expressions.rs` 1 |
| pointer to int (`build_ptr_to_int`) | 31 | `io.rs` 9, `aggregates.rs` 6, `statements.rs` 4, `calls.rs` 2, `text.rs` 2, `functions.rs` 3, `expressions.rs` 3, `target/linux_x86_64.rs` 2 |
| signed div / rem | 1 / 1 | `numerics.rs` |
| unsigned div / rem | 2 / 2 | `numerics.rs` 1 each, `text.rs` 1 each |
| shifts (`build_left_shift` / `build_right_shift`) | 1 / 2 | left: `numerics.rs`; right: `numerics.rs` 1, `io.rs` 1 |
| float to int (`llvm.fptosi.sat` / `llvm.fptoui.sat`) | 1 / 1 | `numerics.rs` (`lower_numeric_cast`) |
| `nobuiltin` | 1 | `functions.rs` (`declare_hir_function`) |
| struct GEP (`build_struct_gep`, which also emits `inbounds`) | 7 | `text.rs` 2, `aggregates.rs` 4, `types.rs` 1; written promise A1a, layout dependency B13 |
| Zero sites (must stay 0 until a row exists) | 1 total | `build_memcpy`, `build_memmove`, `build_memset`, `nsw`, `nuw`, `exact`, `mustprogress`, `willreturn`, `noalias`, `nonnull`, `noundef`, `dereferenceable`, fast-math flags, `build_gep` (non-inbounds), `set_data_layout`, `set_triple`; `set_alignment` is its own class B7 |

The `build_struct_gep` live count (`aggregates.rs` 4, `text.rs` 2, `types.rs` 1 = 7) was re-run and
equals `promise-sites-by-fn.txt`.

## 6. The table

Columns: **ID**, **File · function**, **Promise**, **Reason / enforcing check (from source)**,
**Evidence / test**, **Result**. "Test needed" means no test exists yet and the work order requires one
(`tests/opt_o1_llvm_promises.rs`, not in this commit).

### Part A: promises written in the code (layer 1)

#### A-inbounds: `inbounds` address

| ID | File · function | Promise | Reason / enforcing check | Evidence / test | Result |
|---|---|---|---|---|---|
| A1 | `aggregates.rs` · `emit_element_slot` (array and view), guard `emit_index_bounds_guard` | Element `[0, idx]` / `[idx]` lies inside the object | Guard comes first: index widened to i64, then unsigned `idx < len`, else the failure function. A constant index skips the guard only when `idx < len`. | `p06`..`p09`; `tests/o1_limits.rs::every_runtime_failure_ends_the_program` (index at the length, and in an empty view) and `empty_parts_and_self_assignment`, as built and after O2; `tests/o1_addresses.rs` under AddressSanitizer. | KEEP |
| A1a | `aggregates.rs`, `text.rs`, `types.rs` · `build_struct_gep` | Struct field GEP is in bounds | Inkwell's `build_struct_gep` emits an `inbounds` struct GEP. The seven sites are written promises and must be counted with the inbounds sites, not treated only as the data-layout class B13. | Guard manifest: `struct_gep` count 7; test needed: tagged/untagged layout comparison. | KEEP — manifest/architecture row |
| A2 | `aggregates.rs` · `form_array_part` | `gep start` is at most `len` (`[x..<y]`) | `range_is_valid` (`end <= len`, or `end < len` for `..=`, and `start <= end`, unsigned) runs before the GEP; a failing range goes to an `unreachable`-terminated failure block. `start == len` is a legal one past the end and the part has length 0. | `tests/o1_limits.rs::empty_parts_and_self_assignment` (`[4..<4]`, `[0..<0]`, a part of an empty part) and `every_runtime_failure_ends_the_program` (end past the length, start after end, negative start). | KEEP |
| A3 | `aggregates.rs` · `emit_hir_array_literal_init`, `emit_hir_array_fill`, `emit_array_copy` | Loop index is below the constant length | Loop bound `ult i, len` with a constant length; literal init requires `elements.len() == len` (read, not checked by a test). | `tests/o1_limits.rs::empty_parts_and_self_assignment`: fill of length 1, literal and copy of length 0 and 1, as built and after O2. | KEEP |
| A4 | `aggregates.rs` · `emit_hir_index_store` and the exchange places (`emit_hir_exchange`) | Same as A1 | Read: a store (`emit_hir_index_store`), a load (`emit_hir_index_load`) and a scalar `replace`/`swap` place (`emit_hir_index_slot`) all call `emit_element_slot`, which runs the bounds guard before its GEP. A place that holds a text, a struct or an array is evaluated to its address by `emit_hir_index_load`, so through the same guard. `emit_hir_exchange` has both addresses before any byte moves. | `tests/o1_addresses.rs::a_store_or_an_exchange_stays_inside` under AddressSanitizer and after O2: last element, a place exchanged with itself, rows, structs, views. Control: `PAST_THE_END`. | KEEP |
| A5 | `text.rs` · `byte_at` | Index is below the text buffer | Every caller is listed in A5.1–A5.8 and has a guarding condition before the GEP/load/store. The guard is capacity- or length-based, not a post-hoc claim. | `tests/o1_text_bounds.rs`: empty text, empty end part, and limit matrix under per-function AddressSanitizer. | REPAIR — #313 / tests/o1_text_bounds.rs; caller evidence added |
| A5.1 | `text.rs` · `text_read_part` | `start <= end <= len` before `byte_at(bytes, start)` | `emit_text_range_guard` rejects `start > end` and `end > len`; empty end parts are handled without dereferencing. | `a_slice_of_an_empty_part_at_the_end_reads_nothing` | REPAIR — #313 |
| A5.2 | `text.rs` · `emit_byte_copy` | `i < len` and destination offset is below capacity | The loop condition is `i < len`; destination offsets are formed from the guarded destination offset and loop index. | `every_text_operation_stays_inside_at_the_limits` | KEEP — guard evidence present; test evidence retained |
| A5.3 | `text.rs` · `emit_text_byte_at` | `index < len` before load | The runtime bounds guard precedes `byte_at(bytes, index)`. | `every_text_operation_stays_inside_at_the_limits` | KEEP — guard evidence present; test evidence retained |
| A5.4 | `text.rs` · `emit_text_push_byte` | `len < capacity` before store | The capacity guard precedes `byte_at(bytes, len)`. | `every_text_operation_stays_inside_at_the_limits` | KEEP — guard evidence present; test evidence retained |
| A5.5 | `text.rs` · `emit_text_equality` | loop index is below both lengths | The equality loop exits at the bounded common length before both byte loads. | `every_text_operation_stays_inside_at_the_limits` | KEEP — guard evidence present; test evidence retained |
| A5.6 | `text.rs` · `emit_text_slice` | `start <= end <= source length`, destination capacity fits | Source and destination guards precede the source `byte_at` and copy loop. | `a_slice_of_an_empty_text_reads_nothing`, `every_text_operation_stays_inside_at_the_limits` | REPAIR — #313 |
| A5.7 | `io.rs` · `io_load_byte` and path/line builders | scan index is below the allocated scratch buffer | The IO loops stop at the scratch capacity or the terminating condition before each `byte_at` access. | IO coverage in the repository suite; reviewer ASan audit of the file/stdin cases | KEEP — guard evidence present; test evidence retained |
| A5.8 | `text.rs` · `emit_text_read_arg` / literal and print paths | fixed literal or computed offset is within the allocated text | Literal copies use the literal length; print appends at the guarded current length; owned text view formation uses the fixed layout offset. | `every_text_operation_stays_inside_at_the_limits` | KEEP — guard evidence present; test evidence retained |
| A6 | `types.rs` · `field_ptr` (tagged layout) | Byte offset from `LayoutEngine` is inside the storage | The storage of a tagged value has the size that `LayoutEngine` gives; each field with its whole size is inside it, aligned, and behind the tag. | `tests/o1_layouts.rs::layout_engine_and_llvm_agree_on_every_struct`: 171 pairs of payload types, the storage read from the emitted IR. Control: a field moved behind the storage is found. | KEEP |
| A7 | `expressions.rs` · `actor_word` | Word index is below `words_ty` | `words_ty` is built from the same `args.len()`; the index is a compile-time constant. | `tests/o1_limits.rs::constants_and_actor_words_in_the_ir`: actors with 0 and 1 arguments; `tests/o1_actor_threads.rs`: 2 and 5 arguments. | KEEP |

#### A-unreachable: `unreachable`

| ID | File · function | Promise | Reason / enforcing check | Evidence / test | Result |
|---|---|---|---|---|---|
| A8 | guard sites: `numerics.rs` · `emit_integer_guard`; `aggregates.rs` · `emit_index_bounds_guard`, `form_array_part`; `text.rs` · `emit_text_guard`, `emit_text_intrinsic` | The call before `unreachable` never returns | Each goes to a function made by `runtime_failure_fn_for`, which ends in an exit syscall (x86_64 Linux) or `llvm.trap` (freestanding); an unsupported target is a build error. | `tests/o1_limits.rs::every_runtime_failure_ends_the_program`: records 1001 to 1007, so also each text guard. Freestanding and wasm: `tests/lex_hf2_defined_semantics.rs::freestanding_and_wasm_trap_and_add_no_undefined_symbol` and `tests/m13_owned_text.rs::freestanding_guard_traps_and_object_has_no_undefined_symbols`. | KEEP |
| A9 | `failure.rs` · `runtime_failure_fn_for` | After the exit syscall nothing runs | The inline asm is not marked as noreturn to LLVM. The function is `noreturn` only by attribute and by the `unreachable` after the asm. The reason is the kernel: `exit_group` does not return. True on hosted x86_64 Linux. On freestanding the body follows `llvm.trap`. | `tests/o1_limits.rs::every_runtime_failure_ends_the_program`: after O2 too, nothing is printed after the failure, and the record and exit code 70 are the same. | KEEP |
| A10 | `control_flow.rs` · `emit_hir_if` (the `LoweredExhaustiveMatch` else branch) | The condition is the constant `true` | An `if` with this origin has no `else` in one case only: the scope around the hidden locals of a `match`, and its condition is the literal `true`. An exhaustive enum `match` without `_` gives its last arm as the `else`, without a test (`branches` in `src/semantic_gate/matches.rs`), so an unknown tag takes the last arm and never reaches this block. | `semantic_gate::matches::tests::a_branch_without_else_is_taken_by_a_constant` over enum, generic enum, `Option`, `Result`, integer and text matches, with and without `_`. | KEEP |
| A11 | `control_flow.rs` · `emit_hir_if` (dead merge), `functions.rs` · `emit_hir_function` (function-end block) | The block has no predecessor | LLVM use-list of the block is empty when `unreachable` is placed (read). Phis and blocks reachable only from dead blocks not re-read. | `tests/o1_limits.rs::empty_parts_and_self_assignment`, function `both`: each way returns, in a loop and at the end, as built and after O2. `opt -passes=verify` over the examples. | KEEP |

#### A-attr: function attributes

| ID | File · function | Promise | Reason / enforcing check | Evidence / test | Result |
|---|---|---|---|---|---|
| A12 | `failure.rs` · `runtime_failure_fn_for` | `noreturn`, `cold`, `nounwind` on the failure functions | Body is the exit syscall or trap; the functions are `Internal`. | `tests/o1_limits.rs::every_runtime_failure_ends_the_program`: only the failure functions are `noreturn`, and each of them really ends the program. | KEEP |
| A12a | `nounwind` etc. on `llvm.fptosi.sat` / `llvm.fptoui.sat` declarations in `p05_float_int.ll` | Intrinsic declarations carry LLVM's own attribute group (`nocallback nocreateundeforpoison nofree nosync nounwind speculatable willreturn memory(none)`) | Added by LLVM when the intrinsic is declared (`lower_numeric_cast` asks for the intrinsic by name). The builder's explicit attribute sites are A12, A13 and A13a. These are LLVM facts about its own intrinsics, and the row records that `willreturn` and `memory(none)` in the `.ll` are not ours. | BASE `p05` `.ll` read (`declare ... #1`). | KEEP — not ours |
| A13 | `functions.rs` · `declare_hir_function` | `nobuiltin` on every own function | Set on every function of the program. Functions that the compiler adds do not have it: `__ldx_*` is reserved (`LDX-0133`), and the failure functions and actor wrappers are found by the compiler and not by name. Before the repair a program function with such a name was called in their place, and one named `malloc` replaced the C function for the actor runtime; functions of a linked program are internal now. | `tests/o1_symbol_names.rs`: names of failure functions, of actor wrappers, of the actor runtime and of C functions. `tests/o1_limits.rs::own_functions_are_never_library_functions` after O2. `p12_own_fn_names`. | REPAIR — #315 |
| A13a | `abi.rs` · `extend_narrow_arguments` | Narrow integer extern parameters carry the C ABI extension attribute | `BOOL`, `U8`, `U16` get `zeroext`; `I8`, `I16` get `signext`. The attribute is attached only to the corresponding parameter declaration; results deliberately get no extension attribute. | `tests/o1_extern_arguments.rs`: `t_i8`, `t_i16`, `t_u8`, `t_u16`, `t_bool`, mixed `t_many`, and return-width cases under the system compiler and pinned Clang. | **REPAIR — merged PR #311** |
| A13b | `codegen.rs` · `touch_each_stack_page` | `"probe-stack"="inline-asm"` on every function of a hosted native object | Not a promise to the optimizer but a request to the backend: a frame larger than a page touches each new page in order. Set after the passes, on the clone that becomes the object, so the printed IR does not show it. Freestanding and WebAssembly do not get it. | `tests/f09_full_stack.rs`: large frames in the main program and in an actor; `a_frame_that_is_not_used_from_its_end_is_reported_too` fails without it. | KEEP — F-09 |
| A13c | `codegen.rs` · `keep_to_kernel_rules` | `noredzone` and `"no-builtins"` on every function of a freestanding object | Requests to the backend and the passes, not promises: no data below the stack pointer, where an interrupt writes, and no call to `memcpy` or `memset`, which a kernel may not have. Set on the clone that becomes the object, so the printed IR does not show them. | `tests/fs1_freestanding.rs`: `nothing_is_kept_below_the_stack_pointer`, `an_object_needs_only_the_print_function`. | KEEP — FS-1 |
| A14 | `abi.rs` · `declare_extern_func`, `declare_runtime_func`; `context.rs` · `new` (`logicodex_print_i64`) | Extern and runtime declarations carry no `nounwind`, `noreturn` or `cold` | None are set by the builder (attribute sites are A12, A13 and A13a); the narrow-argument `zeroext` / `signext` parameter attributes are the explicit exception recorded in A13a. | `tests/o1_limits.rs::every_runtime_failure_ends_the_program` reads the attributes of each `logicodex_` declaration; `guard_live_tree_matches_manifest` counts the attribute sites. | KEEP |

#### A-const: constant globals

| ID | File · function | Promise | Reason / enforcing check | Evidence / test | Result |
|---|---|---|---|---|---|
| A15 | `aggregates.rs` · `emit_zeroed` (`tagged_zero`, private constant) | Nothing writes to it; its address is not compared | Used only as a copy source (read). A private constant may be merged by LLVM, so two copies may share one address. | `tests/o1_limits.rs::constants_and_actor_words_in_the_ir`: each use of the constant in the IR is a read or a copy source. `emit_zeroed` is its one user. | KEEP |
| A16 | `text.rs` · `emit_text_view_argument` (`view_text`) | A text literal passed as a view is never written | The rule is `semantic_gate.view_readonly`: a read-only `STR[]` parameter cannot be written, replaced or swapped through its view. The gate checks the root through fields and indexes before code generation. | `tests/o1_limits.rs::text_literals_are_read_only_and_print_gives_its_buffer_back`; `tests/lex_p05_v2_str_view.rs::every_writing_built_in_rejects_a_read_view`. | KEEP |
| A17 | `target/linux_x86_64.rs` · `emit_failure_body` (record string) | The failure record is never written | Passed only to the write syscall (read). | `tests/o1_limits.rs::every_runtime_failure_ends_the_program`: no store to a record, and the text arrives whole after O2. | KEEP |
| A17a | `expressions.rs` · `actor_count_global` (`add_global`, not constant) | The running counter of an actor is a normal global, not constant | It is not marked constant, so no constant promise. Thread promise is B10. | `tests/o1_limits.rs::constants_and_actor_words_in_the_ir`: `internal global`, not `constant`. | KEEP |

#### A-volatile: volatile access

| ID | File · function | Promise | Reason / enforcing check | Evidence / test | Result |
|---|---|---|---|---|---|
| A18 | `memory.rs` · `emit_mmio_volatile_write`, `emit_mmio_volatile_read`; `context.rs` · `local_ptr` (`inttoptr` for `hw_decl_addrs`) | Every device access is volatile, in source order, once | PR #309 makes volatility follow the hardware declaration, not only `hw_zone_depth`; the semantic gate rejects unsupported hardware places and outside-zone use. Accesses use the register's own width and address-bounded alignment. | `tests/o1_hardware_access.rs`: width, array elements, repeated reads, match-once, compound access, object sequence; `cargo test --no-fail-fast`: 2472 passed, 0 failed. | **REPAIR — PR #309** |
| A18a | `p11_finite_volatile_free.ll`, 2 `volatile` tokens | No volatile instruction for a program with no device access | The two tokens are the module name and `source_filename` (`p11_finite_volatile_free`), not instructions (`.ll` lines 1 and 2). | `tests/o1_limits.rs::constants_and_actor_words_in_the_ir`: no volatile instruction. With a device: `tests/o1_hardware_access.rs`. | KEEP — scan artifact |

#### A-asm: inline assembly

| ID | File · function | Promise | Reason / enforcing check | Evidence / test | Result |
|---|---|---|---|---|---|
| A19 | `target/linux_x86_64.rs` · `emit_failure_body` (`rt_sigprocmask`, `write`, `exit_group`) | Constraints, clobbers and memory are correct | `create_inline_asm(..., side_effects=true, align_stack=false, dialect=None, can_throw=false)`; outputs `={ax}`, inputs `ax, di, si, dx, r10`, clobbers `~{rcx},~{r11},~{memory},~{dirflag},~{fpsr},~{flags}` (read). The sigprocmask mask is a stack `alloca` whose address is passed as an integer; `~{memory}` is what covers it. | `tests/o1_limits.rs::every_runtime_failure_ends_the_program`: the record is written from memory and the exit code is 70, as built and after O2. | KEEP |
| A19a | `target/linux_x86_64.rs` · `emit_syscall_helper_body`, `emit_print_write` | Syscall helper uses the right registers | 4 params use `ax,di,si,dx`, 5 add `r10`; a 6-argument call is not possible (read). `align_stack=false`: no call is made from the asm. | `tests/o1_limits.rs::system_calls_keep_their_memory_after_o2`: text that the kernel wrote is read after the call, also after O2. | KEEP |

#### A-misc: `nsw`, `nuw`, `exact`, parameter attributes, `align`

| ID | File · function | Promise | Reason / enforcing check | Evidence / test | Result |
|---|---|---|---|---|---|
| A20 | whole `src/codegen*` | The builder emits no `nsw`, `nuw`, `exact`, `align` setter or fast-math flag | Grep: 0 sites for all (section 5). Narrow extern parameter attributes are recorded separately in A13a. | `guard_live_tree_matches_manifest`, class `zero_sites`; its self-test adds a promise and must fail. | KEEP |
| A20a | post-backend `.ll` (layer 2) | LLVM's own `nuw nsw` on `shl` in the printed `.ll` are correct | Not a builder promise. Origin: `llc` at `Aggressive` (observed after `write_to_file`). Correct by construction of the backend pass; the row is here so no one reads them as source promises. | BASE `p06`..`p09`: 2 each. | KEEP — not ours |

### Part B: promises nobody wrote (LLVM assumes in silence)

| ID | Class | File · function | LLVM assumes | Reason / enforcing check | Evidence / test | Result |
|---|---|---|---|---|---|---|
| B1 | Division and remainder | `numerics.rs` · `emit_int_div_rem`; `text.rs` · `emit_text_append_i64` (constant divisor 10) | Divisor not zero, and not `MIN / -1` | A literal `-1` is lowered to negate, so no `sdiv`. A literal non-zero divisor has no guard. Any other divisor: zero check, then a select that divides by 1 when the divisor is -1, then a select for the quotient. Unsigned: zero check only. The working value is i64 and is wrapped to the narrow width after. | `tests/o1_limits.rs::arithmetic_at_the_limits`: `MIN / -1` and `MIN % -1` at each signed width, `0 / -1`, unsigned; zero in `every_runtime_failure_ends_the_program`. As built and after O2. | KEEP |
| B2 | Shifts | `numerics.rs` · `emit_int_shift`; `io.rs` · `io_file_read_at_helper` (constant shift 1) | Amount smaller than the width | In-range literal: plain shift. Otherwise a sign check and a select so the amount is saturated before the shift. The shift is on the i64 working value, so amount < 64 holds there; narrow types use `int_width`. | `tests/o1_limits.rs::arithmetic_at_the_limits`: width - 1, width and more at 8, 16, 32 and 64 bits; a negative count in `every_runtime_failure_ends_the_program`. As built and after O2. | KEEP |
| B3 | Float to integer | `numerics.rs` · `lower_numeric_cast` / `emit_float_cast` | Value fits the integer | Uses `llvm.fptosi.sat` and `llvm.fptoui.sat`, which do not give poison; then sext or zext to i64. | `tests/o1_limits.rs::arithmetic_at_the_limits`: NaN, both infinities, 2^63, 2^31, 128.0, 256.0 and values below the least, as built and after O2. | KEEP |
| B4 | Memory copy | `aggregates.rs` · `emit_array_copy`, `emit_copy`, `emit_field_copies`, `struct_copy_fn` (`__ldx_copy_N`) | No overlap, if LLVM turns a loop into `memcpy` | The builder emits no `memcpy`, `memmove` or `memset` (0 sites). Copies are loops and per-field load and store with no `noalias`. LLVM's loop-idiom pass must prove no overlap itself. The risk is the copy direction for an overlap case: `a = a`, `INOUT`, `swap` of one place. | `tests/o1_limits.rs::empty_parts_and_self_assignment`: an array, a nested array, a row and a struct assigned to itself, `swap` of one place, after O2. `tests/o1_addresses.rs::a_store_or_an_exchange_stays_inside`. | KEEP |
| B5 | Load of unwritten memory | `text.rs` · `new_text_storage` (sets only `len`); `aggregates.rs` · `emit_array_copy`, struct and array init, `emit_zeroed` | No branch, address or output depends on a byte that was not written | Text buffers are not zero-filled. `text_copy` stops at `len`, but the copy of a struct with a text field copies the whole capacity (`acopy` loop), so unwritten bytes **are** loaded and stored again. They are only moved: every read that decides something is bounded by `len`, or reads a field that the constructor wrote. Tagged values are zero-filled from a constant. | `tests/o1_unwritten_memory.rs` under MemorySanitizer, with a control in LLVM IR that must be reported: returned structs, arrays of structs, `Option` with and without a value, `==`, print. Reviewer: 360 generated and 36 repository programs, no finding. Programs that read a file or stdin are left out: the kernel writes through inline assembly, which MemorySanitizer does not follow. | KEEP |
| B6 | Bool and enum tags | `expressions.rs` · `emit_hir_local`, `emit_hir_field`; `aggregates.rs` tag loads; A10 | Stored value is valid | An enum tag is an `i64`: LLVM assumes nothing about its value. A tag that is no variant would be a wrong value, not undefined behaviour; it cannot come from C (`OD-FFI-ENUM-01`, PR #312). A BOOL is an `i1` in memory, and its byte must be 0 or 1. Every writer stores an `i1`, or copies a BOOL that one of them wrote. | `tests/o1_bool_values.rs::every_stored_bool_is_zero_or_one`: fields, arrays, fill, views, `INOUT`, `swap`, `replace`, `Option`, struct copy; as built and after O2. Control: a byte 2 gives two different answers. Results from C: `tests/o1_extern_arguments.rs`. Actor arguments: `tests/o1_actor_threads.rs`. | KEEP |
| B7 | Alignment | `aggregates.rs` · `int_to_array_ptr`, `emit_copy_from`; `text.rs` · `text_ptr_from_int`; `statements.rs`, `expressions.rs` (`build_int_to_ptr`); `context.rs` · `local_ptr` (MMIO); `expressions.rs` · actor wrapper word loads | An access without an `align` set by us has the natural alignment of its type | `PR #309` sets alignment on the two hardware MMIO helper paths only, bounded by the actual address and access width. The backend still supplies `align` elsewhere. Other integer-to-pointer sites remain in scope. | `tests/o1_hardware_access.rs`: I8/I16/I32/I64 widths and odd-address alignment; `cargo test --no-fail-fast`: 2472 passed, 0 failed. | **REPAIR — PR #309 (hardware accesses)** |
| B8 | Integer to pointer and back | `calls.rs`, `aggregates.rs` (`view_parts`, `emit_place_ptr`, `emit_copy_from`), `statements.rs`, `expressions.rs`, `io.rs` (`io_byte_ptr`), `text.rs` | The address still names the same object | Addresses are passed as `i64` (`ptrtoint` and `inttoptr`). `ptrtoint` exposes the object, and an `inttoptr` may then name it; LLVM may assume otherwise only after a promise such as `noalias`, and the builder has 0 sites of it. A `[]T` view is `(address, len)`; a part moves the pointer inside its object before the conversion. The gate refuses a place that is passed twice when one parameter is `INOUT` (`LDX-0074`). | `tests/o1_addresses.rs::a_view_and_its_array_see_each_other`: writes through parts, parts of parts, struct fields and text, read by the caller; under AddressSanitizer and after O2. Control: `FALSE_PROMISE` changes its result at O2. | KEEP |
| B9 | Calls | `abi.rs` · `declare_extern_func`; `ffi.rs` (runtime list, `CallableRegistry`); `runtime_actor.c`; `os/linux.rs` asm | The declared signature equals the real one | Externs of a program come from the registry; narrow parameters are extended (PR #311) and an enum is no result (PR #312). Each `logicodex_` function is declared with the type that the C runtime or the assembly has. `try_send` and `try_recv` have no runtime, and the gate refuses them (`LDX-0071`). | `tests/o1_calls_and_values.rs::every_runtime_function_has_its_declared_type` compiles the C runtime and compares the types; the four assembly functions are a list that must be complete. `tests/o1_extern_arguments.rs`. Control: a wrong result type is a difference. | REPAIR — #311, #312 |
| B10 | Threads | `runtime_actor.c` (`lx_actors_lock`, `lx_own_count` `__thread`); `expressions.rs` · `actor_count_global` (`__actor_<name>__running`, `Internal` i64); channels | No data race | Generated code never reads the count of running actors; it gives its address to `spawn` and `join`, which use it under `lx_actors_lock`. Channel fields are used under the lock of the channel. An actor gets a copy of its arguments, and only scalars and channels may cross (`LDX-0018`). No other global is written. ThreadSanitizer found one race in the C runtime: the trace switch `cached` was a plain `int`; it is atomic now. | `tests/o1_actor_threads.rs` under ThreadSanitizer: actors that start actors, full and empty channels, a name that runs twice. Control: two threads and no lock. | REPAIR — #314 |
| B11 | Stack memory | `calls.rs` · `emit_hir_call` (sret and array return buffers); `functions.rs` (`param_struct_addr`, `sret_ret`); `statements.rs` · `emit_hir_stmt` (`Let`) | No address is used after its function returns | A returned struct, array or `Option` is written into a buffer of the caller (sret). Entry-block `alloca`s live as long as the function; a `Let` in a loop is an entry-block `alloca` (no stack growth). A view cannot leave its call: it is no local (`LDX-0224`), no field (`LDX-0225`), no result (`LDX-0229`), no type argument (`LDX-0230`), and a part is only an argument (`LDX-0237`). | `tests/o1_addresses.rs::a_returned_value_lives_in_the_caller` under AddressSanitizer with stack use after return, and after O2; `a_view_cannot_outlive_its_call_or_share_a_written_place`. Control: `DEAD_ADDRESS`. Arguments of an actor belong to B10. | KEEP |
| B12 | Endless loops | `control_flow.rs` · `emit_hir_while`; all `src/codegen` | Loops may not finish (no `mustprogress`) | No `mustprogress` or `willreturn` (0 sites). | `tests/opt_o1_llvm_promises.rs::probe_b12_real_endless_loop_is_time_bounded` compiles a real `while true` loop with visible output and kills it only after the time bound; the former finite probe is `p11_finite_volatile_free`. | KEEP — time-boxed endless-loop evidence |

### New classes found by this search

| ID | Class | File · function | LLVM assumes | Reason / enforcing check | Evidence / test | Result |
|---|---|---|---|---|---|---|
| B13 | Data layout vs `LayoutEngine` | `os/target.rs` · `llvm23_contract::X86_64_DATA_LAYOUT`; `types/layout.rs`; `types.rs` · `field_ptr` | LLVM's struct layout equals `LayoutEngine`'s | Untagged structs use the layout of LLVM through the seven `build_struct_gep` sites (A1a); tagged values use the byte offsets of `LayoutEngine`, which also measures the structs inside them. Both give the same sizes, offsets and alignments under `X86_64_DATA_LAYOUT`, and `tests/llvm23_target_contract.rs` keeps that text equal to the one of the target machine. | `tests/o1_layouts.rs::layout_engine_and_llvm_agree_on_every_struct`: 324 structs of mixed widths, texts, arrays, nested structs and `Option`. Control: one wrong offset in each struct is found. | KEEP |
| B18 | Calls through `FN` values | `calls.rs` · `build_indirect_call` | The indirect callee type equals the value's declared function type | An `extern` function is no value, so both sides use `llvm_function_type` of the same signature: the one ABI of a declaration and of an indirect call. | `tests/o1_limits.rs::a_call_through_a_function_value_keeps_its_types`: narrow, unsigned, BOOL, enum, F32 and struct, as built and after O2. | KEEP |
| B19 | Global strings and dynamic array allocas | `expressions.rs`, `text.rs`, `target/linux_x86_64.rs` · `build_global_string_ptr`; `text.rs` · `build_array_alloca` | Global string storage is immutable where required; dynamic alloca has valid size/lifetime | Global strings are passed to reads only (A16, A17). The one dynamic `alloca` is the line buffer of `print` for a view; its size is the length plus 1, and the stack is restored in the same block after the write. | `tests/o1_limits.rs::text_literals_are_read_only_and_print_gives_its_buffer_back`: 5000 printed views of 4096 bytes need more stack than there is if one buffer stays; no store goes to a constant. | KEEP |
| B20 | Phi/select values that may be undefined | `aggregates.rs`, `expressions.rs`, `io.rs`, `numerics.rs`, `text.rs` · `build_phi` / `build_select` | Every incoming/selected value is defined on the executed path | Both operands of a `select` are computed before it, so neither may be undefined: shift counts and divisors are made safe first (B1, B2), and no operand is loaded from unwritten memory (B5). Each `phi` takes constants or values of the block that it comes from. | `tests/o1_calls_and_values.rs::every_phi_and_select_has_defined_values`: the program must reach each name that `src/codegen` writes, as built, after O2 and under MemorySanitizer. `io.rs` is left out there, as in B5; its `select`s take constants, offsets, lengths and error codes. Control: a `phi` with an unwritten value is reported. | KEEP |
| B21 | Target facts given to the passes | `codegen.rs` · `compile_validated`; `os/target.rs` · `set_module_target_facts` | The triple and data layout of the module are those of the machine that emits it | Hosted native and freestanding: both are read from the emitting target machine and set on the clone, directly before `default<O2>`. The clone is verified again after the passes. Without them LLVM uses a default layout, which breaks B13. The original module gets no triple, so `--emit-ir` prints what it printed before. | Source site: `guard_live_tree_matches_manifest`, class `target_facts`; setter pinned by `tests/llvm23_target_contract.rs::target_contract_routes_layout_to_layout_engine`. `tests/opt_o2_native.rs::mixed_widths_keep_their_places`: structs, payloads, arrays and results, with and without the passes. No program was found that fails without the facts, so `the_passes_run_after_the_target_facts` reads their place from the source. | KEEP — facts come from the machine |
| B14 | Float semantics | `numerics.rs` | No fast-math: `fadd`, `fmul` are strict | None emitted (0 sites). | `guard_live_tree_matches_manifest`, class `zero_sites` (`fast_math`); NaN and the infinities in `tests/o1_limits.rs::arithmetic_at_the_limits` after O2. | KEEP |
| B15 | Freestanding and wasm objects | `codegen/target/freestanding.rs`, `wasm.rs` | Objects stay byte-identical | `llvm.trap` ends the program on both targets; a failure that has no action on wasm is a build error. No builder promise depends on the bytes of the object. | The tests of row A8 and the boot gate (`make boot-evidence`). The object bytes changed only with repairs of this card, which MOD-01 records. | KEEP |
| B16 | Printed IR is post-backend | `codegen.rs` · `compile_to_object` | The printed `.ll` is what the builder built | It is not. The backend runs first at `Aggressive` on the module that had no passes; `print_to_file` runs after (section 3). In a native build the object comes from a clone that had `default<O2>` (B21). | The O2 runs use the printed module: what they prove is true of the program that is built today, and the source scan of section 8 covers what the builder writes. | KEEP — documented order |
| B17 | Toolchain drift | pinned LLVM vs `/usr/lib/llvm-23` vs `/usr/bin` | The same `opt`, `llc`, `clang` everywhere | Pinned 23.1.7 in `~/.local/logicodex-llvm-pinned` (from `toolchain/llvm.lock.json`); `/usr/lib/llvm-23` is 23.1.6; `opt` on `PATH` is 18.1.3. A harness must use `LLVM_SYS_231_PREFIX` only and fail if missing. | `pinned_tools_are_required`: the tools come from `LLVM_SYS_231_PREFIX` only, and a missing or other version fails. | KEEP — process rule |

## 7. `opt -passes='verify,lint'` findings

Run on the 12 probe `.ll` files only. Examples and corpus are **not** yet covered. Each finding is listed.

| Probe | Finding | Explanation | Result |
|---|---|---|---|
| p01_div_min (2), p03_shifts (2) | `Pessimization: Static alloca outside of entry block` for `%local_6`, `%local_7` (`p01`) and `%local_4`, `%local_5` (`p03`), all `alloca i8` | In `statements.rs` · `emit_hir_stmt` (`Let`) a local outside a loop gets `build_alloca` in the current block; inside a loop or for a `?` temp it goes to the entry block. It is an optimizer pessimization, not a promise class in this table. No change proposed here. | KEEP — documented non-promise finding |
| all other 8 probes | none | `verify` and `lint` returned rc=0 | — |

## 8. Guard manifest design

The guard test (`tests/opt_o1_llvm_promises.rs`) parses one fenced block of this file
and compares it to a scan of the source tree. It fails both ways: a new site with no entry, and an entry
with no site. The block below is filled from section 5. Format: `class | file | count | row-ids`.

```text
# llvm-promises guard manifest v1 (counts from the measured build 6ff8c97d074d0328c8313a4e3e6f5b3e56840d82)
inbounds      | aggregates.rs                | 8 | A1,A2,A3
inbounds      | types.rs                     | 1 | A6
inbounds      | text.rs                      | 1 | A5
inbounds      | expressions.rs               | 1 | A7
unreachable   | control_flow.rs              | 2 | A10,A11
unreachable   | aggregates.rs                | 2 | A2,A8
unreachable   | text.rs                      | 2 | A8
unreachable   | failure.rs                   | 1 | A9
unreachable   | numerics.rs                  | 1 | A8
unreachable   | functions.rs                 | 1 | A11
attr_create   | failure.rs                   | 1 | A12
attr_create   | functions.rs                 | 1 | A13
attr_create   | abi.rs                      | 1 | A13a
attr_add      | failure.rs                   | 1 | A12
attr_add      | functions.rs                 | 1 | A13
attr_add      | abi.rs                      | 1 | A13a
attr_add      | codegen.rs                  | 3 | A13b,A13c
attr_create   | codegen.rs                  | 1 | A13c
const_global  | text.rs                      | 1 | A16
const_global  | aggregates.rs                | 1 | A15
add_global    | text.rs                      | 1 | A16
add_global    | aggregates.rs                | 1 | A15
add_global    | expressions.rs               | 1 | A17a
volatile      | memory.rs                    | 2 | A18
inline_asm    | target/linux_x86_64.rs       | 5 | A19,A19a
int_to_ptr    | aggregates.rs                | 5 | B8
int_to_ptr    | statements.rs                | 2 | B8
int_to_ptr    | text.rs                      | 2 | B8
int_to_ptr    | io.rs                        | 1 | B8
int_to_ptr    | calls.rs                     | 1 | B8
int_to_ptr    | context.rs                   | 1 | B7,B8
int_to_ptr    | expressions.rs               | 1 | B8
ptr_to_int    | io.rs                        | 9 | B8
ptr_to_int    | aggregates.rs                | 6 | B8
ptr_to_int    | statements.rs                | 4 | B8
ptr_to_int    | calls.rs                     | 2 | B8
ptr_to_int    | text.rs                      | 2 | B8
ptr_to_int    | functions.rs                 | 3 | B8
ptr_to_int    | expressions.rs               | 3 | B8
ptr_to_int    | target/linux_x86_64.rs       | 2 | A19,B8
div           | numerics.rs                  | 2 | B1
div           | text.rs                      | 1 | B1
rem           | numerics.rs                  | 2 | B1
rem           | text.rs                      | 1 | B1
shift         | numerics.rs                  | 2 | B2
shift         | io.rs                        | 1 | B2
float_to_int  | numerics.rs                  | 2 | B3
nobuiltin     | functions.rs                 | 1 | A13
struct_gep    | aggregates.rs                | 4 | A1a,B13
struct_gep    | text.rs                      | 2 | A1a,B13
struct_gep    | types.rs                     | 1 | A1a,B13
set_alignment | memory.rs                   | 2 | B7
target_facts  | codegen.rs                   | 1 | B21
zero_sites    | (all files)                  | 0 | A20,B4,B6,B12,B14
```

Notes on the manifest:

- `div` / `rem` counts are signed plus unsigned per file (`numerics.rs`: one signed and one unsigned each).
- `target_facts` counts the call that sets the machine facts on the optimization clone.
- `zero_sites` lists the tokens of the last row of section 5. The guard asserts each stays 0 until a row exists.
- An emitted-IR guard is separate: count `inbounds`, `unreachable`, `nsw`, `nuw`, `exact`, `align`,
  `volatile`, `asm sideeffect`, `constant`, and attribute groups over the examples and the corpus, and fail on any
  kind or attribute that has no row. `nsw`, `nuw` and `align` in the printed `.ll` are layer 2 (A20a, B16) and are allowed
  by name; their absence of a builder site is the source-side assertion.
- Red and green of the guard are shown with the test commit, not here.

## 9. Summary of this checkpoint

- Rows: Part A 27 (A1..A20 plus A1a, A12a, A13a, A17a, A18a, A19a, A20a), Part B 12 (B1..B12), new classes 9 (B13..B21).
- Measured on the unmodified build: 12 of 12 probes matched the source-defined exit code; no wrong result, no memory error, so no stop condition of work order section 8 was met. The O1 hardware repair was then authorized by the Owner and merged as PR #309 before this rebase.
