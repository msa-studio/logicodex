# Logicodex Stage B — PR-28 Owner Amendment (A28-2): PR-28b IO-8, IO-9, EXIT-1, integration, F-ENTRY-001

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as the first commit on the PR-28b branch.
**Authority:** R2 §5 PR-28 card; AUD2-03/04 (A19-2); OD-1.1; A25-1 Q25-3; Start Package §5.3 (F-ENTRY-001 text). Base: `origin/main` after PR-28a merges.

## 1. IO-8: `stdin_read_line` over-long line

When the line does not fit in `buf`, the result is `Err(TooLarge)` with `buf` empty (unchanged), **and** the rest of that line, up to and including the newline (or EOF), is read and discarded. The next call starts at the following line.

- Amend `docs/architecture/rfc-stage-b-io.md` IO-4 with this sentence, citing A28-2.
- Tests (Linux x86_64): an over-long line followed by a normal line must give `TooLarge` and then the normal line; an over-long last line without a newline must give `TooLarge` and then `EndOfInput`.

## 2. IO-9: `file_read_at`

**Signature:** `file_read_at(path: STR[P], offset: I64, UBAH buf: STR[N]) -> Result<I64, IoError>`.

- **Malay primary name:** `fail_baca_pada`, in `dict/core_map.json`, following the `fail_baca_teks` pattern.
- **Grant, targets and parameter modes:** the same as `file_read_text` (`storage.read`; hosted Linux only; class-U target rejection elsewhere through the existing I/O gate).
- **Lowering:** `open` + `pread64` + `close`, inline, in the same style as `file_read_text`. No new runtime file and no heap.

**Semantics** (closed list):

| Case | Result | `buf` |
|---|---|---|
| bytes available at `offset` | `Ok(n)`: `n` ≥ 1 is the number of bytes copied, ending at the **last complete UTF-8 scalar** that fits in `N`. The caller advances `offset` by `n` | the decoded text |
| `offset` at or past EOF | `Ok(0)` | empty |
| `offset` < 0 | `Err(Other)` | empty |
| an invalid UTF-8 sequence inside the bytes read, or a scalar cut off by **EOF** | `Err(InvalidUtf8)` | empty |
| bytes available but no complete scalar fits in `N` | `Err(TooLarge)` | empty |
| open or read failure | the existing `errno` → `IoError` mapping used by `file_read_text` | empty |

A scalar cut off by the **buffer end** (not EOF) is not an error: stop before it.

**Tests:**

- a 3-byte scalar placed across the buffer boundary;
- offset 0, the middle, EOF and beyond EOF;
- a negative offset;
- invalid UTF-8 in the middle;
- a scalar truncated at EOF;
- `N` smaller than a 4-byte scalar;
- missing file;
- no grant;
- `--target wasm` and `--target freestanding` rejection (class U);
- streaming a file of more than 3 × `N` bytes and checking the bytes reassemble exactly.

Update the `lib/core/io_error.ldx` doc-comment list of intrinsics.

## 3. EXIT-1 completion

- `examples/stage_b_exit_proof.ldx` and the `_ms` twin **stream** the file through `file_read_at` with a fixed buffer. A file larger than one buffer (the existing 5000-byte input, and a new input of at least 3 × the buffer) must **succeed**, with correct line, word and byte counts and the uppercase first line.
- A word or line split across a chunk boundary must be counted correctly. Add a fixture that places a boundary inside a word and inside a multi-byte scalar.
- **Error cases kept:** missing file; invalid UTF-8 (now from `file_read_at`); a **too-large path** on stdin, which exercises IO-8 and replaces the old whole-file `TooLarge` case.
- Goldens are updated for the new cases. English/Malay IR identity and runtime identity are kept.

## 4. Integration suite

`tests/stage_b_integration.rs`, with at least **12** programs, each combining at least **2** areas. Required coverage across the suite:

- generics with `Option`/`Result`;
- text intrinsics with fixed arrays;
- structs with `STR[N]` fields and Copy arrays by value;
- numeric widths, casts and F64;
- `I64` channels (`--profile actor`);
- file I/O through `file_read_at`, with error paths;
- `stdin_read_line` (IO-8);
- `std.path`;
- a runtime failure (exit 70, D1 record);
- one program under `logicodex test`;
- one program compiled for `--target freestanding` and one for `--target wasm` (`--emit-ir`; their accepted subset).

At least **4** programs use Malay spelling. Each has golden stdout and an exit code.

**B-Q1:** add these programs to the `tests/b_q1_check_implies_compile.rs` corpus walk (A25-1). Update the expected class counts and list them in the PR body.

## 5. F-ENTRY-001 and OD-1.1

- `cli.compile_no_entry_point` (class U, no params). It is checked before `link_executable` only for the native target when `--object-only` is not given and `lowered_defines_main` is false. Use the English and Malay text in Start Package §5.3, plus a catalog, registry, span and Malay-review entry.
- Tests:
  - all 8 A25-4 LIBRARY-UNIT items compiled natively without `--object-only` get this key, and the linker is **not** invoked;
  - with `--object-only`, they still succeed.
- B-Q1 A25-4 const set: add `cli.compile_no_entry_point` **only** for LIBRARY-UNIT native compiles **without** `--object-only`. The B-Q1 test keeps using `--object-only` for LIBRARY-UNIT, so its counts do not change.
- **`hello_native.ldx` (OD-1.1):** rewrite it with Malay top-level statements so that it builds a native executable. If top-level code can produce exit code 42 with existing language features, keep the README's exit-42 claim. Otherwise make it print `42` and correct the README to say so. **No new language feature.**

## 6. File scope

- **Allowed:**
  - `src/codegen.rs` (IO-8, IO-9 lowering);
  - `src/semantic_gate.rs` (IO-9 capability, modes and target);
  - `src/hir.rs` (IO-9 intrinsic registration entries only);
  - `src/main.rs` (F-ENTRY-001 precondition only);
  - `dict/core_map.json` (`fail_baca_pada`);
  - `dict/messages.json` and `dict/lang/ms.json` (`cli.compile_no_entry_point`, plus any IO-9 key that is strictly needed; list each one);
  - `docs/governance/{stage-b-diagnostic-identities.json, nr2-message-classification.json, reviews/*}`;
  - `docs/architecture/rfc-stage-b-io.md` (IO-4 and IO-9 text);
  - `lib/core/io_error.ldx` (comment);
  - `examples/stage_b_exit_proof*.ldx`, `examples/poc/03-native/{hello_native.ldx, README.md}`;
  - `tests/**`; `CHANGELOG.md`; this record.
- **Protected:** the parser and lexer, `src/types.rs`, `src/layout.rs`, `src/semantic.rs`, `src/runtime/**`, `src/ffi*`, `fuzz/**`, `Cargo.*`, toolchain pins, and authority and roadmap documents.

## 7. Stop conditions

1. IO-9 needs a new `IoError` variant or a runtime file.
2. A chunk-boundary count error in EXIT-1 that cannot be fixed in the example itself.
3. Any integration program reveals a compiler defect. Report it with a reproducer; do not fix it here.
4. B-Q1 counts change in a way other than §4/§5 describes.
5. `hello_native` would need a new language feature.
