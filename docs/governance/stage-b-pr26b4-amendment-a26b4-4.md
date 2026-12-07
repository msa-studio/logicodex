# Logicodex Stage B — PR-26b-4 Owner Addendum (A26b4-4): structural parser-error assertion

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed on the PR-26b-4 branch, directly after A26b4-3.
**Responds to:** `pr26b4-clarification-request-a26b4-4-20261207.md`
**Amends:** A26b4-3 §2 (assertion method only)
**Base:** `origin/main = d3de6f1` (static reading)

## 1. Fact: the parser error is already structured

The CLI prints only prose, but the library value is structured. `src/parser.rs` defines

```rust
pub enum ParseError {
    #[error("{}", render_pair("parser.expected_token", …))]
    Expected { expected: String, found: String, line: usize, column: usize },
    …
}
```

`Channel<Sender, Receiver, STR[8]>` fails at `self.consume(TokenKind::Greater, "'>' after message type")` (≈1160). The value is therefore `ParseError::Expected { expected: "'>' after message type", found: "[", line: 2, column: 42 }`, and its catalog key is fixed by the variant: `parser.expected_token` (class U, present in `dict/messages.json` and in the identity registry's catalog keys).

The P0 contract (A26b2-1 Q26B2-16) already requires assertions through the **library API**, not CLI prose. A26b4-3 §2's condition is met **without any source change**.

## 2. Decision: Option B, with an exact assertion boundary

Options A (parser-diagnostic plumbing) and C (defer) are rejected.

`P0-CHAN-01`, `STR[8]` case: a library-level test that lexes and parses the probe source through the public `logicodex` lexer and parser API and asserts **all** of the following:

1. The result is `Err(ParseError::Expected { .. })`. Match on the **variant**, not on text.
2. `expected == "'>' after message type"` and `found == "["`. These are structured fields, not rendered prose.
3. `line == 2` and `column == 42` (the real span).
4. **Key binding:** `err.to_string() == logicodex::messages::render_pair("parser.expected_token", &[("expected", …), ("found", …), ("line", …), ("column", …)])`, built from the same fields. This proves that the catalog key `parser.expected_token` renders the error, by comparing against the catalog rather than a hard-coded sentence.

If `render_pair` or the parser entry is not public, use the narrowest existing public path. If no public path exists, **stop and report**; adding visibility is not authorized here.

There is **no `DiagnosticCode`** for parse errors. That is pre-existing architecture (parse errors are `ParseError`, not `Diagnostic`) and is accepted. The P0 row records the code column as `ParseError::Expected (no DiagnosticCode, pre-existing)`.

## 3. `timeout_recv`, the same principle

`P0-CHAN-04` (`timeout_recv`) asserts `DiagnosticCode::UnknownFunction` and `template() == "hir.function_not_found"` through the library HIR-lowering API, not the CLI. The span is `Span::unknown()` (pre-existing, F-CHAN-TIMEOUT-001), and the row records it as such.

## 4. Contract confirmation (A26b4-3 unchanged)

1. `timeout_recv` stays rejected by the pre-existing `UnknownFunction` / `hir.function_not_found`; no new gate diagnostic.
2. `semantic_gate.channel_operation_unavailable` covers `try_send` and `try_recv` only.
3. Actor-parameter channel diagnostics use the whole `Stmt::Actor` span, starting on the actor keyword line.
4. The actor span carrier is limited to `src/ast.rs` (the `Stmt::Actor` field), `src/parser.rs` (the single construction site) and the `src/hir.rs` diagnostic path. `src/semantic.rs` and `src/tier2/**` stay protected.

## 5. File scope

No change from A26b4-3. A26b4-4 adds **no** source scope; it only defines test assertions.
