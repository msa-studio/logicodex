# Malay review: messages of SYN-3

- Decision: the Owner, Mohamad Supardi Abdul (`msa-studio`), approved the three Malay texts below without corrections on 2027-01-02 at 22:02 MYT (UTC+08:00).
- The approval showed `{word}` without backticks. The drafting assistant added them, as in every other message that shows a word of a program, and named this to the Owner when the patch was handed over.
- Reviewed state: the texts below. `dict/lang/ms.json` must contain them exactly.
- `dict/lang/ms.review.json` stays `REVIEWED` with an empty `pending` list.
- Scope: these texts only. A changed text needs a new approval.

| Code | Key | English | Malay |
|---|---|---|---|
| `LDX-0250` | `lexer.xor_sign` | `^` is not an operator; write `xor` for bitwise XOR | `^` bukan operator; tulis `xor` untuk XOR bit |
| `LDX-0251` | `lexer.xor_assign_sign` | `^=` is not an operator; write `x = x xor y` | `^=` bukan operator; tulis `x = x xor y` |
| `LDX-0252` | `parser.word_as_name` | `{word}` is a word of the language, so it cannot be a name; choose another name | `{word}` ialah perkataan dalam bahasa ini, jadi ia tidak boleh menjadi nama; pilih nama lain |
