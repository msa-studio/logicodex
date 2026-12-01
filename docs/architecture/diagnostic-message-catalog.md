# Diagnostic Message Catalog Foundation

Status: `DRAFT_DESIGN_PROPOSAL` — design only. Owner design approval: not yet
recorded. Implementation authorization: not granted. No compiler code is
added or changed by this document.

Document ID: `RFC-B-DIAG`. Gate: Stage B B-01 docs-only RFC gate.

## 1. Objective

Define, for the Stage B "Diagnostic message catalog foundation" item in
[`master-roadmap.md`](master-roadmap.md): a stable diagnostic identity and
structured fields that are separate from Malay/English rendering; profile and
language selection; observable, fail-closed fallback; ownership; versioning and
compatibility; and exact tests. Malay and English remain mandatory; further
languages become catalog entries without compiler changes.

## 2. Authority and ownership

- Baseline evidence (live source, `src/span.rs`): `Diagnostic` carries a
  `DiagnosticCode` enum, `Severity`, `message_ms`, `message_en`, a primary
  span, and notes with `message_ms`/`message_en`. Today identity and the two
  rendered messages travel together in one struct and codes are Rust enum
  variants. This document asserts no behavior beyond that evidence.
- Ownership:
  - **Identity and structured fields** of a diagnostic are owned by the
    component that raises it. Meaning-bearing diagnostics are raised from
    `semantic_gate` (sole Meaning Authority); parser/lexer/layout diagnostics
    are owned by those stages. `LayoutEngine` owns layout diagnostics.
  - **The catalog** (text templates per language) owns rendering only. It never
    decides whether a program is accepted, never defines meaning, and cannot
    suppress or downgrade a diagnostic.
  - **Catalog content governance:** the repository owner (`adyabd79`) owns
    approval of the identity allocation rule and of Malay/English template
    changes (OD-DIAG-1).
- Preserved boundaries: HIR canonical; LLVM sole production backend;
  `semantic.rs::Analyzer` `LegacyReferenceOnly` (its messages are not catalog
  inputs); unsupported behavior fails closed; dormant/`FutureReserved` paths
  inactive (no catalog entries for inactive surfaces); Community and Enterprise
  semantics isolated (Enterprise policy may add rendering or reporting but may
  not alter identity or meaning).

## 3. Exact scope

### 3.1 Stable diagnostic identity (D-1)

- A diagnostic identity is a stable, language-neutral **code string** of the
  form `LDX-<area><number>` — proposed format, final allocation rule is
  OD-DIAG-1 — plus a dotted **symbolic name** (for example
  `text.slice.out_of_range`). Both are permanent once released.
- Identity is independent of: message wording, language, severity rendering,
  source span, and enum variant order.
- Codes are never reused, renumbered, or repurposed. A retired code stays
  reserved with status `RETIRED`.
- Mapping from today's `DiagnosticCode` enum variants to stable codes is a
  one-time table to be approved by the owner (OD-DIAG-2); the table, not
  variant names, becomes the identity authority.

### 3.2 Structured fields (D-2)

Each identity declares a closed schema of typed fields, for example
`start: Int`, `end: Int`, `length: Int`, `name: Identifier`, `expected: TypeRef`,
`found: TypeRef`. Rules:

- Field names are language-neutral ASCII identifiers; values are typed
  (integer, identifier, type reference, span, enum tag, text literal).
- Required fields have no default; a missing or mistyped field is a
  catalog-validation failure (D-9), not a rendering fallback.
- Severity and primary span are part of every record; notes are records with
  their own identity and fields.
- A machine-readable rendering of identity + fields (deterministic field
  order, no language dependence) must exist alongside human text (D-6).

### 3.3 Rendering and catalog (D-3)

- A catalog entry = (identity, language tag, template). Templates interpolate
  only the declared fields; unknown placeholders are validation failures.
- Languages: `ms` (Malay) and `en` (English) are mandatory for every identity
  that can be emitted. Additional languages are additional entries; adding one
  must require no change to compiler logic, only catalog data.
- Rendering is a pure function of (identity, fields, language, catalog
  version). Same inputs always give byte-identical output.
- Existing mandatory-bilingual invariant is preserved: a diagnostic is never
  emitted with only one mandatory language available (D-5).

### 3.4 Profile and language selection (D-4)

- Selection inputs, in precedence order (proposed; ordering is OD-DIAG-3):
  1. explicit command-line/option selection;
  2. project/package configuration;
  3. environment locale hint;
  4. built-in default.
- The built-in default renders **both** Malay and English (bilingual output),
  preserving current behavior of emitting both messages. A single-language
  selection renders that language first-class and must still make the other
  mandatory language available on request (machine-readable output always
  carries identity and fields, never only prose).
- "Profile" here means output profile (human text, machine-readable, both),
  not an execution profile. Profile choice must never alter acceptance,
  diagnostic identity, count, or order.

### 3.5 Fallback behavior (D-5) — observable and fail-closed

Selected language lacks a template for identity X:

1. Render the other mandatory language for X if available **and** prefix/mark
   the output with an explicit machine-visible marker
   (`fallback_language=<tag>`, plus a human-visible note). Silent substitution
   is forbidden.
2. If neither mandatory language has a template for X: the compiler must emit a
   catalog-integrity diagnostic (identity reserved for this case,
   `catalog.missing_template`) carrying X and the requested language, still
   emit X's identity and fields in machine-readable form, and keep the original
   diagnostic's severity. The compile result is never made *more* permissive;
   an error stays an error.
3. A malformed catalog (bad placeholder, missing mandatory language, duplicate
   entry, unknown identity) fails catalog validation. A build/test gate must
   fail; at runtime of a released compiler the embedded catalog is validated
   at build time, so a malformed catalog cannot ship (D-9).
4. No fallback may drop a diagnostic, change its severity, or fabricate prose
   from a different identity.

### 3.6 Machine-readable output (D-6)

A deterministic, language-neutral serialization (field order fixed by schema,
stable encoding) is part of the identity contract so tests and tooling never
parse prose. Its concrete format is OD-DIAG-4.

### 3.7 Versioning and compatibility (D-7)

- The catalog has a `catalog_version` (monotonic integer) and each identity has
  a `schema_version` for its fields.
- Compatible changes: new identity; new language entry; wording change to a
  template (identity and schema unchanged); new *optional* field.
- Breaking changes: removing/renaming an identity or field, changing a field
  type, changing meaning of a code. Forbidden in place; require a new identity
  and `RETIRED` status on the old one, and a changelog entry.
- Tests must pin identity and fields, never wording (except dedicated rendering
  tests that pin wording per `catalog_version`).
- Embedding: the catalog is embedded in the compiler binary (consistent with
  the roadmap's embedded-dictionary requirement) so the compiler runs from any
  directory; no runtime file lookup may change diagnostic output.

### 3.8 Out-of-catalog policy (D-8)

Any diagnostic emitted without a catalog identity is a defect, not a
fallback. Raising code must use a registered identity. Ad-hoc string
diagnostics are not permitted on new paths.

### 3.9 Catalog validation (D-9)

A repository validation step (design here; implementation later) checks:
identity uniqueness, no reuse of retired codes, field schemas well-typed,
mandatory-language completeness for every emittable identity, placeholder-field
agreement, and that every identity referenced by compiler sources exists.

## 4. Non-goals

- Adding compiler code, changing `Diagnostic`/`DiagnosticCode`, or migrating
  existing diagnostics in this change.
- Translating beyond Malay and English; locale/ICU/plural machinery.
- Redefining diagnostic meaning, severity policy, or error recovery.
- IDE protocol integration, SARIF export, telemetry.
- Backfilling catalog entries for dormant/`FutureReserved` surfaces.
- Enterprise-specific reporting or policy overlays.

## 5. Rejected alternatives

| Alternative | Reason rejected |
|---|---|
| Keep identity = Rust enum variant | Not language-neutral or stable across refactors; adding languages would touch code |
| Use English message text as identity | Breaks bilingual identity; wording edits become breaking |
| Per-language compiler builds | Violates bilingual invariant; no single behavior |
| Silent language fallback | Not observable; violates fail-closed intent |
| Fall back to a generic "unknown error" message | Loses identity; hides defect |
| Runtime-loaded external catalog files | Output varies by environment; breaks run-from-any-directory and determinism |
| Auto-generated codes from message hashes | Wording edits would change identity |

## 6. Dependencies

- Live: `src/span.rs` (`Diagnostic`, `DiagnosticCode`), `dict/core_map.json`
  (bilingual syntax identity; separate from diagnostics), CPB-2S diagnostics
  end-to-end evidence recorded in [`current-authority.md`](current-authority.md).
- Consumers: [`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md) (text
  identities), [`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md)
  (HG-6: memory failures need stable identities),
  [`assurance-v1-v2-design.md`](assurance-v1-v2-design.md) (identity used in
  crash/finding classification).
- Governance: [`../governance/architecture-change-control.md`](../governance/architecture-change-control.md)
  for RFC/label handling.
- `rfc-f64-typed-input-foundation.md` (existing, unmodified): its diagnostic
  contract would consume this catalog later; no change made here.

## 7. Open owner decisions

| ID | Decision | Default if undecided |
|---|---|---|
| OD-DIAG-1 | Identity format and allocation rule (`LDX-<area><number>` proposed) | No new identities allocated |
| OD-DIAG-2 | One-time mapping of existing `DiagnosticCode` variants to stable codes | Existing enum remains the only identity |
| OD-DIAG-3 | Language/profile precedence order | Built-in bilingual default only |
| OD-DIAG-4 | Machine-readable serialization format | Not selected; tests pin identity/fields in-process only |
| OD-DIAG-5 | Catalog storage format and embedding mechanism | Not selected |

## 8. Implementation-entry gates

1. Owner design approval recorded.
2. OD-DIAG-1 through OD-DIAG-5 decided.
3. `current-authority.md` names the work; roadmap rule 1 (RFC approved) holds.
4. A separate bounded PR with an exact migration scope (which existing
   diagnostics move first), `rfc-approved` labelling, and the catalog
   validator included in the same PR.
5. Existing diagnostics end-to-end tests (CPB-2S evidence) must still pass
   unchanged before and after migration.

## 9. Validation and acceptance predicates

Design acceptance (documentation only):

- P-DIAG-1: D-1..D-9 each stated with a rule and a test in section 10.
- P-DIAG-2: fallback paths enumerate all of: missing selected language, missing
  both languages, malformed catalog; each is observable and non-permissive.
- P-DIAG-3: no section prescribes compiler source edits in this change.
- P-DIAG-4: repository-relative links only; `git diff --check` clean; no
  protected path changed.

## 10. Exact tests (to be implemented later; not authorized here)

| ID | Predicate |
|---|---|
| DT-1 | Identity stability: snapshot of (code, symbolic name) for every released identity; any change fails |
| DT-2 | No reuse: a `RETIRED` code appearing in active use fails |
| DT-3 | Field schema: each emitted diagnostic's fields match its schema (names, types, required) |
| DT-4 | Rendering determinism: same (identity, fields, language, catalog_version) renders byte-identically across two runs |
| DT-5 | Bilingual completeness: every emittable identity has `ms` and `en`, placeholders match fields |
| DT-6 | Language independence: for the same program, identity, count, order, severity, spans are identical under `ms`, `en` and bilingual selection |
| DT-7 | Fallback observable: with the selected-language entry removed in a test catalog, output carries `fallback_language` marker and identity |
| DT-8 | Fallback fail-closed: with both languages removed, `catalog.missing_template` is emitted, identity/fields still output, severity unchanged, exit status unchanged-or-stricter |
| DT-9 | Malformed catalog rejected by the validator (duplicate, unknown placeholder, missing language, bad field type) |
| DT-10 | No out-of-catalog diagnostics: a scan finds no diagnostic constructed without a registered identity |
| DT-11 | Adding a language entry in a test catalog changes only rendered text, with no code change and no identity change |
| DT-12 | Machine-readable output byte-stable and language-independent |
| DT-13 | Regression: existing diagnostics end-to-end tests unchanged |

Test IDs are proposals; implementing PRs must enumerate actual tests.

## 11. Design approval vs implementation authorization

Design approval records the owner's acceptance of this contract only. It does
not add code, change `Diagnostic`, or authorize migration. Implementation
authorization is a separate owner decision recorded in `current-authority.md`
and a bounded PR. Merging this document is neither. No Stage B/CPB-2L closure,
release readiness, or implementation is claimed.

## 12. Rollback / abandonment

- Pre-implementation: mark `WITHDRAWN`/`SUPERSEDED`; nothing to revert.
- A migration PR that fails DT-1..DT-13 or DT-13 regression is reverted in full;
  the existing `Diagnostic`/`DiagnosticCode` path remains authoritative.
- Released identities are never rolled back by deletion; they are `RETIRED`.

## 13. Traceability

| Requirement (live source) | Section |
|---|---|
| Roadmap Stage B: identity separated from rendered text; add languages without compiler changes; Malay and English mandatory | 3.1–3.4 |
| Roadmap invariant: every new diagnostic emitted in both languages; fail closed | 3.3, 3.5 |
| Roadmap Stage B: dictionary embedded in the binary | 3.7 |
| CPB-2S diagnostics end-to-end (closed; `current-authority.md`) | 2, 8 |
| Text RFC diagnostics (T-10) | 6, [`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md) 3.9 |
| Memory RFC HG-6 | 6 |
| Roadmap section 8: no closure from docs alone | 11 |
