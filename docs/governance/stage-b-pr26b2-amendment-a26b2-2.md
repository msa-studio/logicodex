# Logicodex Stage B — PR-26b-2a Span Decision (A26b2-2 draft)

**Date:** 2026-12-05
**Responds to:** `pr26b2-span-clarification-request-20261205.md` (Q26B2A-S1, Q26B2A-S2)
**Amends:** A26b2-1 (Q26B2-7 real-span requirement; authorized file scope)
**Verified against:** `origin/main = 6c97a4b` (re-fetched; the PR-26b-2a branch base `3752c02` is local and was not inspected)
**Status:** DRAFT FOR OWNER SIGNATURE. When signed, commit as `docs/governance/stage-b-pr26b2-amendment-a26b2-2.md` on the PR-26b-2a branch, before the span repair commit.

---

## 1. Correction to the request's premise

The request asks to change `src/hir.rs` only, "carrying the existing source span". **No source span exists to carry.** The span is already lost at the parser:

| Location | Fact |
|---|---|
| `src/ast.rs:103` | `Stmt::StructDecl { name, fields }` has no `span` field |
| `src/ast.rs:133` | `Stmt::ExternBlock { abi, functions }` has no `span` field |
| `src/parser.rs:205`, `:367` | Both are constructed without a span. `Stmt::Function` uses `Self::span_between(&start, &end)` (`:526`) |
| `src/hir.rs:1282`, `:1334` | The Stmt→ItemAst bridge therefore writes `Span::unknown()`; `Function` (`:1265`) passes its real `span` |
| `src/hir.rs:1973` → `semantic_gate.rs:1351`, `:388` | From there on the span already flows: `Spanned<HirItem>.span` → `check_struct_declaration(.., item.span)` and the extern loop's `item.span` |

So a `hir.rs`-only change cannot work. The smallest correct repair is **additive at the parser AST**, plus the two bridge lines in HIR. `semantic_gate.rs` needs **no** span change.

## 2. Q26B2A-S1 — AUTHORIZED, with corrected scope

Authorized: a mechanical, additive span repair. It follows the same pattern as the existing `Function`/`GenericFunction` span fields (PR #171 span recovery).

| File | Exact permitted change |
|---|---|
| `src/ast.rs` | Add `span: Span` (with a doc comment "Source span of the complete declaration.") to `Stmt::StructDecl` and `Stmt::ExternBlock`. Nothing else |
| `src/parser.rs` | At `:205` and `:367`, capture the start token (the struct/extern keyword) and the end token (closing `TAMAT`/`}`), and set `span: Self::span_between(&start, &end)`. No grammar, token or error-message change |
| `src/hir.rs` | `:1268`/`:1282`: bind `span` and use it instead of `Span::unknown()`. `:1301`/`:1334`: the same for `ExternBlock`. `:3404`: add `..` to the pattern. `:3975` (synthetic `StructDecl` from enum lowering): `span: Span::unknown()` |

**Not permitted:**

- `Stmt::EnumDecl` stays without a span (not requested).
- No `span` on `ExternFnDecl` / `ExternFnAst`. A per-function extern span would change node shape further.
- No change to `src/semantic.rs`, `fuzz/**`, HIR node shapes (`HirItem`, `HirStructDecl`, `HirExternFunction`), types, layout, lowering, acceptance, or any diagnostic predicate.

**Accepted precision:** an extern diagnostic points at the **whole `extern` block**, because `hir.rs:1798` gives every function in a block the block's span. The diagnostic already names the function (`{name}`), so this counts as a real span for the coverage gate. A per-function extern span is FUT and out of Stage B.

**Expected side effect (allowed, must be disclosed):** the existing diagnostics that read `item.span` on struct or extern items move from unknown to real spans. These are `semantic_gate.extern_owned_text_type`, `semantic_gate.extern_struct_by_value`, and every `check_struct_declaration` diagnostic. This is an improvement, not a semantic change. Any test that pins one of these as unknown must be updated to assert the real span, and the PR body must list each such test. No diagnostic may change code, key, class or text.

### Verification required

1. Each of `semantic_gate.struct_name_reserved` and `semantic_gate.extern_signature_type_unsupported` has a `tests/diag_span_coverage.rs` assertion. The asserted span must start on the `struct`/`extern` keyword line, not only be non-unknown.
2. The `diag_span_coverage` residual list (`BASELINE_MISSES`) does **not** grow. If any baseline residual becomes known, update its status line.
3. A normalized-output guard: parse and lower a fixture with a struct, an extern block (two functions) and an enum. The HIR item kinds, names, field types and extern signatures must be identical to `main`. Only `span` differs, and only on struct and extern items.
4. Full suite, `diag_identity_freeze`, `nr3_*`, catalog/identity tests, `lg001_array_by_value`, `lg_gate_target_agreement`: all green. Record the counts in the PR body.

### Stop conditions

- The parser change needs anything beyond capturing the start and end tokens. That includes a new token, a lookahead change, or a changed parse error.
- Any match on these variants outside the sites listed in §2 fails to compile. Current search: only `src/main.rs:1295/1298`, which uses `{ .. }` and is unaffected.
- Any diagnostic other than the span changes in code, key or text.

## 3. Q26B2A-S2 — NOT AUTHORIZED

No residual unknown spans for new PR-26b-2a keys. The A26b2-1 rule that every new key has a real span stands. The pre-existing `case01` residual is unaffected.

## 4. Amendment to the A26b2-1 file scope

Add to "Allowed" for **PR-26b-2a only**: `src/ast.rs` and `src/parser.rs`, limited to §2. "Lexer/parser semantics" stays protected. This amendment authorizes span capture only.
