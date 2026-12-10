# Logicodex Stage B — Owner Decisions OD-2: closing-wave sequence and review policy

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-owner-decisions-od-2.md`.
**Base:** `origin/main = bc038c2` (PR-27 #184 merged). Static reading.

## OD-2.1 — Remaining sequence

1. **PR-28a** (the current branch `feat/stage-b-pr28-exit-proof-20261207`): accepted per A28-1 as a **single-buffer exit-proof baseline**, not EXIT-1 completion.
2. **PR-28b** (A28-2): IO-8, IO-9 `file_read_at`, EXIT-1 completion (multi-buffer), integration suite, F-ENTRY-001, `hello_native` (OD-1.1).
3. **PR-27b** (A27-2): complete the PR-27 evidence. It runs in parallel with PR-28b.
4. **TC-2**: a research-only clarification request (A-DOC1-2 §4), in parallel. No implementation.
5. **PR-29**, then **PR-30**.

TEST-2 starts only after PR-28b merges, because both touch the B-Q1 corpus.

## OD-2.2 — Review policy while the external reviewer is rate-limited

For PR-28a, PR-28b, PR-27b and TC-2, when the external reviewer is unavailable:

- one **independent fresh-context technical review** is enough. It must be a new reviewer invocation with no authorship of the candidate, read-only, that re-runs the focused tests itself;
- the PR body records the reviewer identity, the verdict and the reason the external review was skipped;
- the external review is requested again when it becomes available, and its findings are handled as follow-ups.

PR-29 and PR-30 use the one consolidated independent technical audit defined by A-LEAN-CLOSURE-AUDIT, covering both closure decisions at one frozen candidate with separate conclusions; this policy does not add a duplicate reviewer quota.

## OD-2.3 — Owner reminders

The independent auditor for A-LEAN-CLOSURE-AUDIT is to be appointed before the PR-30 candidate is frozen.
