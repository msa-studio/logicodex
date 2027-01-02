# Malay review: dictionary messages of SYN-1

- Decision: the Owner, Mohamad Supardi Abdul (`msa-studio`), approved the three Malay texts below without corrections on 2027-01-02 at 13:23 MYT (UTC+08:00).
- Reviewed state: the texts below, before the code of `SYN-1` was written. `dict/lang/ms.json` must contain them exactly.
- `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
- Scope: these texts only. A changed text needs a new approval.

| Key | Malay | English |
|---|---|---|
| `lexer.dictionary_conflict` | kamus {path}: `{spelling}` sudah bermaksud {existing}, jadi ia tidak boleh bermaksud {requested}; pilih ejaan yang belum digunakan | dictionary {path}: `{spelling}` already means {existing}, so it cannot mean {requested}; choose a spelling that is not used yet |
| `lexer.dictionary_spelling` | kamus {path}: `{spelling}` bukan perkataan yang sah; mulakan dengan huruf atau `_`, kemudian guna huruf, digit dan `_` sahaja | dictionary {path}: `{spelling}` is not a word; begin with a letter or `_`, then use only letters, digits and `_` |
| `lexer.dictionary_target` | kamus {path}: `{spelling}` menunjuk kepada `{requested}`, yang tiada dalam bahasa ini | dictionary {path}: `{spelling}` points to `{requested}`, which the language does not have |
