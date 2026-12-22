# Malay Review LEX-HF-2 (shift count range, OD-LEX-HF2-KEY-01)

The owner fixed the Malay text below in `OD-LEX-HF2-KEY-01` section 1, verbatim. It is applied unchanged to `dict/lang/ms.json`. `dict/lang/ms.review.json` stays `REVIEWED` with nothing pending and is not edited by this change.

## Messages

| Key | Malay |
|---|---|
| `semantic_gate.shift_count_out_of_range` | `Ralat: Bilangan anjakan {count} di luar julat jenis {type}; julat yang dibenarkan ialah 0 hingga {max}` |

Terminology follows existing keys: "Bilangan" (count), "di luar julat jenis" (out of range for type). "anjakan" follows the lexer spellings `anjak_kiri` and `anjak_kanan`. The `{count}`, `{type}` and `{max}` placeholders stay as written in the English text. No existing text was edited.

## Residuals (not changed)

`{type}` renders through the existing `type_label` (for example `Primitive(I8)`); that is DF-7. Runtime IDs 1006 and 1007 have no user message key.
