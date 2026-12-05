# Logicodex Stage B — PR-26b-2 Owner Clarification (A26b2-1 draft)

**Date:** 2026-12-05
**Responds to:** `pr26b2-clarification-request-20261205.md` (Q26B2-1 … Q26B2-17)
**Verified base:** `origin/main = 6c97a4b80a57e34fd7ee19a4b37ac555415781ea` (PR-26b-1, #176), re-checked on GitHub at the time of writing
**Status:** DRAFT FOR OWNER SIGNATURE. When signed, commit as `docs/governance/stage-b-pr26b2-amendment-a26b2-1.md`. It must be the first commit on the branch.

Each answer is tagged:

- **[BOUND]**: already decided by a committed record (cited). Restated here, not changed.
- **[NEW]**: new owner decision made by this amendment.

---

## 0. Authority chain found in the repository

| Item | Source |
|---|---|
| LG-001 contract | A17-1 §6.1 (A26-1): callee gets its own copy, caller array unchanged, `src/codegen.rs` only, no `llvm.memcpy`, invert pin under SR-3; tests: callee mutation, nested array of `I8`, array of struct, text arrays still rejected |
| LG-002…LG-007 exit path | R2 §3 table (lines 145–151) and A19-2 §1.3 (LG-006 uses `IoGate.target`) |
| PR-26b-2 card | R2 §5 "PR-26b-2 — Lowering gaps, arrays, P0 evidence" |
| Verifier and path note | AUD2-05 (A19-2 table): document in `lib/std/path.std.toml` **and** RFC text |
| Scalar matrix | AUD2-07: rows `Bool, I8..U64, F32, F64`; columns return, parameter, call result, local, struct field, array element, `Option` payload, `Result` payload; cell = test name or `NOT_COVERED` + reason; PR-25 enforces |
| P0 pack | Master plan PR-26 card + AUD-1 §2.2 (F32/F64 arithmetic rows) |
| No-memcpy evidence precedent | A8-1 (`nm -u`), A12-2 §2 (explicit IR copy loop, never `llvm.memcpy`), `tests/f_txt_001_aggregate_text.rs::freestanding_object_has_no_undefined_symbols_and_no_memcpy` |
| Catalog freeze | `tests/diag_identity_freeze.rs::catalog_keys_at_freeze_are_never_removed_or_renamed`; `tests/nr3_language_catalog.rs::gaps_file_lists_every_r_key_with_an_owner` (every class-R key must be in the gaps file) |
| Size | `stage-b-size-exceptions-owner-approval.md` (blanket Stage B size exception) |

**Structural consequence the agent must handle (found in the tests):** the gaps file must become empty. Every class-R catalog key must be listed there, and no catalog key may be removed. So the nine `codegen.*` R keys cannot stay class R. They cannot be deleted either. Q26B2-7 resolves this with a `retired` class.

---

## Q26B2-1 — LG-001 array domain [BOUND + NEW]

**In scope (must compile and run):** fixed arrays `[T; N]` used as **parameter types and return types of user functions**, where the array's ownership class is **Copy**:

- `T` ∈ `Bool`, `I8..I64`, `U8..U64`, `F32`, `F64` [BOUND: the matrix types].
- `T` = a nested Copy fixed array, e.g. `[[I8; 4]; 3]` [BOUND: A17-1 "nested array of `I8`"].
- `T` = a Copy struct, i.e. one with no owned-text field at any depth [BOUND: A17-1 "array of struct"].
- Generic instances [NEW]: if `semantic_gate` already accepts a monomorphised instance whose `T` is a Copy fixed array (e.g. `id<T>(x: T) -> T` at `[I64; 3]`), it goes through the same path. One test is required. Do not change generic acceptance rules.

**Rejected in `semantic_gate`, class U [NEW]:**

- Arrays whose element is `STR[N]`, at any position. This is LG-003, and FUT-29 keeps the feature for Stage C.
- **Affine-element arrays** passed by value (`let`/`sink` parameter) or returned by value. This covers arrays of structs that contain `STR[N]`, `Option<STR[N]>`, and so on. New key `semantic_gate.affine_array_by_value_unsupported` (see Q26B2-7). `UBAH`/`INOUT` passing of such arrays stays as it is today.
- Array literals in any position other than the one codegen lowers today, i.e. the typed local initialiser. New key `semantic_gate.array_literal_position_unsupported`. The gate predicate must copy codegen's current accepting predicate exactly. Read the `let` lowering and do not widen it. Users write `let r: [I64; 3] = [...]; return r;`.

**Not in LG-001 (no new lowering):** arrays as struct fields and as `Option`/`Result` payloads. The agent probes each form with `check` + `compile --emit-ir`:

- if both pass → no action;
- if check passes and compile fails → reject it in the gate (class U, `semantic_gate.array_aggregate_position_unsupported`, code `UnsupportedConstruct`) and list the probe in the PR body.

**Adding a new entry to the gaps file is not permitted.** The file must be empty when this PR merges.

**Zero-length arrays [NEW]:** no new type rule (`src/types.rs` and layout are protected). Probe `[I64; 0]`:

- if `check` rejects it → nothing to do;
- if `check` accepts it → it is in LG-001 scope (a zero-iteration copy loop) and gets one native test.

## Q26B2-2 — Parameter/return ABI [BOUND + NEW]

| Point | Decision |
|---|---|
| Copy owner | **Callee copy** [BOUND: A17-1, R2 "callee copy"]. The caller passes a pointer to its own storage, which is read-only by contract. In its entry block, the callee allocates `[N x T]` and copies into it. All later reads and writes use the callee's alloca. |
| Caller isolation | Callee writes can never reach caller storage [BOUND]. |
| Return | **Hidden destination pointer** as the first LLVM parameter [NEW]. The caller allocates the destination (the receiving local, or a temporary) and the LLVM function returns `void`. The callee copies the result into the destination with the explicit loop. Do **not** use the LLVM `sret` attribute. |
| Copy mechanism | Explicit IR loop only, either byte-wise or element-wise (recursive for nested arrays). **Forbidden:** `llvm.memcpy`/`memmove`/`memset`; whole-array first-class `load`/`store` of `[N x T]`; `[N x T]` as an LLVM by-value argument or return type. Backends lower large aggregate moves to `memcpy` libcalls, which is why these are forbidden [NEW]. |
| Byte size | If copying bytes, take the size from the same source codegen already uses for the alloca. `src/layout.rs` is not changed. |
| Targets | Hosted Linux x86_64, freestanding x86_64 and wasm, all identical. LG-001 is target-independent; bounds failures inside the callee follow LG-006. |
| FUT-09 | Unchanged. The pointer is transport only, and the by-value semantics (a copy) remain. Skipping the copy is the Stage C optimisation. |
| Zero-length | See Q26B2-1. |

## Q26B2-3 — Ownership and passing modes [BOUND + NEW]

| Mode | Copy arrays | Affine-element arrays |
|---|---|---|
| `let` (default) | Callee copy ABI (above). Mutability inside the callee follows the **existing** D7 gate rules unchanged. PR-26b-2 does not change any passing-mode rule. | Rejected (`affine_array_by_value_unsupported`) |
| `UBAH`/`INOUT` | Unchanged. Pointer to caller storage; `pin_inout_array_parameter_mutates_caller_storage` must still pass | Unchanged |
| `AMBIL`/`SINK` | Same callee-copy ABI. The caller's array stays usable (Copy) | Rejected |
| Return by value | Hidden destination pointer | Rejected |

Required A17-1 test "callee mutation does not affect caller": write it with an `AMBIL` parameter, since a sink parameter is owned by the callee. It may also use `let`, but only if the current gate already accepts writes to a Copy `let` array parameter. Do not change the gate to make that possible.

## Q26B2-4 — "No `llvm.memcpy`" evidence [NEW, follows the A8-1/A12-2 precedent]

New file `tests/lg001_array_by_value.rs`. All of the following are required:

1. **Hosted Linux x86_64, run:** native compile and execute. Exit code or stdout must prove: (a) the callee mutates its copy and the caller's value is unchanged; (b) the return value is correct; (c) the nested `[[I8; 4]; 3]` case; (d) array of Copy struct; (e) `[F64; N]` bit pattern preserved; (f) a **large** array (`[I64; 64]` and `[I8; 300]`) that would trigger backend aggregate lowering.
2. **IR scan, per target** (native, `--target freestanding`, `--target wasm`, each with `compile --emit-ir`): the `.ll` text contains none of `memcpy`, `memmove`, `memset`, `malloc`.
3. **Object symbol scan:**
   - freestanding object: `nm -u` output is **empty** (the existing precedent);
   - hosted object (`--object-only`): `nm -u` gains **no** `memcpy`/`memmove`/`memset` compared with the same program without array parameters.
4. **wasm:** compile succeeds and passes the IR scan. Execution is not required.
5. Every probe is run against the large-array program as well as the small one.

The command is `cargo test --test lg001_array_by_value`. The expected values are hard-coded in the test. Record the per-target pass result in the PR body.

**SR-3:** invert `tests/p1b3_array_codegen_barrier.rs::p1b3b_array_param_and_return_remain_codegen_barriers` and `tests/core_array_stage1.rs::pin_by_value_array_parameter_is_still_a_codegen_barrier` with the `DEFECT-PIN-INVERTED` marker. Do not delete them.

## Q26B2-5 — LG mapping [NEW]

| Gap | Current codegen site | Gate location (`src/semantic_gate.rs`) | New key | `DiagnosticCode` |
|---|---|---|---|---|
| LG-001 | `emit_hir_expr` `ArrayLiteral` arm; call parameter type mismatch | Implemented in codegen. Gate adds only the two LG-001-adjacent rejections in `check_expression` / `check_item` | `semantic_gate.array_literal_position_unsupported`, `semantic_gate.affine_array_by_value_unsupported` | `UnsupportedConstruct` (new) |
| LG-002 | `emit_hir_expr` `HirExprKind::Global` arm | `check_expression`: any `HirExprKind::Global(id)` with `id != u32::MAX`. The `u32::MAX` case already has `hir.name_not_found` | `semantic_gate.declaration_used_as_value` | `UnsupportedConstruct` |
| LG-003 | `hir_type_to_llvm` `TypeKind::Array` arm | At every declaration site that writes the type (param, return, `let`, struct field, extern), reported with the real span. A backstop scan over interned types, as in `check_owned_text_declarations`, is allowed | `semantic_gate.text_array_element_unsupported` | `UnsupportedConstruct` |
| LG-004 | `emit_hir_struct_constructor` `"Color"` arm | (a) `check_struct_declaration`: a user struct named `Color`, `Vector2` or `Rectangle` (the `ffi::raylib::is_struct_constructor` names) is rejected. (b) A call to the Raylib `Color` constructor with 4 arguments must have integer literals in `0..=255`, exactly mirroring the codegen predicate | `semantic_gate.struct_name_reserved`, `semantic_gate.color_constructor_literal_only` | (a) `DuplicateDefinition`; (b) `UnsupportedConstruct` |
| LG-005 | `emit_print_text` | Builtin `print` call with any argument of type `STR[N]`, when target ∉ {`HostedLinuxX86_64`, `Unspecified`} | `semantic_gate.print_owned_text_unavailable_on_target` | `IoUnavailableOnTarget` (existing) |
| LG-006 | `runtime_failure_action` (both arms) | New `check_target_runtime_failure`, called from `check_index_expression`, the index-assignment path and `check_text_intrinsic` | `semantic_gate.dynamic_index_unavailable_on_target`, `semantic_gate.text_operation_unavailable_on_target` | `RuntimeFailureUnavailableOnTarget` (new) |
| LG-007 | `type_id_to_llvm` via `declare_extern_func` | Extend the extern loop in `check_owned_text_declarations`, rejecting at **declaration**, because codegen declares every extern whether it is called or not | `semantic_gate.extern_signature_type_unsupported` | `FfiBoundaryViolation` (existing, same as `extern_owned_text_type`) |

Why the LG-004 decision is broader than the probe: a user `struct Color` built with **literal** arguments also takes the Raylib packed-`u32` path today. That is a silent miscompile, not just a rejection. Reserving the three names closes it **without touching `src/ffi/**`**, and no example, test or library declares those names. The constructor-literal rule covers the remaining reachable form: Raylib `Color` with a non-literal argument.

LG-007 is done in `semantic_gate`, **not** in `src/ffi/**`. R2's "FFI type validation" wording is satisfied by the same pattern as `extern_owned_text_type`. `TypeInspector::validate_ffi_type` stays FutureReserved and unwired.

**Two new identities** (`UnsupportedConstruct`, `RuntimeFailureUnavailableOnTarget`). Each needs, in the same PR: a `src/span.rs` enum entry; a `stage-b-diagnostic-identities.json` `identities[]` entry (trigger `source`); a `tests/diag_identity_freeze.rs` test `source_unsupported_construct` / `source_runtime_failure_unavailable_on_target`; and an `exhaustive_guard` update. No other new codes.

## Q26B2-6 — Rejection boundary [NEW]

1. The gate rejects **every source form that can reach the codegen error**, not only the pinned probes. The predicate must be the exact image of codegen's accepting predicate. Over-rejection is allowed only where it is stated in this amendment, e.g. a non-literal index on an unsupported target.
2. After the change, each of the nine sites is reachable only from HIR that did not pass the gate (direct library callers, malformed HIR). Each becomes **class I**: `anyhow!` text, key `ice`, and the anchor updated in `nr2-message-classification.json`. That includes the `compile_v130_lowered_with_gate` revalidation wrapper (`codegen.semantic_gate_rejected_lowered_input`). Tests that pin its Malay half are updated; the English header text stays the same.
3. Proof that the sites are not user-reachable, all required:
   - each gap's probe now fails at `check` (or at `compile --target X` in the gate, before codegen) with the new key;
   - the full existing suite is green;
   - one test per LG id asserts the **gate** key, not the codegen text.
4. Stop condition: if any previously accepted, previously compiling program is newly rejected (other than the over-rejections listed here), stop and report.

## Q26B2-7 — Catalog policy [NEW]

**Old `codegen.*` keys:** retained, never removed or renamed (freeze), but **retired**:

- Add `MessageClass::Retired`, written `"class": "retired"` in `dict/messages.json`. Their English and Malay texts stay byte-identical.
- Update `tests/nr3_language_catalog.rs`: allow `retired`; rewrite `class_r_renders_bilingual_and_is_listed_in_the_gaps_file` as a retired-key test; the gaps-file test still requires every **R** key to be listed, and there are now zero R keys.
- New NR-3 rule: no production string literal may equal a retired key.
- Add `retired_catalog_keys[]` to `stage-b-diagnostic-identities.json` with `{key, superseded_by, retired_by: "PR-26b-2", reason}`:

| Retired key | `superseded_by` |
|---|---|
| `codegen.array_literal_not_local_initializer` | `semantic_gate.array_literal_position_unsupported` |
| `codegen.semantic_gate_rejected_lowered_input` | `null` (defensive revalidation is class I) |
| `codegen.global_symbol_unsupported` | `semantic_gate.declaration_used_as_value` |
| `codegen.text_array_element_unsupported` | `semantic_gate.text_array_element_unsupported` |
| `codegen.color_constructor_literal_only` | `semantic_gate.color_constructor_literal_only` |
| `codegen.print_owned_text_needs_hosted_target` | `semantic_gate.print_owned_text_unavailable_on_target` |
| `codegen.failure_action_unsupported_wasm` | `semantic_gate.dynamic_index_unavailable_on_target` / `semantic_gate.text_operation_unavailable_on_target` |
| `codegen.failure_action_unsupported_hosted_target` | same as above |
| `codegen.callable_signature_type_unsupported` | `semantic_gate.extern_signature_type_unsupported` |

**New keys (all class U).** The `target` values are the existing `TargetClass::label()` strings, as in `io_unavailable_on_target`.

| Key | Params | English (`dict/messages.json`) | Malay (`dict/lang/ms.json`) |
|---|---|---|---|
| `semantic_gate.array_literal_position_unsupported` | — | `Error: An array literal is only supported as the initializer of a typed local fixed array in Stage B; bind it to a typed local first` | `Ralat: Literal tatasusunan hanya disokong sebagai penginisial tatasusunan tetap tempatan bertaip dalam Stage B; ikatkan kepada pemboleh ubah tempatan bertaip dahulu` |
| `semantic_gate.affine_array_by_value_unsupported` | `type` | `Error: Fixed array type {type} contains owned values and cannot be passed or returned by value in Stage B; pass it with UBAH/INOUT` | `Ralat: Jenis tatasusunan tetap {type} mengandungi nilai bermilik dan tidak boleh dihantar atau dipulangkan mengikut nilai dalam Stage B; hantar dengan UBAH/INOUT` |
| `semantic_gate.array_aggregate_position_unsupported` (only if a Q26B2-1 probe needs it) | `type` | `Error: Fixed array type {type} is not supported in this position in Stage B` | `Ralat: Jenis tatasusunan tetap {type} tidak disokong pada kedudukan ini dalam Stage B` |
| `semantic_gate.declaration_used_as_value` | `name` | `Error: `{name}` names a declaration, not a value, and cannot be used as a value in Stage B` | `Ralat: `{name}` menamakan pengisytiharan, bukan nilai, dan tidak boleh digunakan sebagai nilai dalam Stage B` |
| `semantic_gate.text_array_element_unsupported` | — | `Error: Arrays of owned text (STR[N]) are not supported in Stage B` | `Ralat: Tatasusunan teks bermilik (STR[N]) tidak disokong dalam Stage B` |
| `semantic_gate.struct_name_reserved` | `name` | `Error: Struct name `{name}` is reserved for a built-in Raylib type in Stage B; choose another name` | `Ralat: Nama struct `{name}` dikhaskan bagi jenis Raylib terbina dalam pada Stage B; gunakan nama lain` |
| `semantic_gate.color_constructor_literal_only` | — | `Error: Color(r, g, b, a) requires four integer literals in 0..=255 in Stage B` | `Ralat: Color(r, g, b, a) memerlukan empat literal integer dalam julat 0..=255 dalam Stage B` |
| `semantic_gate.print_owned_text_unavailable_on_target` | `target` | `Error: `print` of owned text (STR[N]) is unavailable on target class `{target}`; it exists only on hosted Linux x86_64` | `Ralat: `print` bagi teks bermilik (STR[N]) tidak tersedia pada kelas sasaran `{target}`; ia hanya tersedia pada Linux x86_64 berhos` |
| `semantic_gate.dynamic_index_unavailable_on_target` | `target` | `Error: Indexing an array with a non-literal index needs a runtime bounds check, whose failure action is not defined for target class `{target}`; only hosted Linux x86_64 and freestanding define it` | `Ralat: Pengindeksan tatasusunan dengan indeks bukan literal memerlukan semakan had masa larian, yang tindakan kegagalannya tidak ditakrifkan untuk kelas sasaran `{target}`; hanya Linux x86_64 berhos dan freestanding mentakrifkannya` |
| `semantic_gate.text_operation_unavailable_on_target` | `name`, `target` | `Error: Text intrinsic `{name}` needs a runtime failure action, which is not defined for target class `{target}`; only hosted Linux x86_64 and freestanding define it` | `Ralat: Intrinsik teks `{name}` memerlukan tindakan kegagalan masa larian, yang tidak ditakrifkan untuk kelas sasaran `{target}`; hanya Linux x86_64 berhos dan freestanding mentakrifkannya` |
| `semantic_gate.extern_signature_type_unsupported` | `name`, `type` | `Error: extern `{name}` uses type {type}, which the FFI boundary does not support in Stage B; extern signatures allow only Bool, integer, F32, F64 and pointer types` | `Ralat: extern `{name}` menggunakan jenis {type}, yang tidak disokong oleh sempadan FFI dalam Stage B; tandatangan extern hanya membenarkan jenis Bool, integer, F32, F64 dan penuding` |

Terminology follows the existing `semantic_gate` keys ("berhos", "bermilik", "tatasusunan tetap"). Every new key needs:

- a `tests/diag_span_coverage.rs` entry (real span);
- an `identities`/`catalog.keys` registry update, with `key_count` raised to match;
- a Malay review note in `docs/governance/reviews/` (the PR-26b-1 pattern).

## Q26B2-8 — LG-006 runtime-failure paths [NEW]

**The set is every `RuntimeFailure` member (IDs 1001–1005)**, expressed as the source operations that make codegen request a failure function:

| Operation | Failure(s) |
|---|---|
| Array index read **or write** whose index is **not an integer literal** | 1001 |
| `text_append`, `text_copy` (guard is always emitted) | 1002 |
| `text_append_i64` | 1002 |
| `text_byte_at` | 1003 |
| `text_push_byte` | 1005, 1002 |
| `text_slice` | 1003, 1004, 1002 |

Malay aliases resolve to the same intrinsic names before the gate sees them.

**Exemption:** an index that is a HIR integer literal (in bounds; out-of-bounds literals are already rejected) needs no guard on any target. Any other index expression, including constant-foldable ones like `1 + 0`, is rejected on unsupported targets. This over-rejection is accepted.

**Targets:**

| Target class | Result |
|---|---|
| `HostedLinuxX86_64` | Accept (syscall action) |
| `Freestanding` | **Accept, `llvm.trap` stays** [BOUND: D1] |
| `Wasm`, `HostedOther` | Reject (class U) |
| `Unspecified` (plain-HIR `IoGate::deny_all()`) | **No target-dependent lowering rejection** [NEW] |

Rationale for `Unspecified`: no codegen target exists there; the CLI never uses it; codegen always receives a concrete target, and its defensive class-I error remains the backstop. Pin this with one unit test. This does not change the `Unspecified` I/O rule, which stays fail-closed.

Rejections inside imported stdlib bodies (e.g. `std.path` on wasm) report at the stdlib span. That is expected; note it in the PR.

## Q26B2-9 — LG-007 "String" scope [NEW]

"`String`" in LG-007 means `PrimitiveType::String`, the unsized static `STR` view. Owned `STR[N]` is already rejected by `semantic_gate.extern_owned_text_type` and stays unchanged.

**Rule:** every extern parameter and return type must be one of `Bool`, `I8..I64`, `U8..U64`, `F32`, `F64`, `Pointer{..}` (any pointee), or `Unit`. This is exactly what `type_id_to_llvm` lowers. Everything else is rejected at the declaration: `String`, arrays, `Option`, `Result`, `Enum`, `Function`, `Never`, `Unknown`. Being an allowlist, it is recursive by construction.

Precedence when several rules match one extern:

1. `extern_owned_text_type`;
2. `extern_struct_by_value`;
3. `extern_signature_type_unsupported`.

Emit one diagnostic per extern.

## Q26B2-10 — Target-aware `check` [NEW]

**Yes.** Add `--target` to `logicodex check`, with the same value parser and default (`native`) as `compile`. In `v130_validate_file`, replace the hard-coded `CompilationTarget::Native` (main.rs ~1243) with the parsed target, so `io_gate_for` computes the class exactly as `compile` does.

- **Do not touch** `parse_and_analyze_for_target`. It is the retired legacy-analyzer path; leave the unused `target_name` as it is.
- **B-Q1, stated per target:** for every target `t`, `check --target t` accepting a program implies `compile --target t --emit-ir` accepts it.
- Default `check` = native, the same as today, so PR-25's native B-Q1 corpus test is unaffected.
- Tests: for LG-005 and LG-006, `check --target wasm` and `compile --target wasm` both reject, with the same key and code; `check` (native, on a Linux x86_64 host) accepts; `--target freestanding` accepts LG-006 operations.
- On a non-Linux host, native maps to `HostedOther`. Tests that depend on the host class use the existing `linux_x86_64()` guard.
- No rename of `IoGate`/`TargetClass` in this PR.

## Q26B2-11 — `expect_bool` output [NEW]

The TOML value is a boolean (`expect_bool = true`). The verifier does **not** print a Bool. PAPAR's Bool rendering is out of scope and not decided here, and existing tests deliberately avoid it. Generated program:

```
<imports>
function probe() -> I64 begin
    let n: I64 = 0;
<body, if present, indented>
    if <expr> begin
        n = 1;
    end
    return n;
end
PAPAR probe();
```

Canonical stdout tokens: `["1"]` for `true`, `["0"]` for `false`. Tokenised comparison, the same as `expect_i64`.

## Q26B2-12 — `expect_text` comparison [NEW]

Generated program:

```
<imports>
function probe() -> I64 begin
    let out: STR[<text_capacity>] = "";
<body, indented>
    PAPAR out;
    return 0;
end
PAPAR probe();
```

(This is the same shape as `tests/std_path_stage_b.rs::program`.)

**Comparison:** stdout bytes must be **exactly** `expect_text.encode("utf-8") + b"\n0\n"`, and stdout must decode as strict UTF-8 (`errors="strict"`). Mismatch or a decode failure raises `ContractError`.

**Empty text:** `expect_text = ""`, so the expected stdout is `b"\n0\n"`.

**Bounds:**

- `expect_text` must not contain `\n`, `\r` or `\0`;
- its UTF-8 byte length must be ≤ `text_capacity`;
- `stdout_limit_bytes` still applies.

## Q26B2-13 — Case schema [NEW]

Exactly **one** `expect_*` key per case. The key set must match the case kind exactly (the existing `assert_exact_keys` style).

| Kind | Required keys | Optional |
|---|---|---|
| i64 | `name`, `expr`, `expect_i64` | — (unchanged) |
| bool | `name`, `expr`, `expect_bool` | `body` |
| text | `name`, `body`, `text_capacity`, `expect_text` | — (no `expr`) |

**Validation errors (exact checks):**

- zero or more than one `expect_*` key: `case #i: exactly one of expect_i64/expect_bool/expect_text required`;
- `expect_i64` must be `int` and **not** `bool` (fixes the current loophole, because Python's `bool` is a subclass of `int`);
- `expect_bool` must be a `bool`;
- `expect_text` must be a `str`;
- `text_capacity` must be an `int`, not a `bool`, in `1..=4096`;
- `body` must be a non-empty `str`.

**Module reference:**

- `expr` must start with `<module>.` (unchanged);
- `body` must contain `<module>.`, except in `core.text`, where it may instead call one of the TX-10 intrinsics. Hard-code that set in the verifier.
- Import discovery scans `body` as well as `expr`.

**Back-fill minimum:**

- `path.std.toml`: `path_is_absolute` ≥ 3 bool cases; each of `path_join`, `path_normalize`, `path_basename`, `path_dirname`, `path_extension` ≥ 2 text cases, including one empty-result case, with `text_capacity = 1024`.
- `text.std.toml`: `text_eq` ≥ 2 bool cases; each of `text_copy`, `text_append`, `text_append_i64`, `text_slice`, `text_push_byte` ≥ 1 text case.
- Stay within `max_cases = 50`.
- Remove the "expect_i64 only / PR-26b scope" comment from `path.std.toml`.

## Q26B2-14 — Path security note [BOUND locations + NEW wording]

The note goes in all three locations below. AUD2-05 requires the TOML and the RFC text; the `.ldx` header is added because it is where the code is read.

1. `lib/std/path.std.toml`: a comment block next to the Stage B signatures.
2. `lib/std/path.ldx`: the header comment, using `//` (the forbidden-feature scan strips comments).
3. `docs/architecture/std-path-foundation.md`: a new section "Security boundary (AUD2-05)".

The note is **not** placed in `current-authority.md` or the roadmap, which are protected.

Exact wording, identical in all three:

> **Security note (AUD2-05).** `std.path` functions are purely lexical. They read only the bytes of the path text: they do not access the filesystem, do not resolve symbolic links, and do not check that a path exists. `path_normalize` resolves `.` and `..` as text, so its result can name a different file from the original when symbolic links are involved. These functions are **not a sandbox** and must not be used as a security or access-control check (for example, to keep a path inside a directory). Stage B I/O access control is the compile-time grant model (`--grant`, `[capabilities]`), which is also not a runtime sandbox.

## Q26B2-15 — Scalar boundary matrix [BOUND axes + NEW schema]

File: `docs/governance/stage-b-scalar-boundary-matrix.json`

```json
{
  "schema_version": 1,
  "record": "stage-b-scalar-boundary-matrix",
  "authority": "AUD2-07 (A19-2); A26b2-1 Q26B2-15",
  "types": ["Bool","I8","I16","I32","I64","U8","U16","U32","U64","F32","F64"],
  "boundaries": ["return","parameter","call_result","local","struct_field","array_element","option_payload","result_payload"],
  "cells": [
    {"type": "I8", "boundary": "return", "status": "COVERED", "test": "tests/f_bool_001_boundaries.rs::matrix_return"}
  ]
}
```

- Exactly 11 × 8 = **88 cells**, each `(type, boundary)` pair once.
- `status` is one of:
  - `COVERED`: the test round-trips a value through that boundary natively and asserts it;
  - `REJECTED`: the gate rejects the form with a structured diagnostic; `test` proves the rejection, which keeps B-Q1 consistent;
  - `NOT_COVERED`: requires `reason` (non-empty) and `"owner_approved": false`.
- `NOT_COVERED` is **permitted** in PR-26b-2, but the expected count is **0**. Existing coverage: the `f_bool_001_boundaries.rs` matrix tests cover 8 types × 8 boundaries, and the `bool_*` tests cover Bool. Add `I64` and `U64` to that harness's `TYPES`. PR-25 then fails on any `owner_approved: false`.
- Add `tests/scalar_boundary_matrix_record.rs`. It checks the 88-cell completeness and that every `test` names an existing `fn` in the named file. It does **not** fail on `NOT_COVERED`; that check is PR-25's.

## Q26B2-16 — P0 evidence row contract [BOUND scope + NEW contract]

Files: `docs/architecture/stage-b-p0-type-checking.md` and `tests/p0_type_checking.rs`.

**A row passes when all of these hold:**

| Field | Content |
|---|---|
| Row ID | `P0-NUM-nn`, `P0-FLT-nn`, `P0-STR-nn`, `P0-ARR-nn`, `P0-CAST-nn`, `P0-BND-nn` |
| Source | inline fixture in the test (no external fixture files) |
| Command / path | `check` (native), or `compile --target X --emit-ir`, or native run |
| Expected | `REJECT <DiagnosticCode> <catalog key>`, or `ACCEPT` + exit code/stdout, or `RUNTIME <id>` + exit 70 + emergency record |
| Test | `p0_<row_id_lowercase>` in `tests/p0_type_checking.rs` |

**Assertion method:** read `DiagnosticCode` and the catalog key through the library API (`Diagnostic::code`, `Diagnostic::template()`). No English or Malay prose matching. Each category also needs at least one CLI row to prove the user path.

No generated metadata and no hashes; the per-check CI table is PR-30. A meta-test parses the `.md` table and asserts a 1:1 mapping between row IDs and test functions.

**Minimum rows:**

- **NUM:** implicit integer conversion; integer literal out of range (`LiteralOutOfRange`); Bool arithmetic (`binary_operand_types`); integer/float mix.
- **FLT** (AUD-1 §2.2): F32 and F64 `+ - * /` ACCEPT with value; the six comparisons ACCEPT; mixed F32/F64 REJECT; float `%` REJECT (`float_operation_unsupported`); float literal out of range (`float_literal_out_of_range`).
- **STR:** literal exceeds capacity; capacity 0 and 4097 (`TextCapacityInvalid`); a text intrinsic given non-text; `STR[8]` → `STR[4]` mismatch; `STR[N]` at an extern (`FfiBoundaryViolation`).
- **ARR:** non-integer index; constant out-of-bounds index; literal element mismatch; index base not a local array; `[I64;3]` vs `[I64;4]` mismatch; array of `STR[N]` (LG-003); by-value array param/return **ACCEPT** (LG-001).
- **CAST:** at least one invalid cast (`InvalidCast`) and one valid cast ACCEPT, per `stage-b-numeric-decisions.md`.
- **BND:** dynamic out-of-bounds index at runtime, `RUNTIME 1001` (Linux x86_64 guard); dynamic index with `--target wasm` REJECT (LG-006); `print` of `STR[N]` with `--target wasm` REJECT (LG-005).

## Q26B2-17 — PR structure [NEW]

**Split authorized:**

- **PR-26b-2a:** LG-001; LG-002…LG-007 gate migration; the two new identities; retired-key policy; `check --target`; gaps file emptied (`"gaps": []`, schema and invariant text kept); SR-3 inversions; classification record updates. Entry gate: PR-26b-1 merged (MET).
- **PR-26b-2b:** verifier `expect_bool`/`expect_text` + back-fill; path security note; scalar boundary matrix; P0 pack. Entry gate: PR-26b-2a merged, because the P0 ARR/BND rows depend on it.

Downstream entry gates that say "PR-26b-2 merged" (PR-25, PR-27, PR-28) mean **both** merged. Both PRs use the blanket Stage B size exception and must make its required disclosures.

---

## Authorized file scope (both PRs together)

- **Allowed:** `src/codegen.rs`, `src/semantic_gate.rs`, `src/span.rs` (two codes only), `src/messages.rs` (`Retired` class only), `src/main.rs` (`check --target` only), `dict/messages.json`, `dict/lang/ms.json`, `docs/governance/{stage-b-known-lowering-gaps.json, stage-b-diagnostic-identities.json, nr2-message-classification.json, stage-b-scalar-boundary-matrix.json, stage-b-pr26b2-amendment-a26b2-1.md}`, `docs/governance/reviews/*`, `docs/architecture/{stage-b-p0-type-checking.md, std-path-foundation.md}`, `lib/std/path.{ldx,std.toml}` (comments and cases only), `lib/core/text.std.toml` (cases only), `tools/verify_stdlib_contracts.py`, `tests/**`, `CHANGELOG.md`.
- **Unchanged (protected):** `src/semantic.rs`, `src/hir.rs`, lexer, parser, `src/types.rs`, `src/layout.rs`, `src/ffi/**`, `fuzz/**`, `current-authority.md`, the master roadmap, frozen numeric decisions, and Raylib and runtime ABI behaviour.

## Stop conditions

1. LLVM emits `memcpy`/`memmove`/`memset` or a new undefined symbol and an explicit loop cannot avoid it.
2. LG-001 needs a change to `src/layout.rs`, `src/types.rs` or `src/hir.rs`.
3. A previously accepted, compiling program is newly rejected, other than the over-rejections stated in Q26B2-1/8.
4. Any gap cannot be closed without adding a new gaps-file entry.
5. A PAPAR or top-level script limitation prevents the verifier program shapes in Q26B2-11/12.
