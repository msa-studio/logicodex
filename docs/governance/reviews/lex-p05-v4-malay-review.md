# Malay review: LEX-BC P0-5 card V4 (writable array views)

- Decision: the Owner, Mohamad Supardi Abdul (`msa-studio`), approved the Malay text below without corrections on 2026-12-31 at 03:34 MYT (UTC+08:00).
- The text replaces the one approved for LDX-0234 in `lex-p05-v1-v2-malay-review.md`. One word changes, because a view can now write: "membacanya" becomes "menggunakannya".
- Reviewed state: the text below, before card V4 was merged. `dict/lang/ms.json` must contain it exactly.
- `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
- Scope: this text only. It accepts no card and does not close Stage 3.

| Code | Key | Malay | English |
|---|---|---|---|
| LDX-0234 | `semantic_gate.view_argument_temporary` | Ralat: Argumen {position} bagi `{name}` mesti disimpan dahulu, kerana fungsi menggunakannya terus di tempatnya; simpan dalam `BINA` | Error: Argument {position} of `{name}` must be stored first, because the function uses it in place; store it in a `let` |
