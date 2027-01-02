# Malay review: messages of DIAG-1

- Decision: the Owner, Mohamad Supardi Abdul (`msa-studio`), approved all Malay texts below, and points D1 to D3, without corrections on 2027-01-02 at 19:02 MYT (UTC+08:00).
  - D1: part A, and `LDX-0152` is retired with its number kept.
  - D2: part B, no internal milestone in a message.
  - D3: part C, plain words in the place of compiler language.
- Reviewed state: the texts below, before the code of `DIAG-1` was written. `dict/lang/ms.json` must contain them exactly.
- `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
- Scope: these texts only. A changed text needs a new approval.

**Base:** `main` `04b1007`. Each message was produced with the real compiler, except `LDX-0053`, `LDX-0063`, `LDX-0146` and one row that is marked. No number changes, and no parameter changes.

## A. Messages that are wrong today

| Code | New English | New Malay |
|---|---|---|
| `LDX-0170` | this program uses `{op}`; actors and channels need the actor profile: add `--profile actor` to the compile command | program ini menggunakan `{op}`; actor dan saluran memerlukan profil actor: tambah `--profile actor` pada arahan compile |
| `LDX-0114` | Error: Channel `{name}` is declared outside this actor; pass it to the actor as an argument | Ralat: Saluran `{name}` diisytiharkan di luar actor ini; hantar saluran itu kepada actor sebagai argumen |

Without a new text: `s.zz(1)` uses the text of `LDX-0093` (struct field not found) and no longer says that a function `s.zz` is missing; `sleep` is shown as `sleep`, not `logicodex_sleep`; `LDX-0152` can no longer appear and is marked as retired, with its number kept.

## B. Messages that name an internal milestone ("Stage B")

| Code | New English | New Malay |
|---|---|---|
| `LDX-0019` | Error: Fixed array type {type} contains owned values and cannot be passed or returned by value; pass it with UBAH/INOUT | Ralat: Jenis tatasusunan tetap {type} mengandungi nilai bermilik dan tidak boleh dihantar atau dipulangkan mengikut nilai; hantar dengan UBAH/INOUT |
| `LDX-0026` | Error: An array literal can only start a local variable with an array type; put it in a `let` first | Ralat: Literal tatasusunan hanya boleh memulakan pemboleh ubah tempatan berjenis tatasusunan; letakkan dalam `let` dahulu |
| `LDX-0053` | Error: Color(r, g, b, a) requires four integer literals in 0..=255 | Ralat: Color(r, g, b, a) memerlukan empat literal integer dalam julat 0..=255 |
| `LDX-0055` | Error: `{name}` names a declaration, not a value, and cannot be used as a value | Ralat: `{name}` menamakan pengisytiharan, bukan nilai, dan tidak boleh digunakan sebagai nilai |
| `LDX-0062` | Error: Extern function '{name}' cannot use owned text types (STR[N]) | (no change) |
| `LDX-0063` | Error: extern `{name}` uses type {type}, which cannot be passed to C; extern signatures allow only Bool, integer, F32, F64 and pointer types | Ralat: extern `{name}` menggunakan jenis {type}, yang tidak boleh dihantar kepada C; tandatangan extern hanya membenarkan jenis Bool, integer, F32, F64 dan penuding |
| `LDX-0071` | Error: channel operation `{op}` is not available; use `send` and `recv` | Ralat: operasi saluran `{op}` tidak tersedia; gunakan `send` dan `recv` |
| `LDX-0095` | Error: Struct name `{name}` is reserved for a built-in Raylib type; choose another name | Ralat: Nama struct `{name}` dikhaskan bagi jenis Raylib terbina dalam; gunakan nama lain |
| `LDX-0097` | Error: An array cannot hold STR[N] directly; put the text in a struct and make an array of that struct | Ralat: Tatasusunan tidak boleh menyimpan STR[N] secara terus; letakkan teks itu dalam struct dan bina tatasusunan struct tersebut |
| `LDX-0121` | Error: a channel cannot carry {type}; channels carry I64 messages only | Ralat: saluran tidak boleh membawa {type}; saluran hanya membawa mesej I64 |
| `LDX-0146` | Owned text types (STR[N]) cannot be passed to C | Jenis teks bermilik (STR[N]) tidak boleh dihantar kepada C |

## C. Messages in compiler language ("affine", "aggregate", "HIR")

| Code | New English | New Malay |
|---|---|---|
| `LDX-0020` | Error: This value may have been moved already on one of the paths to this point | Ralat: Nilai ini mungkin sudah dipindahkan pada salah satu laluan ke titik ini |
| `LDX-0021` | Error: This value was moved earlier and cannot be used here; use the variable that holds it now | Ralat: Nilai ini sudah dipindahkan dan tidak boleh digunakan di sini; gunakan pemboleh ubah yang memegangnya sekarang |
| `LDX-0031` | Error: This function does not own the parameter, so it cannot move it; take it with SINK | Ralat: Fungsi ini tidak memiliki parameter itu, jadi ia tidak boleh memindahkannya; terima parameter dengan SINK |
| `LDX-0032` | Error: This parameter is read-only; take it with UBAH/INOUT to change it | Ralat: Parameter ini baca sahaja; terima dengan UBAH/INOUT untuk mengubahnya |
| `LDX-0033` | Error: This parameter is read-only and cannot get a new value; take it with UBAH/INOUT | Ralat: Parameter ini baca sahaja dan tidak boleh diberi nilai baharu; terima dengan UBAH/INOUT |
| `LDX-0034` | Error: This function does not own the parameter, so it cannot return it; take it with SINK | Ralat: Fungsi ini tidak memiliki parameter itu, jadi ia tidak boleh memulangkannya; terima parameter dengan SINK |
| `LDX-0070` | Error: `{generic}` copies a value of type `T`, but `{instance}` uses a type that cannot be copied (not produced in the check) | Ralat: `{generic}` menyalin nilai berjenis `T`, tetapi `{instance}` menggunakan jenis yang tidak boleh disalin |
| `LDX-0085` | Error: One field or element that owns its value cannot be moved out alone; move the whole value, or copy the text with `text_copy` | Ralat: Satu medan atau elemen yang memiliki nilainya tidak boleh dipindahkan keluar secara berasingan; pindahkan keseluruhan nilai, atau salin teks dengan `text_copy` |
| (heading, no code) | The program has errors: | Program ini mempunyai ralat: |
