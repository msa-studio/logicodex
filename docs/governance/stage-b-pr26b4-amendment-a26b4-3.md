# Logicodex Stage B — PR-26b-4 Owner Addendum (A26b4-3): resolution of the A26b4-2 stops

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed on the PR-26b-4 branch, directly after A26b4-2.
**Responds to:** the agent's stop report after the A26b4-2 probes (Blockers 1, 3, 4)
**Amends:** A26b4-1 §2.3, §3 and §4 and A26b4-2 Blockers 1, 3 and 4, as stated below
**Base:** `origin/main = d3de6f1` (static reading)

## 1. Blocker 1: `timeout_recv` is already rejected. No new rejection.

**Fact:** `hir.rs` ≈3362 bridges `ast::Expr::TimeoutRecv` to an ordinary `ExprAst::Call` of `logicodex_timeout_recv`. `register_builtin_callables` (≈1056) registers only `print`, `logicodex_sleep` and `logicodex_yield`. So `resolve_unqualified_callable` fails, and HIR emits **`hir.function_not_found`** (`UnknownFunction`, class U). `check` therefore **already rejects** every `timeout_recv` program on `main`, and B-Q1 holds for it. `HirExprKind::ChannelTimeoutRecv` is not reachable from source; only HIR built directly by library callers can contain it.

**Decision:**

- The `timeout_recv` HIR change stays **reverted**. No gate arm is added for it.
- `semantic_gate.channel_operation_unavailable` is emitted for **`try_send` and `try_recv` only**.
- `P0-CHAN-04` asserts, for `timeout_recv`, code `UnknownFunction` and key `hir.function_not_found`. Probe first and record whether the span is real or unknown. It is a pre-existing diagnostic, so the A26b2-1 new-key span rule does not apply.
- Record **F-CHAN-TIMEOUT-001 (accepted residual, Stage C):** the rejection message names an internal symbol, its span may be unknown, and `HirExprKind::ChannelTimeoutRecv` is dead in the gate and codegen. The fix belongs with the Stage C actor runtime.
- The A26b4-2 Blocker 2 table: `timeout_recv` → HIR (pre-existing) → `hir.function_not_found`.

## 2. Blocker 3: `STR[8]`. A26b4-2 option (a) applies, and no parser change is needed

**Fact:** `Channel<A, B, STR[8]>` is rejected by the **parser** ("expected '>' after message type", real span 2:42) before HIR. That is exactly A26b4-2 option (a): an existing rejection with a real span that fires first.

**Decision:**

- Make no parser or AST change.
- `P0-CHAN-01` asserts, for the `STR[8]` case, the parser's code and catalog key, matched structurally (no prose matching), plus the real span.
- If that parser error has **no** catalog key or code, so it cannot be asserted structurally, **stop and report**.
- The `I32`, `F64` and `Bool` cases still assert `hir.channel_message_type_unsupported`.

## 3. Blocker 4: actor-parameter span. A bounded span carrier is authorized

**Fact:** `ast::Stmt::Actor { name, params, body }` and `ast::Param` carry no span, so top-level actor-parameter channel diagnostics inherit `Span::unknown()`.

**Decision:** an additive span carrier on **`Stmt::Actor` only**, following the precedent of A26b2-2 (struct and extern spans).

| File | Exact permitted change |
|---|---|
| `src/ast.rs` | Add `span: Span` ("Source span of the complete actor declaration.") to `Stmt::Actor`. **No** span on `Param` |
| `src/parser.rs` | At the single `Stmt::Actor` construction (≈584), capture the start token (the actor keyword) and the end token (the closing token) and set `span: Self::span_between(&start, &end)`. No grammar, token or error change |
| `src/hir.rs` | ≈1345: bind `span` and use it as the span of the channel-parameter diagnostic for that actor's parameters. Other `Stmt::Actor` patterns use `..` and stay unchanged |

- `src/semantic.rs` and `src/tier2/**` must **not** be edited; their patterns use `..`.
- If any other match fails to compile, **stop**.
- **Accepted precision:** the diagnostic points at the whole actor declaration. It names the parameter type through `{type}`. A per-parameter span is FUT.
- **Side effect (disclose):** other actor diagnostics that read the item span may gain real spans. List any test that changes. Codes, keys and texts must not change.
- **Evidence:**
  - `diag_span_coverage` asserts the actor-parameter case starts on the actor keyword line;
  - a normalized-output guard: lowered HIR for a fixture with an actor that takes a channel parameter is identical to `main` apart from spans.

## 4. File scope delta

Added: `src/ast.rs` and `src/parser.rs`, limited to §3. Everything else follows A26b4-1 §4. `src/semantic.rs`, `src/tier2/**`, codegen, runtime and `src/types.rs` stay protected.

## 5. Next

Apply A26b4-2 Blocker 2 and Blocker 5 unchanged. Then run focused tests, the B-Q1 re-check, `make quick`, `make integrity`, and the delta re-review with the same reviewer. The delta packet must cite A26b4-2 **and** A26b4-3.
