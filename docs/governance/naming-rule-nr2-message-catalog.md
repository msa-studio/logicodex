# Naming Rule NR-2 — Message Catalog (owner copy)

**Date:** 2026-12-02
**Repository:** `msa-studio/logicodex`
**Baseline:** `origin/main` `7bb052e2f6d926e5d1b03ac79810c90741407c6e` (#150)
**Status:** `IN_FORCE` — owner `adyabd79` accepted decisions NR-2 and DG-1..DG-6 on 2026-12-02 (no amendments) in section 12 of [`stage-b-master-decisions-and-pr-plan.md`](stage-b-master-decisions-and-pr-plan.md).
**Provenance:** derived copy. The plan names this file as a verbatim owner copy, but the owner-authored text was not supplied to PR-01. This file restates only what the plan fixes (NR-2 in section 3.2, DG-1..DG-6 in section 4.6, the PR-05 card in section 7, standing rule 4 in section 9) plus live-source observations marked as such. If the owner supplies the original text, it replaces this file in a separate change.

---

## 1. Rule

**NR-2.** Message text lives in `dict/messages.json`. Source files under `src/` carry no message prose and no Malay text, except the lexer alias tables (NR-1: English names in code; Malay only in `dict/` and lexer alias tables).

Until PR-05 merges, remaining in-source message strings are tracked with `NR-2-PENDING` markers and migrated by the PR-05, PR-19 and PR-20 cards.

## 2. Catalog decisions (DG-1..DG-6)

| ID | Decision |
|---|---|
| DG-1 | All message text in `dict/messages.json`, embedded with `include_str!` (decides OD-DIAG-5 for templates) |
| DG-2 | Catalog entries hold a map of languages; `ms` and `en` mandatory. Adding a language is catalog data only, no compiler change |
| DG-3 (OD-DIAG-3) | Default output = Malay then English, as today. `--lang ms\|en\|both` is added in PR-21; precedence: option > default. Project/locale inputs deferred |
| DG-4 | `Diagnostic` gains `template: &'static str` and `fields: Vec<(String, String)>`; text is rendered from them at output (PR-21) |
| DG-5 | F-DIAG-001 fixed in Stage B: `main.rs` span recovery reads structured fields, not prose (PR-21) |
| DG-6 (OD-DIAG-1/2) | Identity = frozen `DiagnosticCode` names (D17). `LDX-` numbering deferred |

DG-7 (machine-readable output, version window, emergency encoding) is deferred and is not part of this rule.

## 3. Milestones

| Milestone | PR | Scope |
|---|---|---|
| M1 | PR-05 | Catalog plus `semantic_gate.rs` messages; `src/messages.rs` |
| M2 | PR-19 | `hir.rs`, `parser.rs`, `lexer.rs` (incl. `LexError`), `main.rs` (user messages only), `ffi.rs`, `layout.rs`, `codegen.rs`, `semantic/registry.rs` |
| M3 | PR-20 | `semantic.rs`, `semantic/type_checker.rs`, `net/*`, `tier2/*`; private `Diagnostic` message fields; enforcement test (no message prose or Malay in `src/` outside lexer alias tables) |

Structured fields, `--lang` and span recovery from fields follow in PR-21. The identity freeze (D17) follows in PR-22.

## 4. Rules for every migration PR

- Output is byte-identical to the pre-migration output; no existing test assertion changes (stop condition otherwise).
- Pin tests are written before any message moves, including the span-recovery pin test (see section 5).
- Messages added by PR-04..PR-18 are written to `dict/messages.json` directly once PR-05 has merged.

## 5. PR-05 card (NR-2 M1)

- **Order of work:** span-recovery pin test first; then migrate; output byte-identical.
- **Sites:** the plan's PR-05 card refers to "44 + 2 sites + `NR-2-PENDING`": the existing `semantic_gate.rs` message sites plus the two `NR-2-PENDING` sites from PR #150.
- **API:** extend `src/messages.rs` so templates are a language map (DG-2) while `render` still returns `ms`/`en` for current callers.
- **Files:** `src/semantic_gate.rs`, `src/messages.rs`, `dict/messages.json` (new), pin tests; indicative, to be re-verified at the then-current `main`.

### Live observations at `7bb052e` (for PR-05 to re-verify; not decisions)

- `NR-2-PENDING` markers: exactly two, `src/semantic_gate.rs:220` (`TextCapacityInvalid`) and `src/semantic_gate.rs:289` (`TextLiteralExceedsCapacity`).
- `grep -c "push_error(" src/semantic_gate.rs` = 44, and that count includes the definition `fn push_error` at `src/semantic_gate.rs:2472`, so the number of call sites may be 43. PR-05 must recount and reconcile this with the plan's "44 + 2" wording before migrating.
- `src/messages.rs` and `dict/messages.json` do not exist yet; `dict/` contains only `core_map.json`.

## 6. Stop conditions

An existing assertion or pinned span would change; message prose or Malay would remain in `src/` outside the lexer alias tables after M3; a file outside the card is needed.
