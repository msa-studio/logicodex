# Owner decision — LEX-HF-6: remove one NR-2 site

**Decision ID:** `OD-LEX-HF6-NR2-01`
**Date drafted:** 2026-12-23
**Answers:** the LEX-HF-6 owner question on `"alloc recv out"`
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `b64e66991b50dd1374aa9a2bbf05ac6ecad72861`. Your branch is not on the remote, so an equivalent change was built and tested on this base.
**Extends:** `OD-LEX-HF5-STORAGE-01` section 2.4
**Commit this file verbatim as:** `docs/governance/lex-hf6-owner-decision-nr2-site-20261223.md`, in the LEX-HF-6 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Section 1: choice A | **ACCEPT** |
| Section 2: successor baseline | **ACCEPT** |
| Section 3: standing rule for class `I` sites | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-23, 05:58 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to approve, including section 3 |
| Scope of signature | This decision only. It does not merge any PR, authorize the DF-14 fix, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 1. Choice A

Remove the `"alloc recv out"` entry of `emit_hir_channel_recv` from `docs/governance/nr2-message-classification.json`.

| Count | Before | After |
|---|---|---|
| `counts.total` | 530 | 529 |
| `counts.I` | 425 | 424 |
| `counts.per_file["src/codegen/expressions.rs"].I` | 61 | 60 |

- `counts.U`, `counts.R`, `m3` and every other text, class and anchor stay unchanged. Line repoints follow `OD-LEX-HF5-STORAGE-01` section 2.4.
- **Reason:** `OD-LEX-HF5-STORAGE-01` section 2.2 requires a helper that cannot fail, so the message has no source line. It was an internal compiler message, not a user diagnostic. The earlier decision missed this effect.
- Choice B is rejected. A changed helper signature would touch every caller to keep a message that cannot occur.

**Checked:** with choice A and the repoints, the full test suite gave 1,435 passed, 0 failed, 5 ignored on the base without your new tests.

## 2. Successor baseline

The four changed `ir` records in your question are approved as the LEX-HF-6 successor baseline.

An independent capture gave the same file: SHA-256 `db623b9eb28b4759d1f08f9ec266d32c0eac370a8436b2b2266693433efeceef`, 659 records, the same four records changed, field `stdout` only.

The committed `records.jsonl` must have this hash. A different hash is a stop.

## 3. Standing rule for LEX hotfixes

When an approved source change removes a class `I` message, or moves one, update its entry and the counts in the same PR and list it in the PR body. No owner question is needed.

Still ask when a change adds a message, alters the text or class of one, or touches any class `U` or `R` site.

## 4. Remaining work

Your list of five items is correct. For item 4, these programs were run before and after the change, with the same results:

| Program | Result |
|---|---|
| `SPAWN`, `recv` and `JOIN` in a loop, 3,000 turns | Correct |
| `SPAWN` in a loop, 20 turns, `recv` in a later loop | Correct |

Neither run shows that `SPAWN` in a very long loop is safe, because `__ctx_` is still reserved on every turn. State this limit in the PR body. Do not fix it in LEX-HF-6.

After the final `verify`, `make quick` and `make integrity`, open the PR. This decision does not authorize the merge.

*End of decision.*
