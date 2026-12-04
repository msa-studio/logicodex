# Logicodex Stage B — Amendment A23-1: PR-23 Native Test Framework (TF-1) owner answers

**Date:** 2026-12-04
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `97d2791` (#172, PR-22 merged)
**Answers:** `pr23-clarification-request-20261204.md`
**Commit as:** `docs/governance/stage-b-pr23-amendment-a23-1.md` (first commit of `feat/stage-b-pr23-native-test-framework-20261204`)
**Status:** OWNER DECISION. Technical points decided on evidence; non-technical governance points use owner exceptions where stated. One cohesive PR under the size-exception process; two reviews if > 1,000 changed lines.

---

## 1. Facts checked at `97d2791`

- `lib/core/assert.ldx` provides `eq_i64`, `not_eq_i64`, `is_true`, `is_false`, all returning `1`/`0`; no aborting assert (Stage 0 by design).
- Keyword lookup is exact-match (`Lexicon::keyword`, `src/lexer.rs:450`). Uppercase canonical spellings come from `dict/core_map.json` (`expert`, `primary_ms`, `aliases`); lowercase English spellings (`function`, `begin`, `public`, …) come from the lexer default table (`src/lexer.rs` ~`699-760`). Lowercase Malay spellings are not registered for any keyword.
- No identifier named `test` was found in `lib/**/*.ldx` or `examples/*.ldx` (agent re-checks `tests/` fixtures).
- `nr2-message-classification.json` now has stable `anchor` objects **and** an informational `line` field (472 sites).

---

## 2. Decisions

### Q1 — Pass convention: **C1**

Use `core.assert` predicates as they are. Convention: **a test passes when its function returns `0`**.

```ldx
test function adds_two() -> I64 begin
    return core.assert.is_false(core.assert.eq_i64(1 + 1, 2));
end
```

The synthesized entry normalizes the result: `0` → process exit `0` (pass); **any non-zero value** → process exit `1` (fail). This removes the low-8-bit problem (e.g. `256` can never read as pass). No `lib/**` change. A clearer helper (e.g. `core.assert.check_eq_i64` returning 0 on pass) is FUT-41, not TF-1.

### Q2 — Allowlist: **approved, bounded to named files**

| Allowed | Purpose |
|---|---|
| `src/lexer.rs` | lowercase `test` in the default table (Q5) |
| `src/parser.rs`, `src/ast.rs` | `test function` grammar; `Stmt::TestFunction` |
| `src/hir.rs` | lower test functions to ordinary HIR functions + a test-entry list in module metadata; synthesize per-test entry |
| `src/main.rs` | `test` subcommand, `--grant`/manifest via existing `io_gate_for`, per-test build/run/report, explicit `run` rejection |
| `src/messages.rs` | only if a render helper is needed |
| `src/semantic.rs` (legacy), other `src/` files | **only** SR-2 forced exhaustive-match arms (display/reject) caused by `Stmt::TestFunction`; listed under `MECHANICAL-SRC` |
| `dict/core_map.json` | `TEST` / `UJI` token entry |
| `dict/messages.json`, `dict/lang/ms.json`, `dict/lang/ms.review.json` | new TF-1 messages (Q3) |
| `docs/governance/nr2-message-classification.json` | new sites with anchors; mechanical `line` refresh only (anchors, class, key of existing entries unchanged) |
| `docs/governance/stage-b-diagnostic-identities.json` | only if a new `DiagnosticCode` is added (prefer existing codes); registry rule from R2 §5.1 |
| `tests/**` | new `tests/native_test_framework.rs`, fixtures under `examples/tests/` or `tests/fixtures/tf1/`; SR-1 mechanical edits |
| `CHANGELOG.md` | SR-4 entry |

Protected (stop if needed): `semantic_gate`, `codegen`, `layout`, `lib/**`, `Cargo.toml`/`Cargo.lock`, master roadmap/plan, MOD-BC files, existing assertions.

**Why `semantic_gate` and `codegen` stay untouched:** test functions lower to ordinary HIR functions, and the synthesized entry is ordinary HIR (`if result == 0 return 0 else return 1`). `semantic_gate` validates them like any function; codegen emits them like any function. If either module needs a change, stop and report.

### Q3 — Malay review: **C3, with a fast path (owner exception)**

- New messages get an English template in `dict/messages.json` and a Malay draft in `dict/lang/ms.json`, written with the binding glossary (A20-1 §3.2).
- The PR body carries a `MALAY-REVIEW` table (key | English | Malay draft).
- **Fast path:** the owner approves the table in one pass on the draft PR. If the owner approves without corrections, the agent sets `ms.review.json` back to `REVIEWED`, `pending: []`, and records it in `docs/governance/reviews/pr-23-malay-review.md`. PR-23 does not merge with pending keys.
- The owner may also send the table for an assisted review before approving.

### Q4 — Test-file contract: **confirmed, with three additions**

1. Each test function becomes a separate synthesized entry; the runner builds and runs each one and reports `PASS`/`FAIL` per test name, plus a summary line; `logicodex test` exits `0` only if all tests pass, otherwise `1`.
2. A file with a user-defined `main` is rejected by the existing duplicate-definition rule (test files are not programs).
3. Top-level executable statements are rejected with a catalog-backed diagnostic.
4. Only test functions in the requested root file are discovered; imported modules may contain helpers but their tests are not run in TF-1.

Additions:

5. **Signature is fixed by grammar:** `test function <name>() -> I64` — no parameters, return type `I64`. Any other form is a parse error.
6. **Test functions are not callable:** they are not entered into the callable namespace, so a call to one fails with the existing `UnknownFunction`. They cannot be `public`.
7. **`check` and `compile` on a test file:** `check` type-checks test functions; `compile` rejects a file that has test functions but no `main` with a catalog diagnostic pointing to `logicodex test`. A file with no tests is unaffected.

### Q5 — Reserved spellings: **follow the existing keyword pattern**

Same mechanism as `function`/`FN`/`FUNGSI`:

- `dict/core_map.json`: `expert: "TEST"`, `primary_ms: "UJI"`;
- lexer default table: lowercase `test` (as for `function`, `begin`, `public`).

So `test`, `TEST` and `UJI` are equivalent; no lowercase Malay spelling (none exists for other keywords). NR-3 holds: Malay only in the dictionary/lexer tables. Before reserving, the agent greps `tests/`, `examples/`, `lib/` for identifiers named `test`/`TEST`/`UJI` and lists any renames needed (fixtures only, SR-1); a production-code rename → stop.

### Non-blocking proposals: **accepted**

- `Stmt::TestFunction` AST variant (not new fields on the function node).
- Reuse `io_gate_for` so `test` has the same grant defaults and manifest behaviour as `check`/`compile`.
- No `run` subcommand; add a negative CLI test that `logicodex run` is rejected.
- Keep one cohesive PR.

---

## 3. Required tests (`tests/native_test_framework.rs`)

1. Passing test → `PASS`, exit 0; failing test (`return 1`, and `return 256`) → `FAIL`, exit 1.
2. Mixed file (2 pass, 1 fail) → three result lines, summary, exit 1.
3. `core.assert` convention example passes; mismatched values fail.
4. File with `main` rejected; top-level statement rejected; wrong signature rejected; calling a test function → `UnknownFunction`; `public test function` rejected.
5. `compile` on a test-only file → diagnostic pointing to `logicodex test`; `check` passes it.
6. Imported module tests not executed; imported helper functions usable.
7. `test`, `TEST`, `UJI` spellings produce identical HIR (V2).
8. A test using `file_read_text` without grant → `IoCapabilityDenied`; with `--grant storage.read` or manifest grant → runs.
9. `logicodex run` rejected.
10. Freestanding/other targets: `logicodex test` on a non-hosted target is rejected with a catalog diagnostic (tests execute natively on hosted Linux x86_64 only).
11. NR-3 enforcement and identity freeze tests stay green.

---

## 4. Stop conditions

As listed in the request, plus: any need to change `semantic_gate`, `codegen`, `layout` or `lib/**`; a production identifier rename for the new keyword; a new `DiagnosticCode` that cannot be avoided without updating the registry in the same PR.

## 5. Future register

| ID | Item | Target |
|---|---|---|
| FUT-41 | `core.assert` helpers that return 0 on pass, and an aborting `std.assert` | C |
| FUT-23 | (existing) fixtures, filters, parallel runs, discovery across modules | D |
