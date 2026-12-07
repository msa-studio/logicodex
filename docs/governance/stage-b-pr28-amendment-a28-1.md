# Logicodex Stage B — PR-28 Owner Amendment (A28-1): PR-28a single-buffer exit-proof baseline

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed on `feat/stage-b-pr28-exit-proof-20261207`.
**Base:** `origin/main = bc038c2`; branch head `18ce89f`

## 1. Finding

The R2 PR-28 card defines EXIT-1 as an exit proof that processes **a file larger than one buffer via `file_read_at`** (IO-9). The branch's `examples/stage_b_exit_proof.ldx` reads the whole file with `file_read_text` into `STR[4096]`, so a file of more than 4096 bytes ends in `ERROR:FILE:-3` (`TooLarge`; fixture `input_too_large.txt`, 5000 bytes). IO-8 and IO-9 do not exist yet. **The branch is therefore not EXIT-1.**

## 2. Decision

1. The branch is accepted as **PR-28a: single-buffer exit-proof baseline**. Its content is sound: bilingual twins, IR and runtime identity between English and Malay, goldens, and fail-closed error paths.
2. **History is not rewritten.** Commit `18ce89f` keeps its message. The **PR title and body** must say "PR-28a — single-buffer exit-proof baseline; EXIT-1 completion in PR-28b (A28-2)". No "EXIT-1 complete" claim may appear.
3. Add one `CHANGELOG.md` line in the record commit: PR-28a, single-buffer baseline; EXIT-1 owned by PR-28b.
4. The `lexer_parser_test.rs` grant allowlist (two examples, `storage.read`) is accepted.
5. Review: OD-2.2 (the fresh-context review recorded in the commit body is accepted).

## 3. Scope

The current branch files, plus this record, `docs/governance/stage-b-owner-decisions-od-2.md` and `CHANGELOG.md`. No other change.
