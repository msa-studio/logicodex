# Logicodex Stage B — Audit Response AUD-4 and Closure Plan Update (R3)

**Date:** 2026-12-06
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-audit-response-aud-4.md` (on the PR-25 branch, or as its own docs commit).
**Responds to:** Reaudit Logicodex, 6 Dec 2026 (AUD4-01 … AUD4-08)
**Verified base:** `origin/main = 50f31f6` (#179), re-fetched; static reading.
**Amends:** R2 §5 sequence and the PR-27/PR-29/PR-30 cards; adds A25-2 to PR-25.

## 1. Verification and disposition

| ID | Auditor finding | Verified on `50f31f6` | Disposition | Owner PR |
|---|---|---|---|---|
| AUD4-01 | README test count and limitations are stale | **Yes.** `README.md:65` says "229 passing"; float and I/O limits are old | Generate the figures, never hand-write them | DOC-1 now; PR-30 final |
| AUD4-02 | `current-authority.md` marks tracks "not started" | **Yes.** Lines 208–210: Generics, I/O and Numerics "not started" | Refresh now, because agents read this file every session | **DOC-1** (new) |
| AUD4-03 | `Unknown` wildcard is still in type compatibility | **Yes, and worse than stated.** `codegen.rs` `hir_type_to_llvm` ends with `_ => Ok(self.i64_type.into())`, with no `Unknown` arm. An `Unknown` value that passes the gate is lowered **silently as `i64`**. HIR produces `Unknown` in at least nine places (including untyped let, untyped HardwareDecl, unresolved callee return and missing struct field) | Prove that no `Unknown` reaches codegen, then make codegen fail on `Unknown` | **PR-25 via A25-2** |
| AUD4-04 | Channel `Msg` type not enforced | **Yes.** Sending `F64` on an `I64` channel is likely accepted and reinterpreted as bits, the same silent-wrong-value class as NU-3 | Enforce it in the gate; do not defer to Stage C | **PR-26b-4** (new) |
| AUD4-05 | Float bitcast overhead not measured | Partly. F32 is carried as bits in the `i64` working model | Add to PR-27 measurements | PR-27 |
| AUD4-06 | Array copy overhead and stack use not measured | Partly. PR-27 measures stack frames and bytes per move, but not LG-001 array copies | Add explicitly to PR-27 | PR-27 |
| AUD4-07 | Memory/text fuzzing not complete | Yes (PR-25 pending). A25-1 covers `memory_affine`, `text_ops` and native `property_text` runtime IDs | No change | PR-25 |
| AUD4-08 | Modularization needed before Stage C | Already planned: MOD-BC after PR-30, and no Stage C work before MOD-13 | No change | after PR-30 |

Capability scores from the auditor are not adopted and must not be copied into README or claim documents. The pending Malay `integer_comparison` label owner confirmation is added to the PR-30 entry gate.

## 2. A25-2 — addendum to PR-25 (Unknown escape)

1. Add `tests/no_unknown_after_gate.rs`. For every program accepted by `check` on every target in the full A25-1 corpus, reuse the B-Q1 corpus helper and assert that no expression, local, parameter, return, field or element type resolves to `TypeKind::Unknown`. Print and assert positive HIR-node counts per target.
2. Add mandatory focused probes, each rejected with an existing key and structural code/key assertions: missing struct field (`s.nope`); untyped `let x;` used as a value; call with no registered return type used as a value; untyped `HardwareDecl` used as a value. If any is accepted, stop and report under A25-1 Q25-7.
3. Only after 1–2 pass, add one explicit `TypeKind::Unknown` arm in `src/codegen.rs::hir_type_to_llvm` before the `_ =>` fallback, returning a class-I internal error (`ice`). Record its class-I anchor in `docs/governance/nr2-message-classification.json`. Leave the fallback unchanged. This is the only `src/**` change authorized in PR-25; existing-test failure is a stop condition.
4. Leave the gate's `Unknown` wildcard in `types_compatible`; record residual **R-UNK-1**: gate-only wildcard, proven unreachable at codegen, removal requires Stage C return-type inference (FUT).

## 3. New PR-26b-4 — channel message type enforcement

Scope is `src/semantic_gate.rs` only. Before implementation, probe and record that F64 on Channel<I64>, and I32 on Channel<I64>, are accepted today and that received values are reinterpreted as bits. Enforce exact channel `Msg` payload/receive/bound-target type agreement under A26b3-1 rules, using existing `TypeMismatch` unless a separate clarification authorizes a new key. Add native round-trip tests for scalar Msg types, mismatch rejection tests, P0 rows `P0-CHAN-01..`, and corpus re-check. PR-26b-4 runs in parallel with PR-25 and needs its own A26b4-1 clarification/amendment. Entry gate: PR-26b-3 merged; PR-29 adds PR-26b-4.

## 4. New DOC-1 — authority and README refresh

Docs-only PR in parallel. Correct current-authority track status lines with merged PR citations; replace README hand-written test count with a CI pointer; correct float/I/O limitation facts; do not copy capability scores. Two reviews. No code or decision changes.

## 5. Card changes

PR-27 adds F32/F64 bit-carry instruction cost from IR and LG-001 by-value-array bytes copied/stack frame measurements for hosted/freestanding, noting frames over 4 KiB as a freestanding risk without setting a limit.

PR-29 removes F-CHAN-TYPE-001 from triage after PR-26b-4 and lists R-UNK-1 as an accepted residual.

PR-30 adds current-authority/CHANGELOG drift testing, generated README facts, owner confirmation of the Malay `integer_comparison` label, and the one consolidated independent technical closure audit with separate MEM-B and Stage B / CPB-3 conclusions. Entry gate includes PR-26b-4.

## 6. Updated remaining sequence (R3)

| Wave | PRs |
|---|---|
| 1 | **PR-25** (+A25-2) ∥ **PR-26b-4** ∥ **DOC-1** |
| 2 | **PR-27** ∥ **PR-28** |
| 3 | **PR-29** |
| 4 | **PR-30** |

This is 8 PRs left. DOC-1 is docs-only; PR-26b-4 is gate-only; A25-2 is a test plus one defensive codegen arm.
