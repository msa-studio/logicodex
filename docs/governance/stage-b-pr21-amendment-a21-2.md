# Logicodex Stage B — Amendment A21-2: forced line-pin and closure edits

**Date:** 2026-12-04
**Repository:** `msa-studio/logicodex`
**Baseline:** PR-21 branch at A21-1 commit `020a5e1`, based on `origin/main` `c9b0273`.
**Status:** OWNER DECISION — bounded follow-up to A21-1.

## Approved scope

1. `docs/governance/nr2-message-classification.json` may be regenerated only for compiler-source line numbers and identical site text. Entry count, class, catalog key, and per-entry identity must remain unchanged. Any class/key change is a stop condition. The PR must include comparison output proving those invariants.
2. Other line pins may change only when they refer to compiler source locations. User-program `.ldx` spans and PR-05 span-recovery pins must not change; any such failure is a bug and a stop condition.
3. A tuple-closure `.message_x` to `.message_x()` edit is allowed under `MECHANICAL-SRC`, with behavior identical and no assertion changes.
4. `CHANGELOG.md` may receive one append-only PR-21 entry under SR-4. No other changelog entries may be edited.
5. `docs/architecture/current-authority.md` is out of scope and must not change.

## Required evidence

- Preserve the A21-1 mechanical evidence and zero assertion-change rule.
- Include a machine-readable comparison showing classification entry count, class, catalog key, and identical site text unchanged.
- Include an explicit proof that all changed line pins refer only to compiler source locations.
- Record any extra forced file under `MECHANICAL-SRC` with its reason.

## Follow-up

PR-22 must replace file:line classification anchors with stable anchors (file + enclosing function + catalog key, plus ordinal where needed) and update `tests/nr3_enforcement.rs`, so future source moves do not break governance records.
