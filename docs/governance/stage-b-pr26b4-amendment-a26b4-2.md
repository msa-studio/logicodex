# Logicodex Stage B — PR-26b-4 Owner Addendum (A26b4-2): review blockers

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed on the PR-26b-4 branch, as the commit directly after A26b4-1.
**Responds to:** external review `CHANGES_REQUIRED` (PR-26b-4 implementation, 2026-12-07)
**Amends:** A26b4-1 §2, §3 and §5 as stated below; nothing else
**Base:** `origin/main = d3de6f1` (static reading)

## Blocker 1: `timeout_recv` HIR change. Revert it; reject in the gate

A26b4-1 allows `src/hir.rs` **only** for the channel type-annotation diagnostic. The gate already visits `HirExprKind::ChannelTimeoutRecv` (`semantic_gate.rs` ≈2677), as it does `ChannelTrySend` and `ChannelTryRecv`, so the rejection belongs there.

- Remove every `timeout_recv`-related change from `src/hir.rs`.
- Emit `semantic_gate.channel_operation_unavailable` for all three operations from the gate, with the span of the operation expression.
- If the gate cannot emit it for `timeout_recv` (for example, that path is not reached for every source form), **stop** and report the exact HIR path. Do not re-add the HIR change.

## Blocker 2: documents disagree with the code

After Blocker 1, make `CHANGELOG.md`, the Malay review note and every governance record describe **exactly** the final behaviour: which layer rejects what, with which key. The PR body adds a three-column table: operation, rejecting layer, key.

## Blocker 3: `Msg = STR[8]` evidence

Probe `Channel<A, B, STR[8]>` and record which diagnostic fires first.

- **(a) An existing class-U diagnostic with a real span rejects it before the channel check** (for example an owned-text placement rule). This is **accepted**. `P0-CHAN-01` asserts **that** key and code for the `STR[8]` case, and the PR body explains the ordering. Do not add special-case code to force the channel key.
- **(b) It is accepted, or rejected only without a real span.** That is a defect. The HIR channel check must cover it with `hir.channel_message_type_unsupported` and a real span.

The other `P0-CHAN-01` cases (`I32`, `F64`, `Bool`) must produce `hir.channel_message_type_unsupported`.

## Blocker 4: `Span::unknown()` on actor-parameter channel types

A real span is required for every emission of a new key (A26b4-1 §2). Use the **nearest enclosing real span** HIR already carries for that site: the parameter if it has one, otherwise the actor or function declaration (precedent: A26b2-2 extern-block span). Add a `diag_span_coverage` assertion for the actor-parameter case that checks the span starts on the declaration line.

If no enclosing real span exists without adding a span field to an AST or HIR node, **stop and report**. That would be a carrier change outside scope.

## Blocker 5: `Unknown` value at send. Keep the gate convention, and prove it

The gate consistently skips `Unknown` to avoid cascade diagnostics (for example `semantic_gate.rs` ≈845, 911, 1026, 1810, 1931, 2146). R-UNK-1 (A25-2) accepts that wildcard on one condition: `tests/no_unknown_after_gate.rs` proves that no accepted program contains `Unknown`. The send check **follows the same convention**; a channel-specific strict rule is not adopted.

Required evidence instead:

1. A focused test in which the send value is `Unknown` (for example an unresolved name, or a call with no registered return type). Assert that **the program is rejected** by `check`, with the existing upstream diagnostic code and key.
2. The B-Q1 inline actor programs (A26b4-1 §3.4) are part of the corpus that `no_unknown_after_gate` walks. Show in the PR body that channel programs are included, with the HIR node counts.

If either test shows an accepted program with an `Unknown` send value, that is a stop (R-UNK-1 broken).

## Re-review

After the fixes: focused tests, B-Q1 re-check, `make quick`, `make integrity`. Then send a **delta review packet** to the same external reviewer. It contains: each blocker, the change made, evidence, and the full final diff. Merge only on a review verdict that has no blockers.
