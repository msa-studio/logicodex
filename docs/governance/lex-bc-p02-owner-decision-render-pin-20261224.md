# Owner decision — P0-2: re-pin of `render_pins.json` in the corpus manifest

**Decision ID:** `OD-LEX-BC-P02-03`
**Date drafted:** 2026-12-24
**Answers:** `OWNER-QUESTION — LEX-BC Stage 1 CARD 2 / P0-2 PR 2a split` (corpus drift, 2026-12-24)
**Addressed to:** implementation agent (Awang)
**Base checked:** `21e8dd9ee67b562549ff23284d93d09c8fcb1ae5` (`main` after PR #244)
**Extends:** `OD-LEX-BC-P02-02`, sections 4 and 6
**Commit this file verbatim as:** `docs/governance/lex-bc-p02-owner-decision-render-pin-20261224.md`, in the current PR 2a slice

## Owner approval

| Item | Owner entry |
|---|---|
| Section 1: option A | **ACCEPT** |
| Section 2: allowed changes and proof | **ACCEPT** |
| Section 3: message text | **ACCEPT** |
| Section 4: standing rule for the rest of P0-2 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-24, 10:54 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve |
| Scope of signature | This decision only. It does not merge any PR or authorize Stage 2, Stage 3 or P0-5. |

---

## 1. Answer: option A

The two sections conflict, and the error is in the decision, not in your work. "Nothing else in the harness or the corpus changes" was written for the harness change. It did not consider that a corrected message moves its own pin. Section 6 stands, and the re-pin is allowed.

`render_pins.json` is a support file and no record refers to it. `OD-MOD-BC-LV2-RETIREMENT-01`, section 5, already allowed the same re-pin of the same file. Option B would leave a message that is no longer true.

---

## 2. Allowed changes and proof

| File | Allowed change |
|---|---|
| `dict/messages.json`, `dict/lang/ms.json` | the text of `hir.module_unsupported_construct` |
| `tests/fixtures/nr3_m2/render_pins.json` | `ms` and `en` of that one pin |
| `research/mod_bc/baseline/corpus.json` | `bytes` and `sha256` of the `render_pins.json` row |
| `research/mod_bc/baseline/env.json` | `corpus_manifest_sha256` only |
| `research/mod_bc/baseline/digest.json` | regenerated with the unchanged `digest_json` function |

`records.jsonl`, `perf.json`, `corpus-spec.json`, `harness-lock.json` and every harness file stay byte-identical. Do not run `mod_bc_baseline.sh record`: it measures performance again and rewrites `perf.json`. Update the three manifest files directly, and let `verify` prove them.

Put the three manifest files in their own commit. In the PR body, show the diff of the baseline directory and the `verify` result, which already captures twice. No `baseline-history` entry is needed, because no record changes.

**Checked:** these exact changes were applied to the base with the text in section 3. `verify` passes, and the full test suite gives 1,559 passed and 0 failed.

---

## 3. Message text

When imported modules accept structs and plain enums:

| Language | Text inside the brackets |
|---|---|
| English | imported modules currently support `function`, `struct` and plain `enum` definitions; generic declarations, extern and actor are not built yet |
| Malay | modul yang diimport setakat ini menyokong takrifan `function`, `struct` dan `enum` biasa; pengisytiharan generik, extern dan aktor belum dibina |

The rest of the message does not change. If a slice accepts structs but not plain enums yet, name only what that slice accepts.

---

## 4. Standing rule for the rest of P0-2

The same re-pin is allowed without a question in every later P0-2 PR, 2b and `const` included, when all of these hold:

- the PR changes a message whose text became untrue because of that PR;
- only that message's pins change in `render_pins.json`;
- section 2 is met, except that `records.jsonl` follows section 4 of `OD-LEX-BC-P02-02` in 2b.

A change to any other corpus row, or to `corpus-spec.json`, is still a stop.

*End of decision.*
