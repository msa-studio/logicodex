# Malay review: hardware variables, LDX-0243 to LDX-0245

- Decision: the Owner, Mohamad Supardi Abdul (`msa-studio`), approved the three Malay texts below without corrections on 2027-01-01 at 15:00 MYT (UTC+08:00).
- Reviewed state: the texts below, before PR #309 was merged. `dict/lang/ms.json` must contain them exactly.
- `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
- Scope: these texts only.

| Code | Key | Malay | English |
|---|---|---|---|
| LDX-0243 | `semantic_gate.hardware_type` | Ralat: Pemboleh ubah perkakasan tidak boleh berjenis `{type}`; guna jenis integer atau tatasusunan integer | Error: A hardware variable cannot have the type `{type}`; use an integer type or an array of integers |
| LDX-0244 | `semantic_gate.hardware_outside_zone` | Ralat: Pemboleh ubah perkakasan hanya boleh digunakan di dalam blok `ZON_PERKAKASAN MULA ... TAMAT;` | Error: A hardware variable can be used only inside a block `HW_ZONE begin ... end;` |
| LDX-0245 | `semantic_gate.hardware_place` | Ralat: Pemboleh ubah perkakasan hanya boleh dibaca atau diberi nilai di sini; salin nilainya ke dalam pemboleh ubah lain dahulu | Error: A hardware variable can only be read or assigned here; copy its value into another variable first |
