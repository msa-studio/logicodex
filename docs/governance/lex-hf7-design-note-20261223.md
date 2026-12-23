# LEX-HF-7 design note: struct and enum copies (DF-14)

**Date:** 2026-12-23. **Authority:** `OD-LEX-HF5-STORAGE-01` section 4. **Base:** `472125c`.
**Status:** proposal only. Nothing here is implemented or authorized.

## Cause and evidence

A struct or generic enum instance (lowered to a struct `{tag, payloads}`) is carried as an `i64` address. `let`, assignment, field store, element store and parameter passing store that address, not the value. Each constructor or struct-returning call site has one entry-block buffer, which every loop turn reuses.

`tests/lex_hf7_struct_copies.rs` has 15 tests, all RED on the base: each compiles, exits 0 and prints the wrong value. Two further manifestations, found by probe and not in the tests, contradict `A26b2-1` Q26B2-2 ("callee writes can never reach caller storage"):

- `f(xs)` with `xs: [P; 2]`: `f` writes through `let q: P = a[0]`, and the caller's `xs[0].x` changes (prints 9, not 1).
- `let ys: [P; 2] = xs`: a write through `ys[0]` changes `xs[0]` (prints 5, not 1).

## 1. Storage ownership and copy boundaries

**Rule:** every struct place owns its own bytes. A struct expression still evaluates to an `i64` address; every write into a place copies from that address.

| Place | Storage it owns |
|---|---|
| Local | An entry-block `alloca` of the struct type; the local slot holds its address and is never rebound |
| Struct field, enum payload | The struct inline in the outer struct |
| Array element | The struct inline in `[N x %T]` |
| `let` or `SINK` parameter | A callee `alloca`, filled on entry |
| `INOUT` parameter | None: it keeps using the caller's local |
| Constructor or call result | The existing per-site temporary, valid only until copied |

Bytes are copied at: `let`; assignment; field store; element store; array-literal element; constructor argument (including `Some`, `Ok`, `Err` and enum variants); parameter entry; `return` into the hidden buffer; call result into its destination; `match` payload binding; and whole-array copy.

A call result goes through the temporary first, never straight into a live destination, so `p = g(p)` cannot overlap. Allocas use `create_entry_alloca_typed`, so LEX-HF-6 still holds.

## 2. Array elements: address or struct

Today an array element holds an **address** (8 bytes). The proposal is that it holds **the struct**; reading `xs[i]` yields the slot address, as nested arrays already do. The alternative, per-element side storage with pointer elements, leaves array copies shallow unless each element is re-pointed, and is not recommended.

## 3. LayoutEngine and ABI

- **`LayoutEngine`:** no change expected. It already sizes a struct field as the inline struct. User structs do not get their offsets from it today: the HIR pre-pass records 8 bytes per field, and codegen uses LLVM struct types. Copies must therefore take shapes from the LLVM type, never from `total_size_bytes`.
- **Internal LLVM layout:** changes. Nested struct fields, enum payloads and array elements go from `i64` to the inline type.
- **Calling ABI:** no signature change proposed. A struct parameter is already an `i64` address, so the callee copies from it on entry. `INOUT` and hidden-pointer returns stay as they are.
- **Extern/FFI:** must not change. The `Color`, `Vector2` and `Rectangle` special cases and struct arguments to `extern` calls need their own tests.
- **Recursion:** a self-containing struct and a self-referential generic enum are both rejected today, so inline sizes are finite.
- **Unprobed:** structs sent through channels or passed to `SPAWN`. An actor must receive its copy at spawn time, not when it first runs.

## 4. Reuse of `A26b2-1` Q26B2-2

- Callee copy for `let` and `SINK`; the caller passes its own storage, read-only by contract.
- One recursive `emit_struct_copy` beside `emit_array_copy`: scalars by load/store, nested structs by recursion, arrays by `emit_array_copy`, inline text by an explicit loop.
- `emit_array_copy` must recurse for struct elements; a first-class aggregate load or store is forbidden.
- No `memcpy`, `memmove`, `memset` or `malloc`. Apply the Q26B2-4 IR and `nm -u` scans on native, freestanding and wasm.

## 5. Moved structs when the source storage is reused

A move copies the bytes into the destination's own storage, exactly like a copy. `semantic_gate` still marks the source `Moved`; only codegen changes. The next loop turn may overwrite the source buffer without affecting the destination. Inline `STR[N]` contents move with the struct.

## 6. Affected records, frozen items and programs

- **MOD-01:** successor baseline, expected in `ir` (and possibly `nm`) only. Candidates by source scan: `examples/04a_struct.ldx`, `examples/05_comprehensive.ldx`, `examples/freestanding/showcase.ldx`, `tests/fixtures/v2/struct_enum.ldx`, `stage_b_integration/p02`, `p03`, `p08`, and `lib/core/option.ldx`, `result.ldx`. The exact set comes from `verify`. Any changed `run`, `check`, `ast`, `hir` or `tokens` record is a stop.
- **Frozen items:** no new diagnostic code, runtime ID, catalog key, built-in, grant or HIR shape. NR-2 line sites in edited codegen files will need repoints. The performance base follows HF-7, as the decision requires.
- **Programs that depend on sharing:** none found among compilable corpus programs. `lib/core/sync.ldx` and `scheduler.ldx` write fields through `*mut` pointers and do not parse or lex today. Rust test suites were not measured against a changed compiler. A user program that relies on sharing will change output: a compatibility delta for `CHANGELOG.md`.

## Limits of the tests

- `Option<P>` and `Result<P, _>` fail with `UnknownType` ("Type `P` was not found"), as does a generic enum instantiated with a user struct. The `Option`/`Result` rows therefore use a nested `Option<I64>` payload, and the enum row uses `Maybe<I64>`. Lifting that restriction is not part of HF-7.
- A plain `enum` variant takes no payload (parse error), so the `M::A(i)` row uses a generic enum.
- A directly returned struct is already correct; the return test keeps one across loop turns.

## Recommendation: `q = 9` on a default parameter

D7 says a default parameter is "Read-only; cannot be assigned". The compiler accepts `q.x = 9`. **Change nothing in HF-7:** with callee copy the write stays local, and rejecting it would newly reject programs. Decide separately whether to enforce D7 with a rejection; D7 as written favours enforcing it. The default-parameter test prints only the caller's value, so it holds under either choice.

## Stop

Implementation requires a separate owner decision.
