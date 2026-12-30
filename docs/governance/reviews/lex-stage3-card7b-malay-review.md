# Malay review: LEX-BC Stage 3 card 7b (`logicodex tool`)

- Decision: the Owner, Mohamad Supardi Abdul (`msa-studio`), approved all 13 Malay texts below without corrections on 2026-12-30 at 09:58 MYT (UTC+08:00).
- Reviewed state: `dict/lang/ms.json` at `5315ad1` (merge of PR #287). The approval came after that merge.
- `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
- Scope: these texts only. It accepts no card and does not close Stage 3.

## Messages

| Code | Malay | English |
|---|---|---|
| LDX-0216 | cara guna: {usage} | usage: {usage} |
| LDX-0217 | alat `{name}` tidak dikenali | unknown tool `{name}` |
| LDX-0218 | `logicodex tool list` tidak menerima perkataan lain | `logicodex tool list` takes no other word |
| LDX-0219 | argumen alat tidak boleh mengandungi penghujung baris | an argument of a tool cannot contain a line end |
| LDX-0220 | argumen bagi `{name}` lebih panjang daripada {limit} bait | an argument of `{name}` is longer than {limit} bytes |
| LDX-0221 | folder atau fail sementara {path} tidak dapat dibuat: {error} | cannot create the temporary folder or file {path}: {error} |
| LDX-0222 | alat yang dibina {path} tidak dapat dimulakan: {error} | cannot start the built tool {path}: {error} |
| LDX-0223 | `logicodex tool` memerlukan hos Linux x86_64 | `logicodex tool` requires hosted Linux x86_64 |

## Help texts

### cli.tool_list

```text
Alat lalai (logicodex tool NAMA ARGUMEN):

sort FAIL [NOMBOR]
    isih nombor dalam fail, atau cari satu nombor
count FAIL
    kira berapa kali setiap baris yang berbeza muncul dalam fail
tolerance FAIL MIN MAKS
    semak bacaan perpuluhan dalam fail berbanding had
bytes FAIL
    tunjuk saiz, bilangan baris, jumlah bait dan CRC-32 fail

Had: FAIL 4096 bait; NOMBOR, MIN dan MAKS 64 bait; satu baris yang dibaca oleh sort, count atau tolerance 4096 bait; sort 10,000 nombor; count 1,000 baris berbeza, setiap satu paling panjang 64 bait.

Kod keluar logicodex tool:
  0  selesai
  1  tolerance: ada nilai yang gagal atau baris yang tidak sah
  2  argumen salah atau tiada, atau alat tidak dikenali
  3  fail tidak ditemui, atau tiada kebenaran
  4  fail bukan teks UTF-8
  5  ralat membaca atau menulis
  6  had alat telah dicapai
  7  sort: ada baris yang bukan nombor
  8  alat tidak dapat dibina atau dimulakan
  128+n  alat ditamatkan oleh isyarat n

Bantuan satu alat: logicodex tool NAMA --help
```

### cli.tool_help_sort

```text
logicodex tool sort FAIL [NOMBOR]

Mencetak nombor dalam FAIL mengikut tertib, satu nombor tanpa tanda pada setiap baris (paling besar 18446744073709551615). Dengan NOMBOR, mencetak kedudukan pertamanya, atau `not found`.

Had: 10,000 nombor; 4096 bait bagi setiap baris dan bagi FAIL; 64 bait bagi NOMBOR.

Kod keluar:
  0  selesai
  2  argumen salah atau tiada
  3  fail tidak ditemui, atau tiada kebenaran
  4  fail bukan teks UTF-8
  5  ralat membaca atau menulis
  6  had alat telah dicapai
  7  ada baris yang bukan nombor
  8  alat tidak dapat dibina atau dimulakan
  128+n  ditamatkan oleh isyarat n
```

### cli.tool_help_count

```text
logicodex tool count FAIL

Mencetak setiap baris yang berbeza dalam FAIL selepas bilangan kemunculannya, mengikut tertib kemunculan pertama.

Had: 1,000 baris berbeza; 64 bait bagi setiap baris; 4096 bait bagi FAIL.

Kod keluar:
  0  selesai
  2  argumen salah atau tiada
  3  fail tidak ditemui, atau tiada kebenaran
  4  fail bukan teks UTF-8
  5  ralat membaca atau menulis
  6  had alat telah dicapai
  8  alat tidak dapat dibina atau dimulakan
  128+n  ditamatkan oleh isyarat n
```

### cli.tool_help_tolerance

```text
logicodex tool tolerance FAIL MIN MAKS

Membaca satu nombor perpuluhan pada setiap baris FAIL, paling banyak 3 tempat perpuluhan, lalu mencetak total, pass, fail, invalid, lowest dan highest.

Had: 4096 bait bagi setiap baris dan bagi FAIL; 64 bait bagi MIN dan MAKS.

Kod keluar:
  0  selesai, tiada nilai gagal dan tiada baris tidak sah
  1  selesai, sekurang-kurangnya satu nilai gagal atau satu baris tidak sah
  2  argumen salah atau tiada
  3  fail tidak ditemui, atau tiada kebenaran
  4  fail bukan teks UTF-8
  5  ralat membaca atau menulis
  6  had alat telah dicapai
  8  alat tidak dapat dibina atau dimulakan
  128+n  ditamatkan oleh isyarat n
```

### cli.tool_help_bytes

```text
logicodex tool bytes FAIL

Mencetak bytes, lines, jumlah bait modulo 256, dan CRC-32 bagi FAIL, iaitu fail teks UTF-8.

Had: 4096 bait bagi FAIL. Saiz fail tidak dihadkan oleh alat ini.

Kod keluar:
  0  selesai
  2  argumen salah atau tiada
  3  fail tidak ditemui, atau tiada kebenaran
  4  fail bukan teks UTF-8
  5  ralat membaca atau menulis
  8  alat tidak dapat dibina atau dimulakan
  128+n  ditamatkan oleh isyarat n
```
