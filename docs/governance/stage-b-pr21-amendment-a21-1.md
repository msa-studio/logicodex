# Logicodex Stage B — Amendment A21-1: PR-21 mechanical allowlist (structured Diagnostic, `--lang`, span recovery)

**Date:** 2026-12-04
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `c9b0273` (#170, PR-20 merged; `dict/lang/ms.review.json` = `REVIEWED`, 0 pending; `tests/nr3_enforcement.rs` present)
**Commit as:** `docs/governance/stage-b-pr21-amendment-a21-1.md` (first commit of the PR-21 branch)
**PR order:** unchanged. PR-21 stays **one** PR.
**Status:** OWNER DECISION — **option 1, approve the expanded mechanical allowlist**, with the rules below. Effective when committed or handed to the agent by the owner.

---

## 1. Facts at `c9b0273`

| Item | Count / location |
|---|---|
| `Diagnostic` / `DiagnosticNote` defined | `src/span.rs:57-64`, `:161-165`; public `message_ms`, `message_en` |
| Struct-literal constructions `Diagnostic { … }` | **14 sites in 8 files**: `src/semantic_gate.rs`, `src/ffi.rs`, `src/layout.rs`, `src/span.rs`, `src/hir.rs`, `tests/cpb2_diagnostic_boundary_matrix.rs`, `tests/cpb2_ffi_span_propagation.rs`, `tests/cpb2_callable_semantic_consumers.rs` |
| Readers of `.message_en` / `.message_ms` | `src/main.rs` (13), `src/semantic_gate.rs` (7), `src/layout.rs` (4), `src/messages.rs` (3), `src/hir.rs` (2), `src/codegen.rs` (1); tests: `cpb2_assignment_return_compatibility.rs` (4), `cpb2_callable_semantic_consumers.rs` (3), `cpb2_ffi_span_propagation.rs` (2), `cpb2_diagnostic_boundary_matrix.rs` (2), `cpb2_callable_closure.rs` (1) |

PR-21 changes the shape of `Diagnostic` (template + structured fields + private message fields, A20-1.4). Every construction and every reader is forced to change. SR-1 covers forced test-fixture edits; SR-2 covers only forced match arms, not struct literals or field reads in `src/`. The agent was right to ask.

## 2. Decision

**Option 1 — approved.** One PR-21 delivers structured fields, field privacy, `--lang`, and span recovery from fields.

**Why not split (option 2):** splitting would change `Diagnostic` twice (once for fields, once for privacy/readers), which is exactly what A20-1.4 moved privacy into PR-21 to avoid. **Why not stop (option 3):** the forced edits are uniform and checkable; a new amendment cycle adds no safety.

### 2.1 Target API

```rust
impl Diagnostic {
    pub fn from_catalog(code: DiagnosticCode, severity: Severity, key: &'static str,
                        fields: Vec<(&'static str, String)>, primary_span: Span) -> Self;
    pub fn with_note(self, note: DiagnosticNote) -> Self;
    pub fn message_en(&self) -> String;
    pub fn message_ms(&self) -> String;
    pub fn template(&self) -> &'static str;
    pub fn fields(&self) -> &[(&'static str, String)];
    pub fn field(&self, name: &str) -> Option<&str>;
}
impl DiagnosticNote { pub fn from_catalog(key, fields, span: Option<Span>) -> Self; /* + message_en(), message_ms() */ }
```

Fields `message_ms` / `message_en` become private or are removed in favour of rendering on demand. Names are English (NR-3).

### 2.2 Expanded mechanical allowlist (PR-21 only)

| File | Allowed mechanical change |
|---|---|
| `src/semantic_gate.rs`, `src/ffi.rs`, `src/layout.rs`, `src/hir.rs` | Replace `Diagnostic { … }` / `DiagnosticNote { … }` literals with `from_catalog(…)` using the same code, severity, span and catalog key + fields rendering the same text; replace `.message_en` / `.message_ms` reads with `.message_en()` / `.message_ms()` |
| `src/codegen.rs`, `src/messages.rs` | Field reads → accessor calls; `messages.rs` may add renderer entry points used by accessors |
| `tests/cpb2_diagnostic_boundary_matrix.rs`, `tests/cpb2_ffi_span_propagation.rs`, `tests/cpb2_callable_semantic_consumers.rs`, `tests/cpb2_assignment_return_compatibility.rs`, `tests/cpb2_callable_closure.rs` | Literal → constructor; `.message_x` → `.message_x()`; no change to asserted value, string, code, span or test logic |

`src/span.rs` and `src/main.rs` are already PR-21 card files (definition; `--lang`; span recovery from fields).

Any file not listed, or any edit beyond these patterns, is a stop condition. If one more forced site of the same pattern appears, it may be included only if identical and listed under `MECHANICAL-SRC` with the reason; anything else stops.

### 2.3 Rules

1. **Commit order:**
   1. this amendment;
   2. new API alongside old fields; suite green;
   3. mechanical migration of all constructions/readers in one commit, with zero assertion changes;
   4. make message fields private/remove them;
   5. span recovery in `main.rs` reads `field(…)`, keeping every span pin identical;
   6. `--lang ms|en|both`;
   7. EN-CONTENT fixes from A20-1 §3.3, with Malay owner review before merge.
2. Default output remains byte-identical (Malay then English).
3. No semantic change: same codes, acceptance/rejection, and spans.
4. NR-3: keys English; Malay only in `dict/lang/ms.json`; enforcement remains green.
5. If over 1,000 changed lines, obtain two independent reviews and record them under `docs/governance/reviews/`.

### 2.4 Required PR evidence

```markdown
MECHANICAL (A21-1 §2.2):
- <file> — <n> literal→constructor, <n> field→accessor
MECHANICAL-SRC (extra forced sites, if any): <file — reason>
Assertion changes: none
Span recovery: pins unchanged; recovery reads fields
--lang: ms / en / both outputs for 3 sample diagnostics
EN-CONTENT: keys changed (en + ms), owner Malay review status
```

## 3. Effects on other PRs

| PR | Change |
|---|---|
| PR-22 | Freezes the `Diagnostic` public API from §2.1, catalog keys and `DiagnosticCode` identities |
| PR-30 | CPB-3 freeze list includes the §2.1 API |
