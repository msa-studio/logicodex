# Malay Review PR-28c (F-ENTRY-001, `cli.compile_no_entry_point`)

- Owner: Ady (`adyabd79`)
- Decision: **PENDING** — not yet owner-reviewed or approved.
- Source instruction: A28-2 §5 / A28-3 §2 ("Use the English and Malay text in
  Start Package §5.3").
- Rows reviewed: 0 of 1 (owner has not reviewed this key yet).

## Why this is pending, not approved

A28-2 §5 instructs using the exact English/Malay text from a document named
"Start Package §5.3". That document could not be located in this
repository, in prior session history, or anywhere else reachable to the
implementation agent. This was raised as a clarification request
(`/home/msastudio/.hermes/cache/scratch/stage-b-clarifications/pr28c-fentry001-text-clarification-20261208.md`)
before this key was added.

Per this project's established practice for new catalog keys (draft text
first, Malay review as a follow-up in the PR's own review cycle — see
`pr-23-malay-review.md`, `pr-26a-malay-review.md`), the agent proceeded with
a draft rather than blocking the rest of PR-28c on an unanswered
clarification. **This file records that the text below is an agent draft,
not an owner-approved final.**

## Draft text (agent draft, pending owner confirmation)

- `cli.compile_no_entry_point`:
  - English: `` this file has no `main` function and no top-level
    statements; it compiles only with `--object-only`. ``
  - Malay: `` fail ini tiada fungsi `main` dan tiada pernyataan aras atas;
    ia hanya boleh dikompil dengan `--object-only`. ``

The Malay wording mirrors `cli.test_top_level_statement`'s existing
"pernyataan aras atas" phrasing (not "kenyataan peringkat atasan", an
earlier draft that was corrected during the PR-28c implementation review
for consistency with the sibling key).

## Action needed

Ady: confirm either (a) this draft text is acceptable as final, or (b)
supply the actual Start Package §5.3 text so this record can be corrected
to quote it verbatim and marked APPROVED.
