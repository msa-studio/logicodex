# Malay review: LEX-BC P0-5 cards V1 and V2 (views)

- Decision: the Owner, Mohamad Supardi Abdul (`msa-studio`), approved the 13 Malay texts below on 2026-12-30 at 18:55 MYT (UTC+08:00).
- Reviewed state: `dict/lang/ms.json` at `e6d2ab4` (PR #293). The approval came after card V1 was merged (PR #292).
- LDX-0230 is approved with its new text, which card V2 introduced. The approval replaces the pending note in `lex-p05-v1-diagnostics.md`.
- `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
- Scope: these texts only. It accepts no card and does not close Stage 3.

| Code | Key | Malay | English |
|---|---|---|---|
| LDX-0224 | `semantic_gate.view_local` | Ralat: Pemboleh ubah tempatan tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi | Error: A local variable cannot have the type `{type}`; it is allowed only for a function parameter |
| LDX-0225 | `semantic_gate.view_field` | Ralat: Medan struct tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi | Error: A struct field cannot have the type `{type}`; it is allowed only for a function parameter |
| LDX-0226 | `semantic_gate.view_element` | Ralat: Elemen tatasusunan tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi | Error: An array element cannot have the type `{type}`; it is allowed only for a function parameter |
| LDX-0227 | `semantic_gate.view_payload` | Ralat: Nilai enum tidak boleh membawa jenis `{type}`; jenis ini hanya untuk parameter fungsi | Error: An enum value cannot carry the type `{type}`; it is allowed only for a function parameter |
| LDX-0228 | `semantic_gate.view_constant` | Ralat: Pemalar tidak boleh berjenis `{type}`; jenis ini hanya untuk parameter fungsi | Error: A constant cannot have the type `{type}`; it is allowed only for a function parameter |
| LDX-0229 | `semantic_gate.view_return` | Ralat: Fungsi tidak boleh memulangkan jenis `{type}`; pulangkan nilai, atau tulis ke dalam parameter `UBAH` | Error: A function cannot return the type `{type}`; return a value, or write it into an `INOUT` parameter |
| LDX-0230 | `semantic_gate.view_type_argument` | Ralat: Jenis `{type}` tidak boleh menjadi argumen jenis; jenis ini hanya untuk parameter fungsi | Error: The type `{type}` cannot be a type argument; it is allowed only for a function parameter |
| LDX-0231 | `semantic_gate.view_extern` | Ralat: Fungsi `extern` tidak boleh menggunakan jenis `{type}` | Error: An `extern` function cannot use the type `{type}` |
| LDX-0232 | `semantic_gate.view_function_value` | Ralat: Fungsi yang mempunyai parameter berjenis `{type}` tidak boleh digunakan sebagai nilai; panggil fungsi itu terus | Error: A function with a parameter of type `{type}` cannot be used as a value; call it directly |
| LDX-0233 | `semantic_gate.view_actor` | Ralat: Parameter actor tidak boleh berjenis `{type}`; hantar nilainya | Error: An actor parameter cannot have the type `{type}`; send the values instead |
| LDX-0234 | `semantic_gate.view_argument_temporary` | Ralat: Argumen {position} bagi `{name}` mesti disimpan dahulu, kerana fungsi membacanya terus di tempatnya; simpan dalam `BINA` | Error: Argument {position} of `{name}` must be stored first, because the function reads it in place; store it in a `let` |
| LDX-0235 | `semantic_gate.view_readonly` | Ralat: Parameter `{name}` hanya membaca data pemanggil dan tidak boleh diubah di sini | Error: Parameter `{name}` only reads the caller's data and cannot be changed here |
| LDX-0236 | `semantic_gate.text_argument_needs_view` | Ralat: Argumen {position} bagi `{name}` ialah teks {actual}, tetapi parameternya `STR`; isytiharkan parameter itu sebagai `STR[]` | Error: Argument {position} of `{name}` is a text of type {actual}, but its parameter is `STR`; declare the parameter as `STR[]` |
