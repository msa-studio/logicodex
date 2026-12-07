# Malay Review PR-26b-4 (channel message typing, A26b4-1)

Owner `adyabd79` fixed the two Malay texts below in amendment A26b4-1 section 2 (Templates), verbatim. They are applied unchanged to `dict/lang/ms.json`. `dict/lang/ms.review.json` is not edited by this change.

## Messages (A26b4-1 section 2)

| Key | Malay |
|---|---|
| `hir.channel_message_type_unsupported` | `Ralat: jenis mesej saluran {type} tidak disokong dalam Stage B; saluran hanya membawa mesej I64` |
| `semantic_gate.channel_operation_unavailable` | `Ralat: operasi saluran `{op}` tiada backend masa larian dalam Stage B; gunakan hantar dan terima yang menyekat` |

Terminology follows existing keys: "saluran" (channel), "masa larian" (runtime), "menyekat" (blocking). `Stage B`, `I64` and the `{op}` / `{type}` placeholders stay as written in the English text. No new Malay term is introduced and no existing text was edited.

## Residuals (not changed)

`timeout_recv` is rejected earlier, in HIR lowering, by the pre-existing `hir.function_not_found` (`UnknownFunction`); it lowers to the unregistered `logicodex_timeout_recv` (F-CHAN-TIMEOUT-001, accepted residual, Stage C). The `semantic_gate.channel_operation_unavailable` text is therefore shown for `try_send` and `try_recv` only (A26b4-3 section 1). No `timeout_recv` hir/gate change is made.
