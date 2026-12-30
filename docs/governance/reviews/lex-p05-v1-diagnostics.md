# Card V1: diagnostics for views

**Answers the owner question of 2026-12-30:** option 2, additive codes. `OD-LEX-BC-P05-01` section 3.1 and the RFC (P0-5, "Each forbidden position has its own message"; section 6.4) already require it.

## 1. Codes and texts

`{type}` is the type as the user wrote it, for example `[]I64`. Each English text starts with `Error: ` and each Malay text with `Ralat: ` in the catalogue.

| Code | Key, after `semantic_gate.` | English | Malay |
|---|---|---|---|
| LDX-0224 | `view_local` | A local variable cannot have the type `{type}`; it is allowed only for a function parameter | Pemboleh ubah tempatan tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi |
| LDX-0225 | `view_field` | A struct field cannot have the type `{type}`; it is allowed only for a function parameter | Medan struct tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi |
| LDX-0226 | `view_element` | An array element cannot have the type `{type}`; it is allowed only for a function parameter | Elemen tatasusunan tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi |
| LDX-0227 | `view_payload` | An enum value cannot carry the type `{type}`; it is allowed only for a function parameter | Nilai enum tidak boleh membawa jenis `{type}`; jenis ini hanya untuk parameter fungsi |
| LDX-0228 | `view_constant` | A constant cannot have the type `{type}`; it is allowed only for a function parameter | Pemalar tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi |
| LDX-0229 | `view_return` | A function cannot return the type `{type}`; return a value, or write it into an `INOUT` parameter | Fungsi tidak boleh memulangkan jenis `{type}`; pulangkan nilai, atau tulis ke dalam parameter `UBAH` |
| LDX-0230 | `view_type_argument` | The type `{type}` cannot be a type argument; use the type of its elements | Jenis `{type}` tidak boleh menjadi argumen jenis; gunakan jenis elemennya |
| LDX-0231 | `view_extern` | An `extern` function cannot use the type `{type}` | Fungsi `extern` tidak boleh menggunakan jenis `{type}` |
| LDX-0232 | `view_function_value` | A function with a parameter of type `{type}` cannot be used as a value; call it directly | Fungsi yang mempunyai parameter berjenis `{type}` tidak boleh digunakan sebagai nilai; panggil fungsi itu terus |
| LDX-0233 | `view_actor` | An actor parameter cannot have the type `{type}`; send the values instead | Parameter actor tidak boleh berjenis `{type}`; hantar nilainya |
| LDX-0234 | `view_argument_temporary` | Argument {position} of `{name}` must be stored first, because the function reads it in place; store it in a `let` | Argumen {position} bagi `{name}` mesti disimpan dahulu, kerana fungsi membacanya terus di tempatnya; simpan dalam `BINA` |
| LDX-0235 | `view_readonly` | Parameter `{name}` only reads the caller's data and cannot be changed here | Parameter `{name}` hanya membaca data pemanggil dan tidak boleh diubah di sini |

## 2. Rules

- **Rust identity:** one additive `DiagnosticCode::ViewPositionForbidden` for LDX-0224 to LDX-0233, as RFC section 6.4 names it. LDX-0234 uses the existing `UnsupportedConstruct`. LDX-0235 uses the identity that LDX-0199 uses; the text of LDX-0199 advises a copy into a `let`, which a view does not allow. Update the identity registry and the freeze test in this card.
- **Outermost position wins.** `[[]I64; 2]` is an element, `Option<[]I64>` a type argument, `struct S begin a: [[]I64; 2]; end` an element. One error for one written type.
- **Written function types:** `FN([]I64) -> I64` gives LDX-0232, the same as a function used as a value.
- **Generics:** a type argument that would be a view gives LDX-0230 in every instance, also when it is inferred.
- **Position:** the smallest position that RFC section 6.5 allows. Do not add spans to types.
- **Existing codes stay for the rest:** LDX-0021 for a root that a later argument moved; runtime ID 1001 for an index out of range.
- **Not in V1 yet:** `UBAH []T`, `STR[]` and a part `a[x..y]`. `UBAH []T` keeps LDX-0115 until V4. `STR[]` and parts keep the errors of today until V2 and V3. Do not add texts for them now.
- **V2 to V5 reuse** LDX-0224 to LDX-0235 for `STR[]` and `UBAH` views.
- If one of these positions already has an earlier error that is clear, such as a grammar error, keep that error and list it in the PR. Remove the code from the table instead of adding one that no program can reach.

*The Malay texts need the Owner's approval before merge. Implementation may start with them.*
