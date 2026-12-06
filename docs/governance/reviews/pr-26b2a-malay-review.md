# Malay Review PR-26b-2a (lowering gap gate migration)

Owner `adyabd79` approved in amendment A26b2-1 (Q26B2-7) the ten Malay texts below, verbatim. `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list. `semantic_gate.array_aggregate_position_unsupported` is conditional in A26b2-1 (only if a Q26B2-1 probe needs it) and is not in the catalog.

## Messages (Q26B2-7)

| Key | Malay |
|---|---|
| `semantic_gate.affine_array_by_value_unsupported` | `Ralat: Jenis tatasusunan tetap {type} mengandungi nilai bermilik dan tidak boleh dihantar atau dipulangkan mengikut nilai dalam Stage B; hantar dengan UBAH/INOUT` |
| `semantic_gate.array_literal_position_unsupported` | `Ralat: Literal tatasusunan hanya disokong sebagai penginisial tatasusunan tetap tempatan bertaip dalam Stage B; ikatkan kepada pemboleh ubah tempatan bertaip dahulu` |
| `semantic_gate.color_constructor_literal_only` | `Ralat: Color(r, g, b, a) memerlukan empat literal integer dalam julat 0..=255 dalam Stage B` |
| `semantic_gate.declaration_used_as_value` | `Ralat: `{name}` menamakan pengisytiharan, bukan nilai, dan tidak boleh digunakan sebagai nilai dalam Stage B` |
| `semantic_gate.dynamic_index_unavailable_on_target` | `Ralat: Pengindeksan tatasusunan dengan indeks bukan literal memerlukan semakan had masa larian, yang tindakan kegagalannya tidak ditakrifkan untuk kelas sasaran `{target}`; hanya Linux x86_64 berhos dan freestanding mentakrifkannya` |
| `semantic_gate.extern_signature_type_unsupported` | `Ralat: extern `{name}` menggunakan jenis {type}, yang tidak disokong oleh sempadan FFI dalam Stage B; tandatangan extern hanya membenarkan jenis Bool, integer, F32, F64 dan penuding` |
| `semantic_gate.print_owned_text_unavailable_on_target` | `Ralat: `print` bagi teks bermilik (STR[N]) tidak tersedia pada kelas sasaran `{target}`; ia hanya tersedia pada Linux x86_64 berhos` |
| `semantic_gate.struct_name_reserved` | `Ralat: Nama struct `{name}` dikhaskan bagi jenis Raylib terbina dalam pada Stage B; gunakan nama lain` |
| `semantic_gate.text_array_element_unsupported` | `Ralat: Tatasusunan teks bermilik (STR[N]) tidak disokong dalam Stage B` |
| `semantic_gate.text_operation_unavailable_on_target` | `Ralat: Intrinsik teks `{name}` memerlukan tindakan kegagalan masa larian, yang tidak ditakrifkan untuk kelas sasaran `{target}`; hanya Linux x86_64 berhos dan freestanding mentakrifkannya` |

Terminology follows the existing `semantic_gate` keys: "berhos", "bermilik", "tatasusunan tetap". No new Malay term is introduced. `Stage B`, `UBAH/INOUT`, `STR[N]`, `Color(r, g, b, a)`, `extern`, `FFI`, `Linux x86_64` and `freestanding` stay as written in the English text.

## Retired keys (Q26B2-7)

The nine former class-R `codegen.*` keys keep their English and Malay texts byte-identical and change only to class `retired`. They are listed with their successors in `retired_catalog_keys` of `docs/governance/stage-b-diagnostic-identities.json`. No Malay text was edited.

## Residuals (not changed)

No label ids were added. `dict/lang/ms.review.json` is not edited by this repair.

## Technical disposition: f2 per-function span

f2 per-function span: DECLINED — A26b2-2 §2 Accepted precision; per-function extern span is FUT/out of Stage B.

A26b2-2 authorizes a single shared whole-extern-block span for f1 and f2, beginning at `extern` and ending at the closing block token. The external-review request for a span on f2 at line 13 is out of scope for Stage B and is not actioned. No Malay text, source file or test file was changed for this disposition.
