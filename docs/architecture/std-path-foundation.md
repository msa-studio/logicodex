# P1-B4a std.path Lexical Foundation

Status: Active CPB foundation slice

## Decision

`std.path` starts as a pure lexical foundation module.

P1-B4a intentionally provides only String-to-I64 helpers that are already safe
under the current compiler and contract harness.

## Implemented API

The implemented CPB slice is:

- `is_empty_path_i64(path: String) -> I64`
- `not_empty_path_i64(path: String) -> I64`
- `same_emptiness_path_i64(left: String, right: String) -> I64`
- `select_by_empty_path_i64(path: String, when_empty: I64, when_nonempty: I64) -> I64`

These functions are wrappers around the proven `core.text` emptiness foundation.

### Stage B API

The Stage B (PR-18, PA-1..PA-3) lexical operations are written in Logicodex over
`STR[1024]`, the fixed path capacity. A result that does not fit `dst` fails
with runtime 1002. The signatures are recorded in `lib/std/path.std.toml`:

- `path_is_absolute(p: STR[1024]) -> Bool`
- `path_join(INOUT dst: STR[1024], a: STR[1024], b: STR[1024])`
- `path_normalize(INOUT dst: STR[1024], p: STR[1024])`
- `path_basename(INOUT dst: STR[1024], p: STR[1024])`
- `path_dirname(INOUT dst: STR[1024], p: STR[1024])`
- `path_extension(INOUT dst: STR[1024], p: STR[1024])`

## Non-claims

P1-B4a does not claim:

- filesystem access
- path existence checks
- current working directory access
- platform-specific path rules
- security boundary checks for file IO

Those belong to later `std.path` phases after stronger string operations and
file/IO policy are available.

## Security boundary (AUD2-05)

**Security note (AUD2-05).** `std.path` functions are purely lexical. They read only the bytes of the path text: they do not access the filesystem, do not resolve symbolic links, and do not check that a path exists. `path_normalize` resolves `.` and `..` as text, so its result can name a different file from the original when symbolic links are involved. These functions are **not a sandbox** and must not be used as a security or access-control check (for example, to keep a path inside a directory). Stage B I/O access control is the compile-time grant model (`--grant`, `[capabilities]`), which is also not a runtime sandbox.

## Contract policy

`std.path` is contract-backed through:

- `lib/std/path.ldx`
- `lib/std/path.std.toml`
- `tests/stdlib_std_path.rs`
- `tools/verify_stdlib_contracts.py`

The module is pure and requires no capabilities.
