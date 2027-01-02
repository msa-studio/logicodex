# Malay review: messages of SYN-2

- Decision: the Owner, Mohamad Supardi Abdul (`msa-studio`), approved the text of `LDX-0249` on 2027-01-02 at 20:18 MYT (UTC+08:00), and the other three texts on 2027-01-02 at 20:49 MYT. No corrections.
- Reviewed state: the texts below. `dict/lang/ms.json` must contain them exactly.
- In the other three texts only the sign of the range changed. `{sign}` in `LDX-0238` is `<` or `=`, as the program writes it.
- `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
- Scope: these texts only. A changed text needs a new approval.

| Code | Key | English | Malay |
|---|---|---|---|
| `LDX-0249` | `parser.range_end` | `..` needs to say where it ends: write `..<` to stop before the end, or `..=` to include the end | `..` perlu menyatakan di mana ia berakhir: tulis `..<` untuk berhenti sebelum hujung, atau `..=` untuk memasukkan hujung |
| (label) | `expected_range_in_loop` | '..<' or '..=' in the loop range | '..<' atau '..=' dalam julat gelung |
| `LDX-0237` | `semantic_gate.view_part_position` | Error: A part `[x..<y]` can be used only as an argument for a parameter of type `[]T` or `STR[]` | Ralat: Bahagian `[x..<y]` hanya boleh digunakan sebagai argumen untuk parameter berjenis `[]T` atau `STR[]` |
| `LDX-0238` | `semantic_gate.view_part_range` | Error: The part `[{start}..{sign}{end}]` is not valid for length {length} | Ralat: Bahagian `[{start}..{sign}{end}]` tidak sah untuk panjang {length} |
