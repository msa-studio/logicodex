# Owner decision: repair of the independent audit of 2026-12-31

**Decision ID:** `OD-AUDIT-20261231-01`
**Date:** 2027-01-01
**Addressed to:** the reviewer and the implementation agent (Awang)
**Audited state:** `bfd3fe3` (findings F-01 to F-13)
**Extends:** `OD-POST-LEX-PLAN-01`, `OD-MOD-BC-LEX-ALIGN-01`, `OD-MOD-BC-MOD-01B-01`
**Commit this file verbatim as:** `docs/governance/audit-20261231-owner-decision-20270101.md`

## Owner approval

| Item | Owner entry |
|---|---|
| 1. Harness-lock change for `scripts/dev/install_llvm_pinned.sh` (PR #302) | **APPROVED** |
| 2. Runtime error ID 1008, failure of the actor runtime | **APPROVED** |
| 3. `join` waits for every running actor of the name | **APPROVED** |
| 4. `TypeKind::Channel` now, not in Stage C; acceptance of residual R-CHAN-1 withdrawn | **APPROVED** |
| 5. Successor MOD-01 baseline `AUD-ACTOR-1` | **APPROVED** |
| 6. Malay text of `LDX-0242` | **APPROVED**, see [the review record](reviews/audit-ldx-0242-malay-review.md) |
| 7. F-09 becomes a card of its own beside OPT-1 | **APPROVED** |
| 8. LLVM | Any version **23.1.x** is **APPROVED**, as read in section 2 |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written approval of all points on 2027-01-01, 05:54 MYT (UTC+08:00) |
| Scope of signature | The points above. It does not merge a PR and does not authorize Stage C or a release |

PR #302 was merged on 2027-01-01 at 00:53 MYT, before item 1 was approved in writing. This approval covers it.

## 1. Notes on the repair

- The audit proposed to reject a second `spawn` of a name. That rejects valid programs, so `join` waits for all of them instead.
- F-09 (a full stack ends the program without a diagnostic) stays open. Its repair changes the code of every function, so its cost is measured first. A program with a very large frame can still end with SIGSEGV until then.

## 2. LLVM 23.1.x

The pin in `toolchain/llvm.lock.json` stays exact; it is 23.1.7 today. A move to another formal 23.1.x release needs no new Owner decision when all of these hold:

1. The archive is official, and its SHA-256 and attestation are verified (`A-TC2-1`).
2. The move is a PR of its own, and all gates pass.
3. MOD-01 `verify` passes. If a record changes, the move stops and the reviewer reports it.

Another series, such as 23.2 or 24, needs a decision. This item does not authorize a release and does not resolve residual R-TC-1.
