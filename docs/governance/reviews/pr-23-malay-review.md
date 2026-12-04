# Malay Review PR-23 (TF-1 native test framework)

- Owner: Ady (`adyabd79`)
- Decision: owner approval of the `MALAY-REVIEW` table with 3 corrections
- Source decision: A23-1 Q3, A23-4 M1
- Rows reviewed: 8
- Approved unchanged: 5
- Corrected: 3

## Corrections (exactly 3)

1. `cli.test_requires_hosted_linux`: `terhos` → `dihoskan`.
   Final: `` `logicodex test` menjalankan ujian secara natif dan hanya disokong pada Linux x86_64 dihoskan dengan sasaran natif ``
2. `cli.compile_test_only_file`: every `atur cara` → `program`.
   Final: `` fail ini mentakrifkan fungsi ujian tetapi tiada `main`; ia fail ujian, bukan program. Jalankan ujiannya dengan `logicodex test`. ``
3. `cli.test_root_defines_main`: every `atur cara` → `program`.
   Final: `` fail yang dijalankan dengan `logicodex test` tidak boleh mentakrifkan `main`; fail ujian bukan program. Gunakan `logicodex compile` untuk program yang mempunyai `main`. ``

## Approved unchanged

`cli.test_top_level_statement`, `cli.test_failures`, `cli.test_scratch_failed`, `cli.test_run_failed`, `cli.test_unexpected_exit` (as first drafted).

## Follow-up outside the 3 corrections

`cli.test_unexpected_exit` was approved as drafted, then its English and Malay wording were rewritten together under the owner technical fix (any started test process with a status other than 0 is `FAIL`, reported with its status) because the approved draft described the removed "expected 0 or 1" behaviour. The new Malay wording is an agent draft using the A20-1 glossary:
`` ujian `{name}` tidak keluar dengan status 0 (status {status}; isyarat dilaporkan sebagai 128 campur nombornya) ``

## Review result

`dict/lang/ms.json` carries the final text above; placeholders and code spellings are unchanged. `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
