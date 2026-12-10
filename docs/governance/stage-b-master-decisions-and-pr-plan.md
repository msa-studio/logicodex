# Logicodex Stage B — Master Decision Record and PR Plan to Stage B Closure

**Date:** 2026-12-02
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `7bb052e2f6d926e5d1b03ac79810c90741407c6e` (#150)
**Commit as:** `docs/governance/stage-b-master-decisions-and-pr-plan.md` (in PR-01)
**Replaces for agent use:** every earlier chat-delivered plan, including `stage-b-memory-consolidated-decisions-and-closure-plan.md`. Committed records on `main` stay authoritative for what they already decided.
**Status:** DECIDED. All decisions in sections 3–4 are final recommendations; they become `IN_FORCE` when the owner signs section 12 once and PR-01 commits this file. No per-decision vote is needed unless the owner amends a line.

---

## 0. Use by agents

1. Read sections 1–5 before any work.
2. Work only from the PR cards in section 7, in the order of section 6.
3. Apply the standing rules (section 9) to every PR.
4. Anything not covered here goes to the future register (section 10) through the PR body, and the agent stops.

---

## 1. Goal: what "Stage B closed" means

From `docs/architecture/master-roadmap.md` (Stage B — Usable Core):

- **Goal:** real command-line programs can be written in Logicodex.
- **Scope:** CPB-2L (`core.array` Stage 1, `core.text` Stage 2, `std.path`, `std.file`, `std.io` with `IoError`); numeric foundations (F32/F64, C-width integers, typed literals, explicit casts, conversion rules); minimal monomorphized generics (enums and functions; `Option<T>`, `Result<T, E>`; no traits); memory model implemented for string ownership, allocation policy, array bounds; diagnostic message catalog foundation (identity and structured fields separate from text; Malay and English mandatory); V1 fuzzing and V2 dictionary identity; text output from `PAPAR`; dictionary embedded in the binary; native test framework first slice; CPB-3 compiler API freeze at the end; P0 numeric/string/array type checking.
- **Exit proof:** a native `.ldx` CLI program that reads a file, processes text and prints correct text output.
- **Non-goals:** pointers and FFI beyond current behaviour, traits, heap collections, runtime profiles.

**Stage B is closed** when every predicate in section 8 holds and the owner signs the closure record (PR-30).

---

## 2. Current state at `7bb052e`

| Area | State |
|---|---|
| Memory model | M13 (MVS + Affine + passing modes) + M00 fixed-capacity storage implemented for Copy/Affine classification (#148), passing modes `UBAH`/`AMBIL` (#149), owned `STR[N]` with `text_len`/`text_append`/`text_eq` (#150); array bounds and failure policy (#135–#137) |
| Text | Literal `String` (pointer view, Copy) + owned `STR[N]`; RFC-B-TEXT is `DRAFT_DESIGN_PROPOSAL` |
| Array | Fixed local arrays, checked bounds (runtime ID 1001) |
| Generics | None. `Option<I64>`, `Result<I64, I64>` only |
| Numerics | Token `F64` exists; F64 RFC design approved, implementation not authorized; integer widths collapse to `i64` in codegen (F-REP-001) |
| `std.path` | Emptiness predicates only (`lib/std/path.ldx`) |
| `std.file` / `std.io` | Blocked by `docs/architecture/std-file-io-boundary.md` |
| `PAPAR` | Prints integer-like values; `STR[N]` printing rejected (A8-1) |
| Dictionary | Loaded at runtime from `--dict dict/core_map.json` (not embedded) |
| Diagnostics | `Diagnostic { code, severity, message_ms, message_en, span, notes }`; prose in code; RFC-B-DIAG `DRAFT_DESIGN_PROPOSAL`; `main.rs` recovers spans by parsing prose (F-DIAG-001) |
| V1 fuzzing / V2 identity / test framework / CPB-3 | Not present |
| Known defects | F-SYS-001 (`src/os/syscall.rs:22-23` wrong recv/send numbers); F-REP-001 |

---

## 3. Memory model decisions (complete register)

### 3.1 Already in force (committed)

| ID | Decision | Record |
|---|---|---|
| D1 | Failure policy (OD-RFP-1 = OD-MEM-4 = OD-TEXT-2): freestanding `llvm.trap`; hosted Linux x86_64: block SIGPIPE, one best-effort `write(2, "logicodex-rt:<id>\n")`, `exit_group(70)`; no unwinding; other hosted targets reject runtime-checked constructs at compile time | `stage-b-memory-owner-decisions-d1-d3.json` |
| D2 | Foundation fixes (layout target, checked layout arithmetic, array bounds static + dynamic, array length conversion); F-REP-001 audit | same |
| D3 | OD-MEM-5 budget B = 8 source files / 600 lines; q = max(files/8, lines/600); score input only | same |
| SEL | M13 core + M00 storage policy (owner direction) | `stage-b-memory-owner-selection-m13-m00.json` |
| D5 | Copy vs Affine; Affine = storage-owning types and aggregates containing them | `stage-b-memory-owner-decisions-d5-d9.json` |
| D6 | Keep affine engine (Owned / Moved / MaybeMoved) | same |
| D7 | Passing modes `let`, `INOUT`/`UBAH`, `SINK`/`AMBIL`/`CONSUME`; no reference types | same |
| D8 | Owned `STR[N]`/`TEKS[N]`/`STRING[N]`, N 1..4096, `{U32 len, bytes[N]}`; runtime ID 1002 | same; A8-1 |
| D9 | Regions deferred | same |
| A7-1/SR-1, A8-1/NR-1, A8-2/SR-2 | Scope amendments and standing rules | `stage-b-memory-d7-scope-amendment-a7-1.md`, `stage-b-memory-d8-amendment-a8-1.md`, `stage-b-memory-d8-amendment-a8-2.md` |

### 3.2 Decided now (committed by PR-01)

**D4 (record only).** The native research authorization (isolated M00/M13 experiments) is recorded as superseded by D6 and the M13 implementation PRs #143–#150.

**D10 — Formal OD-MEM-1 selection.** M13 core with M00 fixed-capacity inline storage is the Stage B memory model. RFC-B-MEM §11 CS-1..CS-3 are replaced for Stage B by evidence set E-SEL: host research #123–#131 (M14/M15 identical to M13 on the 11 shared scenarios and only add runtime mechanisms; M15 fails freestanding; M14 retirement exhausts slots), native implementation #135–#150, and the native measurement PR-27. CS-4 (all hard gates PASS, owner records selection) stays mandatory.
*Why:* a full ranking of candidates that need capabilities Stage B excludes has no decision value; recording the replacement keeps governance honest.

**D11 — Remaining RFC-B-MEM decisions.** OD-MEM-2: rubric not used for the Stage B selection, kept for Stage C–D extensions. OD-MEM-3: profile labels *freestanding*, *hosted core*, *opt-in runtime*; floor confirmed. OD-MEM-6: narrowing to M13 + M00; M14, M15, regions to section 10.

**D12 — Text operations (value semantics, in place).** See TX decisions in section 4.1; memory-relevant rules: no borrowed views; results written into an `UBAH dst: STR[N]`; every capacity overflow → 1002; every range or boundary violation → 1003/1004.

**D13 — Generic instances.** `ownership_class` is computed per monomorphized instance (`Option<STR[8]>` Affine, `Option<I64>` Copy). Generic definitions carry no ownership bounds. A generic body that copies `T` is rejected at the Affine instance with a diagnostic naming the instance and the generic.

**D14 — Actors and channels.** Affine values may not be sent on channels or captured by actors in Stage B (compile-time rejection). Channel payloads stay `I64`.

**D15 — I/O buffers.** File and stdin reads write into caller-provided `UBAH buf: STR[N]`; reads never exceed N. Details in section 4.4.

**D16 — No partial moves.** Moving an Affine field or element out of an aggregate is rejected (`PartialMoveNotSupported`). Reading through `let` is allowed; assigning a new value to an Affine field of an `Owned` local is allowed. `text_copy` extracts contents.

**D17 — Stable diagnostic identity (Stage B).** Identity = `DiagnosticCode` variant name, frozen in `docs/governance/stage-b-diagnostic-identities.json` (never renamed, reused or removed). Runtime identities are the numeric runtime IDs (section 5.2). The RFC-B-DIAG `LDX-<area><number>` scheme (OD-DIAG-1/2) is deferred and will map from this list.

**D18 — V1 fuzzing.** Separate `fuzz/` crate (cargo-fuzz layout), not a dependency of the compiler crate. Targets cover lexer, parser, HIR lowering, `semantic_gate` (roadmap V1) and the memory paths. A bounded CI smoke run is the closure evidence.

**D19 — Closure authority (A-LEAN-CLOSURE-AUDIT).** MEM-B closure and Stage B / CPB-3 closure remain separate sequential owner-signed decisions. They share one consolidated independent technical audit on one frozen candidate and one canonical evidence package, with separate conclusions for MEM-B and Stage B / CPB-3. The audit must be genuinely independent and reproduce the mandatory predicates; no duplicate PR-29/PR-30 reviewer quota or separate external audit is required solely by the superseded Stage B proposal.

**NR-2.** Message text lives in `dict/messages.json`; see section 4.6. The owner copy `naming-rule-nr2-message-catalog.md` is committed by PR-01 and its M1 card is PR-05.

---

## 4. Other Stage B decisions

### 4.1 Text — RFC-B-TEXT approved with these resolutions

| ID | Decision | Why |
|---|---|---|
| TX-1 (OD-TEXT-1) | `length` = bytes. Scalar count is separate: `text_scalar_count(t) -> I64` | As RFC proposes; O(1) length |
| TX-2 (OD-TEXT-2) | = D1. Runtime IDs: 1002 capacity, 1003 range, 1004 not on a UTF-8 scalar boundary, 1005 invalid byte for text | Shared failure policy |
| TX-3 (OD-TEXT-3) | Moot: OD-MEM-1 decided (D10); all operations may ship | — |
| TX-4 (OD-TEXT-4) | No new literal escapes in Stage B | Out of scope |
| TX-5 (OD-TEXT-5) | Abstract ABI accepted. Physical layouts: literal `String` = existing pointer form (Copy, static); `STR[N]` = `{U32 len, bytes[N]}` via `LayoutEngine` | Explicit length, NUL legal, matches D8 |
| TX-6 | The RFC's value-returning `concat`/`slice` are realised in place under D7: `text_append(UBAH dst, src)`, `text_slice(UBAH dst, src, start, end)` with half-open byte offsets `[start, end)` as the RFC specifies | No references or capacity arithmetic (HG-5) |
| TX-7 | UTF-8 invariant holds for every `STR[N]`: literals validated by the lexer; `text_append` preserves validity; `text_slice` checks scalar boundaries (1004); `text_push_byte` accepts only ASCII 0–127 (1005 otherwise); I/O input validated (`IoError::InvalidUtf8`) | RFC T-1, T-6, T-9 |
| TX-8 | `==` and `!=` are supported between text values (`STR[N]` with `STR[M]` or with a literal), lowered to the same code as `text_eq`; ordering `<`/`>` stays out of scope | RFC T-3 |
| TX-9 | Stage B text intrinsic set (English names in code; Malay aliases only in `dict/core_map.json`): `text_len`, `text_eq`, `text_append`, `text_copy`, `text_clear`, `text_slice`, `text_byte_at`, `text_push_byte`, `text_append_i64`, `text_scalar_count` | Everything the exit proof and `std.path` need |
| TX-10 | `core.text` Stage 2 API = these intrinsics; `lib/core/text.std.toml` documents them; the Stage 1 emptiness helpers stay | Wrappers would need capacity generics |

Malay aliases (dictionary only): `teks_panjang`, `teks_sama`, `teks_tambah`, `teks_salin`, `teks_kosongkan`, `teks_potong`, `teks_bait_pada`, `teks_tolak_bait`, `teks_tambah_nombor`, `teks_kiraan_skalar`.

### 4.2 Arrays — P1.1

| ID | Decision |
|---|---|
| AR-1 | Fixed arrays `[T; N]` pass by `let` (value) or `UBAH` (pointer to caller storage) under D7. No slice type in Stage B (a slice is a borrowed view; deferred) |
| AR-2 | Bounds policy = D2 (1001) |
| AR-3 | Intrinsic `array_len(a) -> I64` (compile-time constant N). Malay alias `tatasusunan_panjang` |
| AR-4 | `core.array` Stage 1 = `array_len` + documented bounds contract in `lib/core/array.std.toml` (new) and tests through the normal import path |

### 4.3 Generics — RFC-B-GEN (written in PR-02, content fixed here)

| ID | Decision |
|---|---|
| GN-1 | Generic **enums** and **functions** only. No generic structs, traits, bounds, associated types, const generics, or capacity parameters |
| GN-2 | Syntax: `enum Option<T> begin Some(T), None end`; `function first<T>(a: T, b: T) -> T begin … end`. Type parameter names are identifiers |
| GN-3 | Type arguments are inferred from argument types only. If a parameter or return type cannot be inferred (e.g. `None`), the binding must carry a type annotation; otherwise compile error `GenericTypeNotInferred` |
| GN-4 | Monomorphization happens in HIR lowering; every instance is a concrete HIR item named deterministically; `semantic_gate` checks every instance (D13). No generic code reaches codegen |
| GN-5 | `Option<T>` and `Result<T, E>` become generic enums in `core.option` / `core.result`; existing `Option<I64>` / `Result<I64, I64>` programs keep working unchanged |
| GN-6 | Instance limit: at most 256 distinct instances per program; exceeding it is a compile error (prevents unbounded expansion) |

### 4.4 Files and I/O — RFC-B-IO (written in PR-03; replaces the blocker record)

| ID | Decision |
|---|---|
| IO-1 | Available only on hosted Linux x86_64 under the existing capability gate (`Storage.Read`, `Storage.Write`, `UI.Papar` for console). Freestanding and other targets: compile-time rejection |
| IO-2 | `IoError` is a plain enum in `core.io_error`: `NotFound`, `PermissionDenied`, `TooLarge`, `InvalidUtf8`, `EndOfInput`, `Interrupted`, `Other` |
| IO-3 | No file handle type in Stage B (whole-file operations only), so no handle-lifetime policy is needed |
| IO-4 | Intrinsics (English in code; Malay aliases in dictionary): `file_read_text(path, UBAH buf: STR[N]) -> Result<I64, IoError>` reads the whole file or returns `Err(TooLarge)` without partial content; `file_write_text(path, text) -> Result<I64, IoError>` (create/truncate); `file_exists(path) -> Bool`; `stdin_read_line(UBAH buf: STR[N]) -> Result<I64, IoError>` (line without newline; `Err(EndOfInput)` at EOF; `Err(TooLarge)` if the line exceeds N); `stdout_write(text)`, `stderr_write(text)` |
| IO-5 | Every byte read is UTF-8 validated before it becomes text; failure → `Err(InvalidUtf8)`, buffer left empty |
| IO-6 | Lowered to raw syscalls (`open`, `read`, `write`, `close`) with verified Linux x86_64 numbers; no libc; `EINTR` retried a bounded number of times then `Err(Interrupted)` |
| IO-7 | Paths are text values (`STR[N]` or literal); NUL bytes in a path → `Err(Other)` |

### 4.5 `std.path` — P1.3

| ID | Decision |
|---|---|
| PA-1 | Paths use a fixed capacity `STR[1024]` in the library; functions are written in Logicodex (`lib/std/path.ldx`) on top of text intrinsics (dogfooding, no new compiler intrinsics) |
| PA-2 | Functions: `path_join(UBAH dst, a, b)`, `path_normalize(UBAH dst, p)` (lexical: collapse `//`, remove `.`, resolve `..` lexically; never touches the filesystem), `path_basename(UBAH dst, p)`, `path_dirname(UBAH dst, p)`, `path_extension(UBAH dst, p)`, `path_is_absolute(p) -> Bool`. POSIX `/` separator only in Stage B |
| PA-3 | Overflow of `dst` → runtime 1002 (no truncation) |

### 4.6 Diagnostics — RFC-B-DIAG approved for this subset

| ID | Decision |
|---|---|
| DG-1 | NR-2: all message text in `dict/messages.json`, embedded with `include_str!` (decides OD-DIAG-5 for templates) |
| DG-2 | Catalog entries hold a map of languages; `ms` and `en` mandatory. Adding a language = adding catalog data, no compiler change (roadmap requirement) |
| DG-3 (OD-DIAG-3) | Built-in default output = Malay then English, as today. CLI option `--lang ms|en|both` added in PR-21; precedence: option > default. Project/locale inputs deferred |
| DG-4 | **Structured fields:** `Diagnostic` gains `template: &'static str` and `fields: Vec<(String, String)>`; text is rendered from them at output. Required by the roadmap ("identity and structured fields separated from text") |
| DG-5 | F-DIAG-001 fixed in Stage B: `main.rs` span recovery reads structured fields, not prose (PR-21) |
| DG-6 (OD-DIAG-1/2) | Identity = frozen `DiagnosticCode` names (D17). `LDX-` numbering deferred |
| DG-7 (OD-DIAG-4/6/7) | Machine-readable output, version window, emergency encoding: deferred |

### 4.7 Numeric foundations

| ID | Decision |
|---|---|
| NU-1 | F-REP-001 fixed first: integer types lower to their real LLVM widths (`I8..I64`, `U8..U64`) consistently with `LayoutEngine` |
| NU-2 | Typed integer literals by suffix: `10i32`, `255u8`; unsuffixed literals default to `I64`; out-of-range literal → compile error |
| NU-3 | Explicit cast `expr as Type` (Malay `SEBAGAI` in dictionary): integer→integer wraps/truncates two's-complement (defined); float→integer saturates, NaN→0; integer→float rounds to nearest. No implicit numeric conversions anywhere |
| NU-4 | Integer arithmetic overflow in safe code: wraps (defined, documented) in Stage B; checked arithmetic deferred. Division by zero keeps existing behaviour (`DivisionByZero` for constants; document runtime behaviour) |
| NU-5 | F32/F64 implemented per the approved `rfc-f64-typed-input-foundation.md`; implementation authorization granted by PR-01 |

### 4.8 Output, dictionary, testing, API freeze

| ID | Decision |
|---|---|
| OUT-1 | `PAPAR`/`print` accepts literal `String` and `STR[N]` (by `let`) and prints UTF-8 text followed by newline, hosted only; existing integer printing unchanged |
| DIC-1 | `dict/core_map.json` embedded with `include_str!` as the default lexicon; `--dict` still overrides. The compiler runs from any directory |
| V2-1 | V2 identity test: for every program in a fixed corpus (`examples/` + `tests/fixtures/v2/`), an automatically generated Malay-spelling twin (via the dictionary reverse map) produces an identical canonical AST dump and HIR dump |
| TF-1 | Native test framework first slice: `test function name() -> I64 begin … end` (Malay `UJI`); `logicodex test <file>` builds each test as a separate entry, runs it, reports pass when exit status is 0. Uses `core.assert`. No fixtures, filters or parallelism in Stage B |
| CPB3-1 | CPB-3 freeze = documented public Rust API list (lexer input, parser entry, AST, HIR, `Diagnostic`, module loader, codegen handoff) in `docs/architecture/compiler-api-freeze.md`, plus `tests/cpb3_api_freeze.rs` that uses every listed item; any breaking change fails the test. No new dependency |
| EXIT-1 | Exit proof program `examples/stage_b_exit_proof.ldx`: reads a path from stdin, reads the file, counts lines, words and bytes, builds an uppercase ASCII copy of the first line, prints a report; e2e test compares exact stdout with a golden file, including error paths (missing file, too large, invalid UTF-8) |

---

## 5. Cross-cutting registers

### 5.1 Guarantee floor for M13 + M00 (target at MEM-B closure)

| Class | Freestanding | Hosted | Opt-in runtime | Closed by |
|---|---|---|---|---|
| Array OOB | R | R (1001) | R | Done; freestanding execution evidence in PR-27 |
| Text capacity / range / boundary / byte | R | R (1002–1005) | R | PR-07 |
| Use-after-free | S | S | S | D5–D8 done; partial moves PR-06; fuzz PR-25 |
| Double free | S | S | S | No free construct; pin test PR-06 |
| Leak | U | U | U | — |
| Uninitialized read | S | S | S | Pin or fix in PR-06 |
| Aliased mutation | S | S | S | D7 done; nested/loop cases PR-06 |
| Data race | X | X | X | D14 rejection PR-06 |
| Unsafe/FFI | U | U | U | `STR[N]` rejected at FFI (#150) |
| Stack exhaustion | U | U | U | — |

### 5.2 Runtime ID registry (never reused)

| ID | Name | Introduced |
|---|---|---|
| 1001 | `IndexOutOfBounds` | #135 |
| 1002 | `TextCapacityExceeded` | #150 |
| 1003 | `TextRangeOutOfBounds` | PR-07 |
| 1004 | `TextScalarBoundary` | PR-07 |
| 1005 | `TextInvalidByte` | PR-07 |

### 5.3 New diagnostic codes planned

`PartialMoveNotSupported`, `AffineAcrossActorBoundary` (PR-06); `TextRangeOutOfBounds`, `TextScalarBoundary`, `TextInvalidByte` (PR-07); `GenericTypeNotInferred`, `GenericInstanceLimit`, `GenericAffineCopy` (PR-11/12); `LiteralOutOfRange`, `InvalidCast` (PR-14); `IoUnavailableOnTarget` (PR-17). All added to the D17 identity registry (PR-22).

---

## 6. PR plan — order and lanes

```
Lane G (governance):   PR-01 → PR-02 → PR-03 → PR-04
Lane M (memory/text):  PR-05 → PR-06 → PR-07 → PR-08 → PR-09
Lane N (numeric):      PR-13 → PR-14 → PR-15
Lane T (generics):     PR-11 → PR-12
Lane I (io/path):      PR-16 → PR-17 → PR-18          (needs PR-07, PR-12)
Lane D (diagnostics):  PR-19 → PR-20 → PR-21 → PR-22  (PR-19 after PR-07)
Lane Q (quality):      PR-10, PR-23, PR-24, PR-25, PR-26, PR-27
Closure:               PR-28 (exit proof) → PR-29 (MEM-B closure) → PR-30 (CPB-3 freeze + Stage B closure)
```

| PR | Title | Depends on |
|---|---|---|
| PR-01 | Governance: commit this plan, NR-2 owner copy, decisions JSON, RFC status updates | owner signature (section 12) |
| PR-02 | RFC-B-GEN (generics) docs | PR-01 |
| PR-03 | RFC-B-IO (files/io) docs; retire `std-file-io-boundary.md` blocker | PR-01 |
| PR-04 | Numeric decision record (NU-1..NU-5) docs; F64 implementation authorization | PR-01 |
| PR-05 | NR-2 M1: catalog + `semantic_gate.rs` messages | PR-01 |
| PR-06 | Memory soundness sweep (D14, D16, uninit, aliasing, double free, F-REP-001 audit) | PR-05 |
| PR-07 | Text operations TX-1..TX-9 (runtime 1003–1005) | PR-06 |
| PR-08 | `PAPAR` text output (OUT-1) | PR-07 |
| PR-09 | Embedded dictionary (DIC-1) + V2 identity harness (V2-1) | PR-07 |
| PR-10 | F-SYS-001 syscall numbers (standalone) | PR-01 |
| PR-11 | Generic enums and functions, monomorphization (GN-1..GN-4, GN-6) | PR-02, PR-07 |
| PR-12 | Generic `Option<T>`/`Result<T,E>` in core; D13 instance ownership tests | PR-11 |
| PR-13 | F-REP-001 integer width fidelity (NU-1) | PR-04, PR-06 |
| PR-14 | Typed literals and `as` casts (NU-2, NU-3, NU-4) | PR-13 |
| PR-15 | F32/F64 (NU-5) | PR-14 |
| PR-16 | `core.array` Stage 1 (AR-1..AR-4) | PR-07 |
| PR-17 | `std.file`/`std.io` intrinsics + `IoError` (IO-1..IO-7) | PR-03, PR-07, PR-10, PR-12 |
| PR-18 | `std.path` Stage B (PA-1..PA-3) | PR-07 |
| PR-19 | NR-2 M2 (hir, parser, lexer, main, ffi, layout, codegen, registry) | PR-07 (and after PR-11/PR-14 if they are open, to avoid conflicts) |
| PR-20 | NR-2 M3 (legacy, net, tier2) + private message fields + enforcement test | PR-19 |
| PR-21 | Structured fields (DG-4), `--lang` (DG-3), span recovery from fields (DG-5) | PR-20 |
| PR-22 | Diagnostic identity freeze registry (D17) | PR-21, PR-17, PR-15 |
| PR-23 | Native test framework first slice (TF-1) | PR-08 |
| PR-24 | V1 fuzz crate and CI smoke (D18) | PR-07, PR-11 |
| PR-25 | Fuzz targets for memory/text paths + run evidence | PR-24 |
| PR-26 | P0 type-checking evidence pack (numeric, string, array) | PR-15, PR-16, PR-07 |
| PR-27 | Native evidence M13 vs M00 incl. freestanding execution (former WP-7) | PR-07 |
| PR-28 | Stage B exit proof (EXIT-1) | PR-08, PR-17, PR-18 |
| PR-29 | MEM-B closure record | PR-06, PR-07, PR-12, PR-17, PR-22, PR-25, PR-27 |
| PR-30 | CPB-3 freeze + Stage B / CPB-2L closure record | all others |

Lanes may run in parallel only when their file sets do not overlap. When two open PRs touch the same file, the one earlier in this table merges first and the other rebases.

---

## 7. PR cards

Every card's file list is indicative and must be re-verified at the current `main`; SR-1 (mechanical test fixtures) and SR-2 (forced display/reject arms) apply; NR-1 and NR-2 apply to every PR after PR-05. "Malay aliases" always means entries in `dict/core_map.json` `identifiers` (or token tables) and nothing else.

### PR-01 — Governance consolidation (docs only)

- **Files:** this document; `docs/governance/naming-rule-nr2-message-catalog.md` (owner copy, verbatim); `docs/governance/stage-b-decisions-final.json` (every decision ID in sections 3–4 with text and status `IN_FORCE`; D4 marked superseded); `docs/architecture/rfc-stage-b-memory-model.md` (status lines, §4.1 decided, §10 closed, §11 amended per D10); `docs/architecture/rfc-core-text-stage-2.md` (status → approved with TX-1..TX-10); `docs/architecture/diagnostic-message-catalog.md` (status → subset approved per section 4.6); `docs/architecture/current-authority.md` (Stage B tracks and this plan); `CHANGELOG.md`.
- **Tests:** governance and research validators; `git diff --check`.
- **Stop:** any `src/` or `tests/` change.

### PR-02 — RFC-B-GEN

- **Files:** `docs/architecture/rfc-stage-b-generics.md` (new) containing GN-1..GN-6 and D13, with the test list of PR-11/PR-12; `current-authority.md` link.
- **Stop:** any decision different from section 4.3 (amend this plan first).

### PR-03 — RFC-B-IO

- **Files:** `docs/architecture/rfc-stage-b-io.md` (new) with IO-1..IO-7, D15, syscall table (verified numbers); `docs/architecture/std-file-io-boundary.md` status → superseded by RFC-B-IO.

### PR-04 — Numeric decision record

- **Files:** `docs/architecture/stage-b-numeric-decisions.md` (new) with NU-1..NU-5; `rfc-f64-typed-input-foundation.md` status → implementation authorized.

### PR-05 — NR-2 M1

- **Card:** exactly `naming-rule-nr2-message-catalog.md` §5 (span-recovery pin test first; byte-identical output; 44 + 2 sites + `NR-2-PENDING`). Extend `src/messages.rs` so templates are a language map (DG-2) while `render` still returns `ms`/`en` for current callers.

### PR-06 — Memory soundness sweep

- **Investigate, then pin or fix:**
  1. Partial move (D16): `LET s: STR[8] = p.name;`, `AMBIL p.name`, array element of Affine type.
  2. Uninitialized read: any path reading a local, field or element before initialization.
  3. Aliasing: `UBAH` exclusivity with nested calls, loops, two arguments from one local, `UBAH` of a moved or maybe-moved local.
  4. Actors/channels (D14): `semantic_gate.rs` has no `ChannelSend` case at `7bb052e`; add rejection of Affine payloads and Affine actor captures.
  5. Double free: pin that no free/drop construct exists.
  6. F-REP-001 audit document `docs/architecture/stage-b-memory-rep-audit.md`.
- **Files:** `src/semantic_gate.rs`, `src/span.rs`, `dict/messages.json`, `tests/m13_soundness_sweep.rs` (new), audit doc.
- **Stop:** a fix needs partial-move tracking, references, regions or a concurrency model.

### PR-07 — Text operations

- **Files:** `dict/core_map.json`, `dict/messages.json`, `src/hir.rs`, `src/semantic_gate.rs` (including `==`/`!=` on text), `src/codegen.rs`, `src/span.rs` (codes, runtime IDs 1003–1005), `lib/core/text.std.toml`, `tests/text_stage2.rs` (new), `research/prototypes/d1_failure_runtime/` (fixtures for 1003–1005).
- **Tests:** every intrinsic positive/negative; half-open slice incl. `start == end`, `end == len`, `start > end`; slice inside a multi-byte scalar → 1004; `text_push_byte(200)` → 1005; `text_append_i64` for 0, negative, `I64` min/max; `text_scalar_count` on mixed ASCII/multi-byte; `==` between `STR[4]` and `STR[16]` and with a literal; each runtime ID hosted (exit 70, record, `2>&-`) and freestanding IR (`llvm.trap`); Malay spellings → identical HIR; `nm -u` unchanged.
- **Budget:** record q (D3).

### PR-08 — Text output

- **Files:** `src/semantic_gate.rs` (accept text in `print`), `src/codegen.rs` (hosted write of bytes + newline), `dict/messages.json`, `tests/papar_text.rs` (new).
- **Tests:** literal, `STR[N]`, empty text, multi-byte text; integer printing unchanged; freestanding behaviour unchanged.

### PR-09 — Embedded dictionary + V2 identity

- **Files:** `src/lexer.rs` or `src/main.rs` (embedded default lexicon), `tests/v2_dictionary_identity.rs` (new), `tests/fixtures/v2/` (new), a small Rust helper in the test to generate Malay twins from the dictionary reverse map.
- **Tests:** compiler runs from another directory without `--dict`; `--dict` override still works; every corpus program and its Malay twin give identical AST and HIR dumps.

### PR-10 — F-SYS-001

- **Files:** `src/os/syscall.rs`, a unit test of the syscall table.
- **Change:** `SYS_RECVFROM = 45`, `SYS_SENDTO = 44` on Linux x86_64 with call-site argument fixes; verify every other number in the table against the Linux x86_64 syscall table and list them in the PR.

### PR-11 — Generics core

- **Files:** `dict/core_map.json` (if needed), `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`, `src/hir.rs` (monomorphization), `src/semantic_gate.rs` (instance checks, D13), `src/types.rs`, `dict/messages.json`, `tests/generics_core.rs` (new).
- **Tests:** generic function on `I64` and `STR[8]`; generic enum construction and `match`; inference failures → `GenericTypeNotInferred`; 257th instance → `GenericInstanceLimit`; generic body copying `T` at an Affine instance → `GenericAffineCopy`; deterministic instance names; V2 twin passes.
- **Stop:** need for traits, bounds, generic structs or capacity parameters.

### PR-12 — Generic Option/Result in core

- **Files:** `lib/core/option.ldx`, `lib/core/result.ldx`, their `.std.toml`, `tests/stdlib_core_result_option.rs` (only SR-1 mechanical), `tests/generic_option_result.rs` (new).
- **Tests:** all existing `Option<I64>`/`Result<I64,I64>` tests unchanged and passing; `Option<STR[8]>` Affine; `Result<I64, IoError>` usable.

### PR-13 — Integer width fidelity

- **Files:** `src/codegen.rs`, `src/layout.rs` (if needed), `tests/numeric_widths.rs` (new).
- **Tests:** each width's IR type, arithmetic, struct layout agreement with `LayoutEngine`; arrays of `U8`; `STR[N]` `len` stays `U32`.

### PR-14 — Typed literals and casts

- **Files:** `dict/core_map.json` (`AS`/`SEBAGAI`), `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`, `src/hir.rs`, `src/semantic_gate.rs`, `src/codegen.rs`, `dict/messages.json`, `tests/numeric_casts.rs` (new).
- **Tests:** every NU-2/NU-3 rule incl. boundaries, NaN, saturation; implicit conversions rejected.

### PR-15 — F32/F64

- **Card:** as `rfc-f64-typed-input-foundation.md` test section, plus casts from PR-14.

### PR-16 — `core.array` Stage 1

- **Files:** `src/hir.rs`, `src/semantic_gate.rs`, `src/codegen.rs` (`array_len`), `dict/core_map.json`, `lib/core/array.std.toml` (new), `tests/core_array_stage1.rs` (new).
- **Tests:** `array_len` constant; array `let` and `UBAH` parameters; bounds through import path.

### PR-17 — Files and I/O

- **Files:** `lib/core/io_error.ldx` (enum per IO-2), `src/hir.rs`, `src/semantic_gate.rs` (capability and target checks), `src/codegen.rs` (syscall lowering), `src/os/syscall.rs` (verified numbers), `dict/core_map.json`, `dict/messages.json`, `tests/std_io_stage_b.rs` (new), fixtures (files with valid, invalid UTF-8, empty, exactly N bytes, N+1 bytes).
- **Tests:** every IO-4 function success and each `IoError`; read never exceeds N; `TooLarge` leaves buffer empty; invalid UTF-8; stdin EOF; freestanding/other target rejection; capability denied path; D15 Affine rules across I/O calls.
- **Stop:** need for a handle type, heap buffer, or libc.

### PR-18 — `std.path`

- **Files:** `lib/std/path.ldx`, `lib/std/path.std.toml`, `tests/std_path_stage_b.rs` (new).
- **Tests:** join, normalize (`a//b`, `./a`, `a/../b`, `/..`), basename, dirname, extension (no dot, leading dot, multiple dots), absolute check; overflow → 1002.

### PR-19 / PR-20 — NR-2 M2 / M3

- **Card:** same rules as M1 (byte-identical, pin tests, no assertion changes). M2 files: `hir.rs`, `parser.rs`, `lexer.rs` (incl. `LexError`), `main.rs` (user messages only), `ffi.rs`, `layout.rs`, `codegen.rs`, `semantic/registry.rs`. M3 files: `semantic.rs`, `semantic/type_checker.rs`, `net/*`, `tier2/*`; make `Diagnostic` message fields private; enforcement test (no message prose or Malay in `src/` outside lexer alias tables).

### PR-21 — Structured fields, `--lang`, span recovery

- **Files:** `src/span.rs` (`template`, `fields`), `src/messages.rs`, `src/main.rs` (render at output; recovery from fields; `--lang`), `tests/diag_structured_fields.rs` (new).
- **Tests:** span-recovery pin tests from PR-05 still pass with recovery now reading fields; `--lang ms`, `--lang en`, default both; adding a test-only third language in a fixture catalog needs no code change.

### PR-22 — Identity freeze

- **Files:** `docs/governance/stage-b-diagnostic-identities.json` (new), `tests/diag_identity_freeze.rs` (new).
- **Tests:** one triggering program per frozen identity; fails on rename/removal.

### PR-23 — Native test framework

- **Files:** `dict/core_map.json` (`TEST`/`UJI`), `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`, `src/hir.rs`, `src/main.rs` (`test` subcommand), `tests/native_test_framework.rs` (new), `examples/tests/` (new).
- **Tests:** passing, failing (non-zero), and compile-error tests reported correctly; Malay `UJI` identical.

### PR-24 / PR-25 — V1 fuzzing

- **Files:** `fuzz/` (new crate), CI workflow job (bounded smoke), `docs/architecture/stage-b-fuzzing.md`.
- **Targets:** lexer, parser, HIR lowering, `semantic_gate`, text intrinsics end-to-end (hosted run ends only in exit 0, compile error, or exit 70 with a registered runtime ID).
- **Stop:** compiler crate would need a new dependency.

### PR-26 — P0 type-checking evidence

- **Files:** `docs/architecture/stage-b-p0-type-checking.md` (new), `tests/p0_type_checking.rs` (new).
- **Content:** a matrix of numeric, string and array type errors with the test proving each is rejected with a structured diagnostic.

### PR-27 — Native evidence M13 vs M00

- **Files:** `research/prototypes/m13_slice_evidence/` only.
- **Work:** q per memory PR; metadata bytes per `STR[N]` at 32/64-bit; checks per operation from IR; `.text` delta vs `f89a066`; C0 acceptance rate and false rejections; NQ-01..NQ-10 for M13; **execute** freestanding objects for runtime IDs 1001–1005 under a minimal bare entry stub or QEMU; 3 deterministic reruns.

### PR-28 — Exit proof

- **Files:** `examples/stage_b_exit_proof.ldx`, `tests/stage_b_exit_proof.rs`, golden files.
- **Tests:** success case and each error path; English and Malay spellings of the program produce identical output.

### PR-29 — MEM-B closure

- **Files:** `docs/governance/stage-b-memory-track-closure.json`, RFC-B-MEM Appendix A filled for M13.
- **Predicates:** section 8.1 all true with evidence links; covered by the one consolidated independent technical audit shared with PR-30; owner signature.

### PR-30 — CPB-3 freeze and Stage B closure

- **Files:** `docs/architecture/compiler-api-freeze.md`, `tests/cpb3_api_freeze.rs`, `docs/governance/stage-b-closure.json`, `current-authority.md`, `master-roadmap.md` status line (owner-approved protected change), `CHANGELOG.md`.
- **Predicates:** section 8.2 all true; full gate on clean checkout; the one consolidated independent technical audit has separate Stage B / CPB-3 conclusions; owner signature.

---

## 8. Closure predicates

### 8.1 MEM-B (memory track)

1. All memory decisions (section 3) `IN_FORCE`.
2. RFC-B-MEM statuses consistent; `current-authority.md` names the track.
3. HG-1..HG-7 PASS for M13 with evidence (CS-4).
4. Floor table 5.1 fully evidenced.
5. RFC-B-MEM §12 acceptance tests: bounds per profile; one rejection test per rejected pattern (use-after-move, maybe-moved, partial move, inout alias, inout non-local, move out of borrowed param, Affine across actor/channel, `STR[N]` at FFI, literal over capacity, invalid capacity, generic Affine copy); identity tests; V1 fuzz smoke over memory paths.
6. PR-27 native evidence recorded.
7. NR-2 complete (M1–M3).
8. F-REP-001 resolved (PR-13).

### 8.2 Stage B / CPB-2L

1. MEM-B closed (PR-29).
2. `core.text` Stage 2 (PR-07, PR-08), `core.array` Stage 1 (PR-16), `std.path` (PR-18), `std.file`/`std.io` with `IoError` (PR-17) merged with tests.
3. Generics (PR-11, PR-12) and numerics (PR-13..PR-15) merged.
4. Diagnostic catalog foundation (PR-05, PR-19..PR-22).
5. V1 fuzzing (PR-24, PR-25) and V2 identity (PR-09) green in CI.
6. Embedded dictionary (PR-09), `PAPAR` text (PR-08), native test framework (PR-23).
7. P0 type-checking evidence (PR-26).
8. Exit proof (PR-28) passes on a clean checkout.
9. CPB-3 freeze (PR-30) recorded.
10. Full gate (`cargo test`, `make quick`, `make integrity`) on a clean checkout; one consolidated independent technical audit covering MEM-B and Stage B / CPB-3 at one frozen candidate, with separate conclusions; owner signature.

---

## 9. Standing rules (all PRs)

1. **Authority:** owner decides; committed records and approved RFCs override chat and agent judgement. `semantic_gate` is the sole meaning authority; HIR canonical; LLVM sole production backend; no mandatory runtime in freestanding; `PTR<T>`/FFI behaviour unchanged except where a card says so.
2. **Investigate first;** line numbers here are at `7bb052e`.
3. **Scope lock:** only files in the card; SR-1 and SR-2 apply, listed as `MECHANICAL` / `MECHANICAL-SRC`.
4. **NR-1:** English names in code; Malay only in `dict/` and lexer alias tables. **NR-2:** message text only in `dict/messages.json` (before PR-05 merges: `NR-2-PENDING` markers).
5. **Evidence before claims;** pasted test output; no PASS/closed wording without section 8 evidence.
6. **Size:** target ≤ 8 source files and ≤ 600 lines per PR; record actual size; split a PR rather than compress code. Memory PRs also report q (D3).
7. **Entry gate line** in every PR body; missed gate = stop.
8. **No push, merge or release** without the owner's instruction for that PR.
9. New runtime IDs and diagnostic codes are allocated only in the PR that introduces them and added to the registries in section 5.

**Stop conditions:** entry gate not met; file/keyword/flag/dependency/runtime symbol outside the card; an existing assertion or pinned span would change; a section 10 concept is needed; freestanding object gains an undefined symbol, allocator or libc call; reviewers disagree on a fact.

**PR body:**

```markdown
Task: PR-<nn> <title>   Agent: <name>
Entry gate: <deps> — MET | WAIVED by <ID>
Baseline: <SHA>   Head: <SHA>
Files changed: <git diff --stat>   Source files/lines: <n>/<n>   (memory PRs) q: <value>
MECHANICAL / MECHANICAL-SRC: <files + forcing change | none>
NR-1/NR-2 check: <grep output>
Tests run: <commands> -> <pasted output>
Evidence: <files, hashes>
New findings (not fixed): <ID, file:line> -> section 10 entry if deferred
Stop conditions hit: <none | detail>
Not claimed: MEM-B closed, Stage B closed, release
```

**Reviewer:** re-run all claimed tests from a clean checkout; add at least one new negative case per new rule; diff mechanical commits alone; `nm -u` on freestanding objects for codegen PRs; NR grep; verdict APPROVE / REQUEST CHANGES / BLOCK with file:line and confidence.

---

## 10. Future register (Stage C and later)

| ID | Item | Trigger | Target |
|---|---|---|---|
| FUT-01 | Regions/arenas | Programs fixed capacity cannot express | C/D |
| FUT-02 | M14 generational handles with retirement | Non-lexical references | D |
| FUT-03 | M15 reference counting; pool RC for freestanding | Shared ownership | D |
| FUT-04 | Heap text and collections; allocator policy RFC | Library needs | C/D |
| FUT-05 | Growable text; value-returning concat/slice | Capacity generics or heap text | C/D |
| FUT-06 | Borrowed text views and array slices as values | Reference or region-scoped views | D |
| FUT-07 | `UBAH`/`AMBIL` on fields/elements; call-site markers | Ergonomics evidence | C |
| FUT-08 | Partial-move tracking | Ergonomics evidence | C/D |
| FUT-09 | `let` text/array parameters by pointer (ABI optimisation) | PR-27 cost data | C |
| FUT-10 | Traits, bounds, generic structs, const/capacity generics, user Copy/Affine | Roadmap D2–D4 | D |
| FUT-11 | Concurrency memory model; Affine values across actors; data-race guarantees | Stage D concurrency RFC | D |
| FUT-12 | Owned text and other Affine types across FFI | Stage C FFI RFC | C |
| FUT-13 | Hosted failure path and I/O for aarch64 Linux, macOS, Windows; target routing instead of host `cfg!` | Second hosted target | C |
| FUT-14 | Wasm failure policy and I/O | Wasm qualification | E |
| FUT-15 | Failure hook; unwinding | Embedded/library cases | D |
| FUT-16 | `LDX-` identities (OD-DIAG-1/2), machine-readable output (OD-DIAG-4/6), emergency encoding (OD-DIAG-7), project/locale language selection | Diagnostic track | C |
| FUT-17 | File handles, streaming I/O, seek, directories, stdin as stream | Stage C I/O RFC | C |
| FUT-18 | Path separators for Windows; `std.path` on non-POSIX | Windows target | C/F |
| FUT-19 | Checked integer arithmetic; overflow traps | Numeric safety RFC | C/D |
| FUT-20 | Literal escapes `\xNN`, `\u{…}` (OD-TEXT-4); text ordering `<`/`>` | Text Stage 3 | C |
| FUT-21 | Stack exhaustion checks; `STR[N]` above 4096 | Runtime profile definition | D |
| FUT-22 | Leak diagnostics | Opt-in runtime profile | D |
| FUT-23 | Test framework: fixtures, filters, parallelism, benchmarks | Developer tooling | D |
| FUT-24 | V3 policy model checking (capability/FFI) | Stage C closure | C |
| FUT-25 | V4 differential execution; V5 formal core semantics incl. M13 calculus | Stage D | D |

---

## 11. Risks and how the plan handles them

| Risk | Handling |
|---|---|
| Fixed capacity makes real programs awkward | Exit proof (PR-28) and `std.path` (PR-18) are the test; problems become FUT-01/FUT-04 evidence, not Stage B scope creep |
| Generics interact badly with Affine | D13 instance-level checks; dedicated tests in PR-11/PR-12 |
| Message migration breaks span recovery | Pin tests first (PR-05); recovery moved to structured fields (PR-21) |
| Parallel lanes conflict in `semantic_gate.rs`/`codegen.rs` | Table order decides who merges first; rebase rule |
| I/O syscalls wrong (as F-SYS-001 showed) | PR-10 verifies the whole table before PR-17 |
| Hidden UB in narrower integers | PR-13 before casts and F64 |

---

## 12. Owner sign-off

By signing, the owner sets every decision in sections 3 and 4 to `IN_FORCE` and authorizes PR-01. Each later PR still needs the owner's push/merge instruction (rule 8). Amendments: write the decision ID and the change below; agents apply amendments before PR-01.

| Field | Value |
|---|---|
| Decision set | Sections 3 and 4 of this document |
| Verdict | ACCEPT |
| Amendments | None |
| Owner | adyabd79 |
| Date | 2026-12-02 |
