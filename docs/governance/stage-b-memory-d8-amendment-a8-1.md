# Logicodex Stage B Memory — D8 Implementation Amendment A8-1 (PR-4 task card)

**Date:** 2026-12-02
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `184c325fdba4dc57d9b0f8092f0037353c4479da` (#149, D7 merged)
**Parent decision:** D8 in `docs/governance/stage-b-memory-owner-decisions-d5-d9.json` (`OWNER_ACCEPTED`)
**Standing rules still in force:** A7-1 / SR-1 (`docs/governance/stage-b-memory-d7-scope-amendment-a7-1.md`), all D5–D9 stop conditions
**Status:** OWNER-APPROVED for agent execution when this file is committed or handed to the agent by the owner

---

## 1. Why this amendment exists

The D8 agent correctly stopped (`BLOCKED`, no source edited). D8 was accepted as a decision, but the governance record holds only the decision text and the PR sequence, not an executable PR-4 task card. This amendment supplies the missing items: exact file list, syntax, operations, diagnostics, runtime ID, tests, evidence scope and fixture policy.

Verified at `184c325`:

| Fact | Location |
|---|---|
| `STR` / `STRING` / `TEKS` lex to `TokenKind::TypeStr` | `src/lexer.rs:264`, `:723` |
| `STR` parses to `ast::Type::String` (static literal view, pointer-sized, Copy) | `src/parser.rs` (`TypeStr` branch in `parse_type`) |
| `[T; N]` fixed-array type parsing already exists (pattern to reuse) | `src/parser.rs`, `parse_type` LeftBracket branch |
| `TypeKind` has no bounded-text kind | `src/types.rs:51` |
| Runtime failure IDs live in `src/span.rs` (`runtime_id()`), only `1001` allocated | `src/span.rs:105-117` |
| Hosted emergency record is hard-wired to the index failure | `src/codegen.rs:133` `index_oob_emergency_record()`, used at `:2318` |
| Builtins are registered in `register_builtin_callables` | `src/hir.rs:984` |
| Probes C0-D-06/07/08 are `DEFERRED_PENDING_STAGE` | `research/prototypes/m13_affine_probes/manifest.json` |

Correction to the earlier D5–D9 card: runtime IDs belong in `src/span.rs`, **not** `src/semantic/registry.rs`.

---

## 2. Approved surface (syntax and semantics)

### 2.0 Naming rule NR-1 (owner direction, applies to PR-4 and all later PRs)

- **All internal names are English:** Rust identifiers, enum variants, struct fields, function and parameter names, builtin/intrinsic names, HIR names, diagnostic code names, runtime ID constants, test names and fixture identifiers.
- **Malay exists only in `dict/core_map.json` and the lexer (`src/lexer.rs`).** The lexer normalises every Malay surface spelling to the canonical English token or identifier before the parser sees it. Parser, AST, HIR, `semantic_gate`, codegen and runtime never see or match a Malay spelling.
- **Message text (NR-2, owner-confirmed 2026-12-02):** all user-facing message text, Malay and English, lives in `dict/messages.json` and is rendered by message ID (see `naming-rule-nr2-message-catalog.md`). PR-4 adds its new diagnostics **only as catalog entries**; no message prose in Rust source. PR-4 therefore starts after NR-2 PR M1 is merged. Test `.ldx` source inputs may use Malay spellings to prove lexer normalisation.
- Consequence for PR-4: Malay aliases of the text intrinsics are dictionary/lexer entries, **not** extra builtins in `src/hir.rs`.

### 2.1 Type

| Spelling | Meaning |
|---|---|
| `STR[N]`, `TEKS[N]`, `STRING[N]` | Owned, fixed-capacity text value; inline storage; Affine (D5) |
| `STR`, `TEKS`, `STRING` (no brackets) | Unchanged: static literal view, Copy |

- `N` must be an integer literal with `1 <= N <= 4096`. `N = 0`, `N > 4096`, or a non-literal → compile-time error `TextCapacityInvalid`.
- No new keyword or dictionary token: the existing `TypeStr` token followed by `[ N ]` in **type position only**.
- `STR[8]` and `STR[16]` are distinct types; assigning one to the other is an ordinary type mismatch (existing diagnostic).
- Layout, owned by `LayoutEngine`, target-aware: `{ len: U32, bytes: [U8; N] }`, alignment 4, size = `align_to(4 + N, 4)`.

Why 4096: values of this type are copied by memcpy on move and on `let`-parameter passing, and live on the stack; a small bound keeps the first slice predictable in freestanding. Why `U32` for `len`: it keeps metadata at 4 bytes per value on every target (a PR-5 metric) and covers N.

### 2.2 Construction

```
LET s: STR[16] = "hello";        // English
BINA s: TEKS[16] = "hello";      // Malay
```

- A string literal is accepted only where the expected type is `STR[N]` (`LET` with annotation, assignment to an `STR[N]` local, argument to an `STR[N]` parameter, `RETURN` from a function returning `STR[N]`).
- Literal byte length (UTF-8 bytes) `> N` → compile-time error `TextLiteralExceedsCapacity`. `== N` is accepted.
- No other construction form in Stage B.

### 2.3 Operations (compiler intrinsics, registered as builtins)

| Canonical name (the only name in code) | Signature (per call site, monomorphic in N) | Behaviour |
|---|---|---|
| `text_len(t)` | `t: STR[N]` (let) → `I64` | Current length in bytes |
| `text_append(dst, src)` | `dst: STR[N]` (inout, i.e. `UBAH`), `src: STR[M]` (let) or string literal → Unit, statement only | Appends `src` to `dst`; if `len(dst) + len(src) > N` → runtime failure `TextCapacityExceeded` |
| `text_eq(a, b)` | `a: STR[N]`, `b: STR[M]` (both let) → `Bool` | True iff lengths equal and bytes equal; N and M may differ |

Malay surface aliases (dictionary + lexer only, per NR-1):

| Malay spelling in source | Lexer emits |
|---|---|
| `teks_panjang` | identifier `text_len` |
| `teks_tambah` | identifier `text_append` |
| `teks_sama` | identifier `text_eq` |

Implementation of the aliases:

- Add an `identifiers` section to `dict/core_map.json` (schema v2 style: `canonical`, `primary_ms`, `aliases`, `description`) holding the three entries above.
- Extend `Lexicon` in `src/lexer.rs` with an identifier-alias map loaded from that section. In `identifier_or_keyword`, a matching alias produces `TokenKind::Identifier` whose lexeme is the canonical English name. Keyword lookup stays first; an alias must not collide with any keyword (lexicon load fails with a bilingual error if it does).
- Spans keep the original source position; diagnostics name the canonical identifier.

Rules:

- These are intrinsics checked in `semantic_gate` and lowered inline in codegen per call site, registered once each (English names only) in `register_builtin_callables`. They do **not** introduce user-visible generics: user-defined functions taking or returning `STR[N]` must name a concrete N.
- `text_append` obeys D7 rule 1: `dst` must be a whole, `Owned` local (not a field or element). A literal `src` longer than N → compile-time `TextLiteralExceedsCapacity` (it can never fit). Otherwise the check is a runtime guard.
- `text_append(t, t)` (same local as dst and src) → `InoutAliasConflict` (existing D7 rule 2).
- No `==` operator on `STR[N]` in Stage B (use `text_eq`). No slicing, indexing, iteration, concatenation that returns a new value, formatting or encoding validation.
- `print` with an `STR[N]` argument is out of scope and must fail closed at compile time. Use an existing argument-type diagnostic; if none fits, stop and report (do not add an unplanned code).

### 2.4 Ownership (D5/D7 applied)

- `STR[N]` is Affine. Any struct or fixed array containing an `STR[N]` field/element is Affine (propagation, already implemented by #148's `ownership_class`; extend it, do not duplicate it).
- `LET b: STR[8] = a;` moves `a`; reading `a` afterwards → `UseAfterMove`.
- Returning a local `STR[N]` by value is allowed (moves out). This is the "function builds and returns a string" case and must be accepted.
- Passing modes: `let` = read-only (lowered by value in PR-4; pass-by-pointer optimisation is a measured follow-up, not in scope); `UBAH` = pointer to caller storage (D7); `AMBIL` = move.
- Field read of an `STR[N]` field (e.g. `text_len(p.name)`) is a non-consuming read.

### 2.5 Failure policy (D1 applied)

- Runtime ID **1002** = `TextCapacityExceeded`. Add `TEXT_CAPACITY_EXCEEDED_RUNTIME_ID: u32 = 1002` beside `1001` in `src/span.rs` and map it in `runtime_id()`. Never reuse or renumber.
- Hosted Linux x86_64: same path as D1 (block SIGPIPE, one `write(2, "logicodex-rt:1002\n")`, `exit_group(70)`).
- Freestanding: `llvm.trap`.
- Wasm: same treatment as dynamic indexing today — reject at compile time with an explicit message until a per-target policy exists.
- Generalise `index_oob_emergency_record()` into a function taking the diagnostic code (e.g. `runtime_emergency_record(code)`), keeping record text for 1001 byte-identical. The existing 1001 tests must pass unchanged.

---

## 3. PR-4 file scope

### 3.1 Source files (D3-A budget: 8 files, 600 changed lines, tests/docs excluded; report q)

NR-1 adds `dict/core_map.json` and `src/lexer.rs` to the scope, so PR-4 is expected to touch 10 source files (q ≈ 1.25 on files). This overrun is owner-directed: record q, do not stop and do not compress code to fit.

| File | Change |
|---|---|
| `dict/core_map.json` | New `identifiers` section with the three Malay intrinsic aliases (NR-1) |
| `src/lexer.rs` | Identifier-alias map in `Lexicon`; normalisation in `identifier_or_keyword`; collision check at load |
| `src/ast.rs` | `Type::OwnedText { capacity: u32 }` (name may differ; one variant) |
| `src/parser.rs` | In `parse_type`: after `TypeStr`, optional `[ <int literal> ]` → owned text type |
| `src/types.rs` | `TypeKind::OwnedText { capacity: u32 }` and interning |
| `src/layout.rs` | Layout `{ U32 len, [U8; N] }` via `LayoutEngine`, checked arithmetic, target-aware |
| `src/hir.rs` | `TypeAst` mapping; register the three intrinsics (English names only) in `register_builtin_callables`; literal lowering unchanged |
| `src/semantic_gate.rs` | Ownership class Affine for owned text (extend `ownership_class`); capacity validation; literal-to-`STR[N]` coercion check; intrinsic typing and D7 rule reuse |
| `src/codegen.rs` | LLVM type; literal initialisation (store len + memcpy bytes); intrinsic lowering; runtime capacity guard; generalised emergency record |
| `src/span.rs` | Diagnostic codes `TextCapacityInvalid`, `TextLiteralExceedsCapacity`, `TextCapacityExceeded`; runtime ID 1002 |
| `dict/messages.json` (data, not counted in B) | Catalog entries `gate.text_capacity_invalid`, `gate.text_literal_exceeds_capacity`, `gate.text_capacity_exceeded` (if a compile-time note is needed), and the `print` fail-closed message if a new one is required (NR-2) |

`src/lexer.rs` changes are limited to the identifier-alias map; no new `TokenKind`, and `TypeStr` handling is unchanged (`TEKS`/`STRING` already lex to `TypeStr`).

### 3.2 Tests

- **New:** `tests/m13_owned_text.rs` (all PR-4 tests go here).
- **Mechanical fixtures (SR-1):** any existing test forced to change only because a new `TypeKind`, `ast::Type` or `DiagnosticCode` variant was added (for example the exhaustive matcher in `tests/cpb2_diagnostic_conformance.rs`). Separate commit, listed under `MECHANICAL` in the PR body. No assertion or logic change.

### 3.3 Research/evidence files

- `research/prototypes/m13_affine_probes/manifest.json`, `run.py`, `evidence.json`, `README.md`: define and evaluate C0-D-06, C0-D-07, C0-D-08 as in section 5.
- `research/prototypes/d1_failure_runtime/` : add one fixture `hosted_text_capacity_exceeded.ldx` and extend `run.sh` to observe exit 70 and `logicodex-rt:1002`.
- `research/prototypes/c0_corpus/` stays **frozen**; do not touch.

Any other file → stop condition 2.

---

## 4. Required tests (`tests/m13_owned_text.rs`)

Each test runs on the active source → HIR → `semantic_gate` → LLVM path. Native-run tests record observed exit codes.

1. **Capacity validation:** `STR[0]`, `STR[4097]` rejected (`TextCapacityInvalid`); `STR[1]`, `STR[4096]` accepted.
2. **Literal fit:** 8-byte literal into `STR[8]` accepted; 9-byte literal rejected (`TextLiteralExceedsCapacity`); a multi-byte UTF-8 literal is measured in bytes.
3. **Bilingual via lexer only:** source using `TEKS[16]`, `teks_panjang`, `teks_tambah`, `teks_sama` produces a token stream and HIR identical to the English spelling; the token lexemes after lexing are `text_len` / `text_append` / `text_eq`; `grep` of `src/hir.rs`, `src/semantic_gate.rs` and `src/codegen.rs` finds no Malay intrinsic name; a dictionary alias that collides with a keyword makes lexicon loading fail.
4. **Length:** `text_len` of `"hello"` in `STR[16]` returns 5 (native run, exit code 5).
5. **Append within capacity:** `"ab"` + `"cd"` in `STR[4]` → length 4 (native run).
6. **Append overflow, compile time:** literal `src` longer than N rejected.
7. **Append overflow, runtime:** hosted Linux x86_64 exits 70 with stderr `logicodex-rt:1002`; stderr closed (`2>&-`) still exits 70; freestanding IR contains the guard and `llvm.trap`.
8. **Equality:** equal contents with different N → true; different length → false; same length different byte → false.
9. **Move:** `LET b: STR[8] = a;` then reading `a` → `UseAfterMove`; branch-only move → `MoveFromMaybeMovedValue`.
10. **Return by value:** a function that builds an `STR[16]` and returns it compiles and runs; caller reads the expected length.
11. **Passing modes:** `UBAH` append mutates the caller's text; `AMBIL` moves it (caller read → `UseAfterMove`); moving out of a `let` text parameter → `MoveOutOfBorrowedParam`; `text_append(t, t)` → `InoutAliasConflict`; field as `dst` → `InoutArgumentNotLocal`.
12. **Propagation:** a struct with an `STR[8]` field is Affine (`LET q = p;` then reading `p` → `UseAfterMove`); a struct of only `I64` fields stays Copy.
13. **Layout:** size/alignment for N = 1, 3, 4, 8 at pointer sizes 4 and 8 match `align_to(4 + N, 4)` and LLVM DataLayout.
14. **Fail closed:** `print` of an `STR[N]` rejected at compile time; Wasm target with an `STR[N]` append rejected with the explicit message.
15. **Regression:** existing 1001 tests, all `PTR<T>`/FFI/raylib tests, D7 and affine tests pass unchanged; unsized `STR` literals behave exactly as before.

Freestanding object check: `nm -u` on a freestanding object using every intrinsic shows no new undefined symbol; no allocator or libc call (`memcpy` must be emitted as an LLVM intrinsic that does not lower to an external call, or as an inline loop; if LLVM emits an external `memcpy` symbol, stop and report).

---

## 5. Probe evaluation (exit gate)

| Probe | Definition for PR-4 | Expected |
|---|---|---|
| C0-D-06 scoped-reference-storage-return | Attempt (a) a struct field declared `UBAH`, (b) a return type `UBAH`, (c) storing an `UBAH` parameter into a struct field by move | (a)(b) parse-level rejection: passing modes exist only on parameters; (c) `MoveOutOfBorrowedParam`. Records that SCR holds by construction under D7 |
| C0-D-07 string-ownership-allocation | Build, move, append, return `STR[N]` values with no allocator | Accepted programs run with expected exit codes; use-after-move rejected; freestanding object has no allocator symbol |
| C0-D-08 array-capacity-overflow | Interpreted for Stage B as **text capacity overflow** (fixed arrays cannot grow; their overflow is index OOB, already covered by 1001) | Runtime append overflow → exit 70 + `logicodex-rt:1002` hosted; `llvm.trap` in freestanding IR |

C0-D-04 and C0-D-05 (regions) stay `DEFERRED` under D9. Each probe records source, sha256, expected, observed, 3 deterministic reruns, as in the existing probe schema.

---

## 6. Instructions to the PR-4 coding agent

1. Confirm NR-2 PR M1 is merged (entry gate). Rebase on latest `origin/main`; record SHA; re-verify every line reference in section 1.
2. Implement in this order, one commit each: (0) dictionary `identifiers` section + lexer alias map (NR-1); (a) types/AST/parser/layout; (b) `span.rs` codes + runtime ID; (c) `semantic_gate` (classification, capacity, intrinsics); (d) codegen (type, literal init, intrinsics, guard, generalised record); (e) mechanical fixtures (SR-1); (f) `tests/m13_owned_text.rs`; (g) probe and d1 runtime evidence.
3. Run the full `cargo test`; run the probe runner and `d1_failure_runtime/run.sh`; paste outputs.
4. PR body:

```markdown
Task: C8 (PR-4, D8 owned STR[N]) under A8-1   Agent: <name>
Baseline: <SHA>   Head: <SHA>
Files changed: <git diff --stat>
Source files: <n>/8 (10 expected under NR-1)   Source lines: <n>/600   q: <value>
NR-1 check: Malay spellings only in dict/core_map.json and src/lexer.rs: <yes/no + grep output>
MECHANICAL (SR-1): <file — forcing variant> or none
Tests run: <command> -> <pasted output>
Probes: C0-D-06 <status>, C0-D-07 <status>, C0-D-08 <status> (3 reruns each)
Runtime evidence: hosted 1002 exit/stderr; freestanding IR excerpt; nm -u result
New findings (not fixed): <ID, file:line>
Stop conditions hit: <none | detail>
Not claimed: M13 complete, Stage B closed, any DS/HG PASS, any performance result
```

### Stop conditions specific to PR-4 (in addition to D5–D9 and SR-1)

1. A Malay spelling is needed anywhere outside `dict/core_map.json` and `src/lexer.rs` (NR-1), or the lexer change needs a new `TokenKind`.
2. A user-visible generic, trait, or lifetime parameter becomes necessary for the intrinsics.
3. The freestanding object gains an undefined symbol (including external `memcpy`) or an allocator call.
4. The 1001 emergency record text or exit behaviour changes.
5. Unsized `STR` behaviour changes for any existing test or example.
6. Implementing `text_append` requires inout on fields or elements.

---

## 7. Instructions to the PR-4 reviewer (RV-4)

1. Re-run the full suite and `tests/m13_owned_text.rs` from a clean checkout; paste output.
2. Write one new runtime-overflow program not in the author's tests; observe exit 70 and `logicodex-rt:1002`; run it with `2>&-`.
3. Inspect freestanding IR for every intrinsic call: guard present, `llvm.trap` reachable, no external calls; run `nm -u` on the object.
4. Recompute layout by hand for N = 1, 7, 8 at both pointer sizes.
5. Diff the mechanical commit alone: only forced variant/arm additions.
6. Confirm `ownership_class` was extended, not duplicated, and that a Copy struct of `I64` fields remains Copy.
7. Confirm probe records (C0-D-06/07/08) contain observed outputs, not expectations copied as results.
8. NR-1: grep all changed files except `dict/core_map.json` and `src/lexer.rs` for `teks`, `panjang`, `tambah`, `sama` and any other Malay word in string literals; nothing may match outside `dict/` and `src/lexer.rs` alias tables (NR-1 + NR-2). New diagnostics must appear only as `dict/messages.json` entries. Lex one Malay-spelled program and confirm the emitted lexemes are English.

Verdict: reviewer, commit, **APPROVE** / **REQUEST CHANGES** / **BLOCK**, findings with file:line, tests re-run with output, confidence.

---

## 8. Authority and record

- This amendment fixes PR-4 scope and surface only. It does not change D5–D9, A7-1 or SR-1, and does not authorise merge, release, Stage B closure, or any DS/HG PASS.
- Unchanged invariants: `semantic_gate` is the sole meaning authority; HIR is canonical; LLVM is the sole production backend; no mandatory runtime in freestanding; `PTR<T>` and FFI behaviour unchanged.
- Recommended record: commit as `docs/governance/stage-b-memory-d8-amendment-a8-1.md` and add an `A8-1` entry to `amendments` in `docs/governance/stage-b-memory-owner-decisions-d5-d9.json` (docs-only change, may ride in the PR-4 branch as its first commit).
