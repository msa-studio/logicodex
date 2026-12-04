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

## Wording update under the owner review instruction

`cli.test_unexpected_exit` was one of the five unchanged keys. Under the owner technical review instruction (any started test process with a status other than 0 is `FAIL`, reported with its status), the owner instructed that its English and Malay wording be updated to describe any non-zero or termination status. The final wording below is owner-approved under that review instruction; it is not an agent draft and is not one of the 3 corrections:

- English: `` test `{name}` did not exit with status 0 (status {status}; a signal is reported as 128 plus its number) ``
- Malay: `` ujian `{name}` tidak keluar dengan status 0 (status {status}; isyarat dilaporkan sebagai 128 campur nombornya) ``

The other four approved-unchanged keys (`cli.test_top_level_statement`, `cli.test_failures`, `cli.test_scratch_failed`, `cli.test_run_failed`) are untouched.

## Review result

`dict/lang/ms.json` carries the final text above; placeholders and code spellings are unchanged. `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
