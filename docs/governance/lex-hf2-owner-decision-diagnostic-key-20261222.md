# Owner decision — LEX-HF-2 diagnostic catalog key

**Decision ID:** `OD-LEX-HF2-KEY-01`
**Date drafted:** 2026-12-22
**Answers:** `OWNER-QUESTION-LEX-HF2-DIAGNOSTIC-KEY-20261222.md`
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `233397a0f5e85aafb8121849986ab39c0486195b` (LEX-HF-1R, PR #230)
**Extends:** `OD-LEX-BC-02` section 3.2
**Commit this file verbatim as:** `docs/governance/lex-hf2-owner-decision-diagnostic-key-20261222.md`, in the HF-2 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Sections 1 to 3, including the Malay text in section 1 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 13:31 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to add his signature and approval to this file |
| Scope of signature | This decision only. It does not merge any PR, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Answer: B

The proposed key is accepted. The messages are corrected.

```text
key:     semantic_gate.shift_count_out_of_range
code:    LiteralOutOfRange
class:   U
params:  count, type, max

English: Error: Shift count {count} is out of range for type {type}; the allowed range is 0 to {max}

Malay:   Ralat: Bilangan anjakan {count} di luar julat jenis {type}; julat yang dibenarkan ialah 0 hingga {max}
```

Reasons for the wording:

- "Bilangan" is the catalog's existing word for a count, as in `semantic_gate.function_argument_count_mismatch`. "Kiraan" is not used in the catalog.
- "di luar julat jenis {type}" matches `semantic_gate.literal_out_of_range`.
- "anjakan" follows the existing lexer spellings `anjak_kiri` and `anjak_kanan`.

## 2. How to apply it

- `{count}` is the literal as a signed value, so a negated literal shows as `-1`. `{max}` is the width minus 1: 7, 15, 31 or 63. `{type}` uses the existing `type_label`. Improving how that label prints is DF-7, not HF-2.
- Report one diagnostic only. If the literal does not fit the type, only the existing `semantic_gate.literal_out_of_range` appears. For example, `a << 300` with `a: I8` keeps its current result in `tests/numeric_contextual_width.rs`.
- The diagnostic needs a real source span: the count operand if its span is available, otherwise the shift expression.
- Tests check the code, key and parameters. They do not check the wording, except in a dedicated rendering test.
- Files: `dict/messages.json` and `dict/lang/ms.json`. This decision fixes the Malay text, so `dict/lang/ms.review.json` stays `REVIEWED` with nothing pending. Record it in `docs/governance/reviews/lex-hf2-malay-review.md`, following the PR-26b-4 example.
- In `stage-b-diagnostic-identities.json`, do not add this key to `catalog.keys`. That list records the keys at the freeze, and its test only checks that none disappears. The two new codes and runtime IDs from `OD-LEX-BC-02` section 2.3 are still added.
- IDs 1006 and 1007 need no user message key. At runtime they print only `logicodex-rt:<id>`, or trap.

If a repository test contradicts one of these points, the test decides. Follow it and note the deviation in the PR body. Do not weaken the test.

## 3. Standing rule for HF-2 and HF-3

To avoid stopping for each message, Awang may choose new catalog keys and draft both messages without a question when all of these are true:

- the directive already requires the diagnostic;
- the key follows the existing `<module>.<snake_case>` pattern, and no existing key fits;
- an existing `DiagnosticCode` is used;
- the Malay text uses words already in the catalog.

List each new key with its English and Malay text in a table in the PR body. The owner reviews the table before merging. Mark the Malay keys as pending in `ms.review.json` until then, and return the file to `REVIEWED` before merge.

Still ask when a new `DiagnosticCode`, a new Malay term or a change to an existing message is needed.

---

## 4. Next step

Continue HF-2 from the failing-test checkpoint `d6aa0fe`. All other rules in `OD-LEX-BC-02` sections 2.3, 3 and 4 and `OD-LEX-HF2-ENTRY-01` section 3 stay the same, including `mod_bc_baseline.sh verify` in the PR body.

*End of decision.*
