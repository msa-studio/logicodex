# Logicodex Stage B — DOC-1 Owner Amendment (A-DOC1-1): authority and README fact refresh

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-doc1-amendment-a-doc1-1.md`.
**Authority:** AUD-4 response §4 (AUD4-01/02); `origin/main = 6854930`.

## Scope (fact correction only; no decision or rule text changes)

1. `docs/architecture/current-authority.md`:
   - Correct every track status line to match the merged PRs in `CHANGELOG.md` (through #180). Each corrected line cites its PR number(s).
   - Verified stale on `6854930`: lines 208–210 (Generics, I/O, Numerics "not started").
   - Find and correct every other "not started", "planned" or "pending" line that `CHANGELOG.md` contradicts.
2. `README.md`:
   - Replace the hand-written test count (line 65, "229 passing") with a pointer to CI. Do not write any new number.
   - Correct the float and I/O limitation lines to the merged state (F32/F64 arithmetic and comparisons #175; hosted Linux file/console I/O).
   - Add **no** capability scores or maturity claims. PR-30 owns the generated maturity section.
3. Document **OBS-ENTRY-1**: native `compile` links an executable unless `--object-only`; freestanding and wasm emit an object or module and never link. Put it in the CLI/compile usage section of `README.md`, or in the doc it points to.
4. Record **F-ENTRY-002** in the README's known-limitations list: `utama` is not an entry point; use `main` or top-level statements. Correct `examples/poc/03-native/README.md` to say the same. That file's `.ldx` is **not** changed; PR-28 owns it.

## File scope

- **Allowed:** `docs/architecture/current-authority.md` (status and fact lines only), `README.md`, `examples/poc/03-native/README.md`, `CHANGELOG.md`, this record.
- **Everything else is protected,** including the master roadmap (PR-30), all `src/**`, `tests/**`, and decision documents.

## Evidence

- In the PR body, a table: each changed line → old text → new text → the CHANGELOG entry or PR that supports it.
- `make quick` must stay green, and the `version_reference_hygiene` scanner must pass.
- Two reviews (protected document).

## Stop conditions

1. A status line cannot be decided from `CHANGELOG.md` and the merged files alone.
2. A correction would need to change decision, rule or roadmap text.
