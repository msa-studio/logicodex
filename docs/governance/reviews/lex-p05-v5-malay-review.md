# Malay review: LEX-BC P0-5 card V5 (writable text views)

- Decision: the Owner, Mohamad Supardi Abdul (`msa-studio`), approved the 2 Malay texts below without corrections on 2026-12-31 at 15:28 MYT (UTC+08:00).
- Reviewed state: the texts below, before card V5 was merged. `dict/lang/ms.json` must contain them exactly.
- `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
- Scope: these texts only. It accepts no card and does not close Stage 3.

| Code | Key | Malay | English |
|---|---|---|---|
| LDX-0240 | `semantic_gate.view_text_part_write` | Ralat: Bahagian teks tidak boleh ditulis; hantar seluruh teks itu | Error: A part of a text cannot be written; pass the whole text |
| LDX-0241 | `semantic_gate.view_text_replaced` | Ralat: Parameter `{name}` tidak boleh diberi nilai seluruhnya; guna `teks_salin({name}, ...)` | Error: Parameter `{name}` cannot be assigned as a whole; use `text_copy({name}, ...)` |
