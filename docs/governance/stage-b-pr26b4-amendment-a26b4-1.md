# Logicodex Stage B — PR-26b-4 Owner Amendment (A26b4-1): channel message typing (F-CHAN-TYPE-001)

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-pr26b4-amendment-a26b4-1.md`.
**Authority:** AUD-4 response §3, **corrected** by §1 below; `origin/main = d3de6f1` (static reading; `src/**` unchanged since `6854930`).

## 1. Facts that correct AUD-4 §3 ("gate only" is not possible)

1. **`Msg` is erased in HIR.** `hir.rs` ≈2900: `ast::Type::Channel { .. } => TypeAst::Named("i64")`. A channel local is an ordinary `I64` handle, and the gate never sees `Msg`.
2. **The runtime ABI carries `int64` only.** `runtime_actor.c`: `logicodex_channel_send(int64_t handle, int64_t value)` and `logicodex_channel_recv(int64_t, int64_t *out)`. HIR types `recv` as `I64` ("ABI-1 channels currently carry i64 payloads").
3. **`try_send`, `try_recv` and `timeout_recv` have no runtime definition.** Codegen calls `logicodex_channel_try_send`, `logicodex_channel_try_recv` and `logicodex_timeout_recv`, passing the channel **name** as an `i8*`, not the handle. `runtime_actor.c` defines only `spawn`, `spawn_ctx`, `join`, `channel_create`, `channel_send` and `channel_recv`. A program that uses them passes `check`, gets `cli.actor_runtime_unavailable` without a profile, and then fails at **link** with `--profile actor`. That is a latent **B-Q1 violation**; the PR-25 corpus has no such program.
4. `try_recv` encodes `Option` as `i64` with `0` meaning `None`, so `Some(0)` cannot be told apart. It is moot while (3) holds.

## 2. Decision: Stage B channels are `I64`-message only

1. **Declaration:** a `Channel<From, To, Msg>` type annotation with `Msg` ≠ `I64` is rejected, class U.
   - This needs HIR, because the AST type is only visible there. Add a lowering diagnostic at the point where the channel type annotation is lowered (`let` annotation and actor-capture parameter types). Use new key `hir.channel_message_type_unsupported` with params `type`, code `UnsupportedConstruct` (existing).
   - Unannotated `Channel::baru(N)` stays valid and is `I64`.
2. **Send:** in `semantic_gate`, the `ChannelSend` value must have type exactly `I64`. A26b3 Rule A applies, so an unsuffixed literal takes `I64`. Diagnostic: the existing `semantic_gate.implicit_integer_conversion` / `TypeMismatch` for an integer of another width; the existing binding mismatch key and code for a non-integer such as `F64`, `Bool` or text. No new key for send.
3. **`try_send`, `try_recv`, `timeout_recv`:** rejected in `semantic_gate`, class U, new key `semantic_gate.channel_operation_unavailable` with params `op`, code `UnsupportedConstruct`, because no runtime exists. This closes the latent B-Q1 hole. Implementing them is FUT (Stage C actor runtime), together with an `Option` encoding that is not ambiguous.
4. **Residual R-CHAN-1 (accepted):** the channel handle is an untyped `I64`. `lower_channel_ref` accepts any local, and a non-channel value gives runtime `INVALID_HANDLE`, not undefined behaviour. Typed handles need a channel `TypeKind` in `src/types.rs`, which is Stage C.

**Templates:**

| Key | Params | English | Malay |
|---|---|---|---|
| `hir.channel_message_type_unsupported` | `type` | `Error: channel message type {type} is not supported in Stage B; channels carry I64 messages only` | `Ralat: jenis mesej saluran {type} tidak disokong dalam Stage B; saluran hanya membawa mesej I64` |
| `semantic_gate.channel_operation_unavailable` | `op` | `Error: channel operation `{op}` has no runtime backend in Stage B; use blocking send and receive` | `Ralat: operasi saluran `{op}` tiada backend masa larian dalam Stage B; gunakan hantar dan terima yang menyekat` |

Every new key needs:

- a real-span entry in `diag_span_coverage`;
- a registry `catalog.keys` update and `key_count`;
- a Malay review note.

No new `DiagnosticCode`.

## 3. Evidence

1. **Probes before the change,** recorded in the PR body: `F64` and `I32` sent on a channel are accepted today, and a `try_recv` program fails at link with `--profile actor`.
2. **Native round-trip** (Linux x86_64, `--profile actor`): `I64` send and recv, including `0`, negative values, `i64::MAX` and `i64::MIN`.
3. **Rejections:**
   - `Msg` = `I32` / `F64` / `Bool` / `STR[8]`;
   - sending `I32`, `F64` and `Bool` values;
   - each of the three unavailable operations.
4. **B-Q1:** add inline actor programs that use every channel operation to the PR-25 inline corpus. Accepted ones must compile with `--profile actor`; rejected ones are rejected by `check`.
5. **P0 rows** `P0-CHAN-01..`. The `CHANGELOG.md` entry closes F-CHAN-TYPE-001 and records R-CHAN-1.
6. Corpus check: examples and tests that newly fail get the A26b3-1 Q26B3-6 mechanical-fix treatment. Tests that pinned acceptance of `try_*`/`timeout_recv` are SR-3 inverted, not deleted.

## 4. File scope

- **Allowed:**
  - `src/hir.rs` (channel type-annotation lowering diagnostic only);
  - `src/semantic_gate.rs`;
  - `dict/messages.json` and `dict/lang/ms.json` (the two keys);
  - `docs/governance/{stage-b-diagnostic-identities.json, nr2-message-classification.json}`;
  - `docs/governance/reviews/*`;
  - `docs/architecture/stage-b-p0-type-checking.md`;
  - `tests/**`; `CHANGELOG.md`; this record.
- **Protected:** `src/codegen.rs`, `src/types.rs`, `src/runtime/**`, `src/ffi*`, the parser and lexer, `fuzz/**`, `examples/**`, and authority and roadmap documents.

## 5. Stop conditions

1. The `Msg` annotation cannot be rejected without changing an AST or HIR node shape.
2. An example under `examples/**` uses a non-`I64` channel or a `try_*`/`timeout_recv` operation.
3. A runtime or codegen change turns out to be needed.
4. The B-Q1 suite fails after the change.
