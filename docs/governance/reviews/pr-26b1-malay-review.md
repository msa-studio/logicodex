# Malay Review PR-26b-1 (soundness and identity fixes)

Owner `adyabd79` approved in amendment A26b1-1 (Q26B1-4 and Q26B1-7) the Malay texts below. `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.

## Messages (Q26B1-4)

| Key | Malay |
|---|---|
| `semantic_gate.affine_across_actor_boundary` | `Ralat: Nilai bermilik jenis {type} tidak boleh merentas sempadan aktor ({boundary}); hanya nilai skalar yang dihantar mengikut nilai boleh merentas` |
| `semantic_gate.non_scalar_across_actor_boundary` | `Ralat: Nilai jenis {type} tidak boleh merentas sempadan aktor ({boundary}); hanya nilai skalar yang dihantar mengikut nilai boleh merentas` |

"aktor" is used, not "pelakon". Existing occurrences are unchanged.

## Labels (Q26B1-4, Q26B1-7)

| id | en | ms |
|---|---|---|
| `channel_send` | channel send | hantar saluran |
| `channel_try_send` | channel try-send | cuba-hantar saluran |
| `actor_capture` | actor capture | tangkapan aktor |
| `actor_capture_inout` | inout actor capture | tangkapan aktor inout |
| `integer` | integer | integer |
| `matching` | matching | sepadan |
| `numeric` | numeric | numerik |
| `text` | text | teks |
| `bool` | Bool | Bool |
| `fixed_array_non_text` | fixed array of non-text elements | tatasusunan tetap dengan unsur bukan teks |

## Label found by the inventory, pending owner confirmation (Q26B1-7 item 4)

| id | en | ms (proposed) |
|---|---|---|
| `integer_comparison` | integer comparison | perbandingan integer |

`semantic_gate` passed the English word `integer comparison` as the `expected` label of `binary_operand_types` for `< <= > >=`. "perbandingan" is not in the current `ms.json`, so the default approval ("reuses terms already present") does not apply. It is the term the earlier owner-reviewed `float_operation_unsupported` text used before A26a-1 changed that text to "Operasi". Owner to confirm or replace.

## Residuals (not changed)

`src/semantic.rs` is the protected legacy pass; its `expected: "numeric" | "Bool" | "matching"` literals are not catalog diagnostics and are unchanged. No `hir.rs` label value was found by the inventory.
