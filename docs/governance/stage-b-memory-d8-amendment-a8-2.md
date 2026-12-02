# Logicodex Stage B Memory — D8 Amendment A8-2 (registry.rs forced arms + NR-2 entry-gate waiver)

**Date:** 2026-12-02
**Repository:** `msa-studio/logicodex`
**Baseline:** `origin/main` `184c325fdba4dc57d9b0f8092f0037353c4479da`
**D8 worktree:** `/home/msastudio/logicodex-stage-b-m13-d8-owned-text-20261202` (commits `b2a37cf`, `2a8d2ce` + uncommitted type work)
**Parent:** A8-1 (`docs/governance/stage-b-memory-d8-amendment-a8-1.md`, sha256 `b192444e1ba073c5b8f3a5081cd337617b8702a381aa99966c35c7b5abd4db60`)
**Status:** OWNER DECISION — approved for agent execution when this file is committed or handed to the agent by the owner

---

## Decision 1 — Approve the `src/semantic/registry.rs` forced arms (option 1)

**Approved.** PR-4 may change `src/semantic/registry.rs` only to add the two match arms forced by the new `TypeKind::OwnedText` variant:

| Function (at `184c325`) | Arm to add | Required behaviour |
|---|---|---|
| `type_name` (match at ~line 144) | `TypeKind::OwnedText { capacity } => format!("STR[{}]", capacity)` | Display only; canonical English spelling `STR[N]` (NR-1) |
| `validate_ffi_type` (match at ~line 180) | `TypeKind::OwnedText { .. } => Err(...)` | **Reject.** Owned text never crosses FFI in Stage B. Fail closed, same style as the existing `Struct` / `Enum` / `Result` / `Option` rejections |

Nothing else in `src/semantic/registry.rs` may change. No other arm, helper, or classification function. `PTR<T>` and existing FFI behaviour stay unchanged.

The rejection message follows the file's existing English-literal style (as the other FFI rejections do today); it is migrated to the catalog with the rest of `registry.rs` in NR-2 M2/M3. Suggested text: `"Owned text types (STR[N]) cannot cross FFI in Stage B"`.

Required test (add to `tests/m13_owned_text.rs`): an `extern`/FFI declaration taking or returning `STR[8]` is rejected; an FFI declaration with `PTR<U8>` is unchanged.

Budget: `registry.rs` is one more source file (11 under NR-1 + A8-2). Record q; do not stop for budget.

**Justification.** Rust requires every `TypeKind` variant to be handled; the two arms carry no new semantics beyond "display as `STR[N]`" and "reject at FFI", which is the fail-closed behaviour the D5–D9 invariants require. Holding the PR for a full A8-2 card would cost more than it protects.

### Standing rule SR-2 (extends SR-1)

> When adding an enum variant in a card-listed file forces new match arms in a `src/` file **not** in the card, the agent may add those arms only if each arm is (a) display/naming only, or (b) a fail-closed rejection with the same behaviour as sibling arms for unsupported types. The agent lists each such file under `MECHANICAL-SRC` in the PR body with the forcing variant and the arm added. Any arm that adds accepted behaviour, a new code path, or a new helper is **not** covered: stop and report.

---

## Decision 2 — Entry-gate deviation: NR-2 M1 was not merged before PR-4 started

**Finding.** A8-1 (the exact text committed, sha256 above) sets the PR-4 entry gate: *"Confirm NR-2 PR M1 is merged"* (section 6 step 1, section 2.0). `origin/main` is still `184c325`; M1 does not exist. D8 work started without meeting that gate. This should have triggered a stop (D5–D9 stop condition 1).

**Decision: waive the gate for this PR, on record.** Do not discard the D8 work.

- PR-4 continues on the current worktree.
- PR-4's new diagnostics (`TextCapacityInvalid`, `TextLiteralExceedsCapacity`, `TextCapacityExceeded`, and any `print` fail-closed message) are written with the **existing** `push_error(code, span, message_ms, message_en)` pattern, matching current `semantic_gate.rs` style. No partial catalog, no `dict/messages.json` in PR-4.
- Each such call site is listed in the PR body under `NR-2-PENDING` (file:line, message code).
- **NR-2 M1 runs immediately after PR-4** and must migrate those PR-4 messages together with the existing `semantic_gate.rs` messages. Updated order: **PR-4 (D8) → M1 → M2 → M3 → PR-5**.
- The PR-4 NR-1 grep check (A8-1 reviewer step 8) is relaxed for message strings only: Malay text may appear in `message_ms` arguments of the `NR-2-PENDING` call sites. Malay **names** (identifiers, intrinsics, variants) remain forbidden outside `dict/` and `src/lexer.rs`.

**Justification.** Pausing D8 to run M1 first would force a rebase of in-progress work across `semantic_gate.rs`, the file M1 rewrites most. Letting PR-4 land first costs M1 only three or four extra messages. The original reason for "M1 first" (avoid rework) is weaker than the cost of stopping mid-implementation. The deviation is recorded rather than silently accepted.

**Process correction.** Entry gates are checked before any edit. The coordinator and reviewer add this line to every PR body from now on:

```markdown
Entry gate: <gate text from the card> — <MET | WAIVED by <amendment ID>>
```

---

## Instructions to the D8 agent (resume)

1. Add the two `registry.rs` arms exactly as in Decision 1; nothing else in that file.
2. Continue A8-1 order: `span.rs` codes + runtime ID 1002 → `semantic_gate.rs` → `codegen.rs` → mechanical fixtures (SR-1) → `tests/m13_owned_text.rs` (including the FFI rejection test) → probes and runtime evidence → full `cargo test`, `make quick`, `make integrity`.
3. Commit `registry.rs` arms in their own commit: `fix: add OwnedText arms to semantic registry (mechanical, A8-2 SR-2)`.
4. PR body additions:

```markdown
Entry gate: NR-2 M1 merged — WAIVED by A8-2
MECHANICAL-SRC (A8-2 / SR-2):
- src/semantic/registry.rs — TypeKind::OwnedText: type_name arm (display), validate_ffi_type arm (reject)
NR-2-PENDING (migrate in M1):
- <file:line> — <DiagnosticCode>
Source files: <n> (11 expected: 8 A8-1 + dict + lexer + registry)   q: <value>
```

5. Still no push, PR, merge or release without the owner's separate instruction.

## Reviewer additions (RV-4)

- Diff `src/semantic/registry.rs` alone: exactly two arms; FFI arm rejects; display arm prints `STR[N]`.
- Run the FFI rejection test and one existing `PTR<T>` FFI test.
- Confirm every `NR-2-PENDING` entry matches a real call site and that no Malay identifier exists outside `dict/` and `src/lexer.rs`.
- Confirm the PR body states the waived entry gate.
