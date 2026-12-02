# Diagnostic Message Catalog Foundation

Status: `SUBSET_APPROVED_STAGE_B` — owner design approval recorded 2026-12-01
([`../governance/stage-b-rfc-design-approval.json`](../governance/stage-b-rfc-design-approval.json));
a subset is approved for Stage B on 2026-12-02 as decisions DG-1..DG-7 (section
7) by owner `adyabd79`, section 12 of
[`../governance/stage-b-master-decisions-and-pr-plan.md`](../governance/stage-b-master-decisions-and-pr-plan.md)
(section 4.6; machine-readable in
[`../governance/stage-b-decisions-final.json`](../governance/stage-b-decisions-final.json)).
Only that subset is approved; the rest of this document stays design-only and
deferred (see section 7). Implementation is authorized only through plan cards
PR-05, PR-19, PR-20, PR-21 and PR-22; this document adds or changes no compiler
code. The NR-2 owner copy is
[`../governance/naming-rule-nr2-message-catalog.md`](../governance/naming-rule-nr2-message-catalog.md).
Diagnostic catalog foundation closure: NOT recorded.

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
  order, no language dependence) must exist alongside human text (D-6); its
  compatibility contract is D-10 (3.10).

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
parse prose. Its concrete format is OD-DIAG-4; the rules every format must
satisfy (ordering, absent fields, versions, consumer behavior) are D-10 (3.10).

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
- The relation among `catalog_version`, `schema_version`, compiler version, and
  the machine format version is defined in 3.10.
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

### 3.10 Machine-consumer compatibility (D-10)

Design-only recommendation; the concrete encoding is OD-DIAG-4, and the policy
choices flagged below are OD-DIAG-6. Any encoding must satisfy these rules.

**Canonical field ordering.**

- A diagnostic stream begins with one header record, then diagnostic records in
  compiler emission order. Emission order is determined by the compiler and is
  identical under every language and output-profile selection (3.4).
- Within a record the order is fixed: `code`, `name`, `severity`, `span`,
  `fields`, `notes`. Within `fields`, the order is the declaration order in the
  identity's schema in the registry (3.12), not alphabetical order and not
  insertion order. `notes` follow emission order, and each note is a record with
  the same internal order.
- Two compilations of the same input under one compiler build and one
  `format_version` produce byte-identical machine output.

**Absent optional-field encoding.**

- An optional field that has no value is omitted entirely: no key, no
  placeholder, no sentinel. Omission is the only representation of absence.
- `null` is not a legal value for any field type. An empty text value (`""`) is
  a present value, distinct from absence, and is legal only for text-typed
  fields.
- A required field that is absent is a catalog-validation failure (D-9), never
  an absence encoding.

**Version relationships.** Four version axes exist and are independent:

| Axis | Identifies | Changes when | Carried |
|---|---|---|---|
| compiler version (resolved from `Cargo.toml`, the version authority) | the build that produced the output | every release | stream header |
| `catalog_version` | registry plus template content embedded in that build | any identity, language entry, or template wording change | stream header |
| `schema_version` (per identity) | the field schema of one identity | a field is added (optional only) or the schema otherwise changes compatibly; breaking changes require a new identity (3.7) | each record |
| `format_version` | the machine encoding envelope (ordering, absence rules, record layout) | the envelope changes | stream header |

A build embeds exactly one `catalog_version` and supports a closed set of
`format_version` values. No axis is derived from another, and the header
records all four so a consumer can interpret a stream without the build.

**Version negotiation.**

- A consumer states the `format_version` it requires through an explicit
  selection input (mechanism is OD-DIAG-4). If omitted, the build's documented
  default applies and is recorded in the header.
- If the build supports the requested `format_version`, it emits it. If not, it
  does not substitute another version: it emits the emergency record (3.11)
  with reason `unsupported_format_version`, and the compile outcome is
  unchanged-or-stricter (never more permissive).

**Consumer behavior.** A conforming consumer:

1. rejects a stream whose `format_version` it does not support, and never parses
   prose;
2. ignores unknown optional fields inside a known `schema_version`;
3. treats a record whose `code` it does not know as an opaque diagnostic of its
   stated `severity`: it keeps it, counts it, and never drops or downgrades it;
4. treats a known `code` with an unknown `schema_version` as unsupported detail,
   still honoring `code`, `severity`, and `span`;
5. does not depend on `catalog_version` for meaning, only for rendering
   provenance.

### 3.11 Catalog-independent emergency representation (D-11)

Design-only recommendation (encoding: OD-DIAG-7). Cases such as an unreadable
or invalid catalog, a serialization failure, or an unsupported
`format_version` cannot be reported through the catalog path without risking
recursive failure. The emergency record is therefore defined independently of
the catalog:

- It is a fixed-shape ASCII record that contains a fixed marker, the
  `format_version` (or its absence), a `reason` drawn from a small closed
  enumeration compiled into the binary (proposed members: `catalog_unavailable`,
  `catalog_invalid`, `serialization_failed`, `unsupported_format_version`;
  names are proposals and receive no registry code here), and, when known, the
  numeric identity code and severity of the diagnostic being reported.
- It uses no templates, no language selection, no field schema, and no
  allocation: it is written from static data in a single write.
- It cannot recursively fail: the emergency path calls no catalog, renderer, or
  serializer. If the write itself fails, no further diagnostic is attempted and
  the process ends with a documented nonzero exit status that is distinct from
  an ordinary compile error.
- It never makes a result more permissive: an error stays an error (3.5).
- The runtime failure path of `INV-RFP-1`
  ([`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md) 4.1) satisfies
  the same constraints (catalog-independent, allocation-free, no recursive
  failure). Which channel and exit convention each execution profile uses is
  owner decision OD-RFP-1, not decided here.

### 3.12 Canonical registry and atomic allocation (D-12)

Design-only recommendation; storage format and location are OD-DIAG-5.

- **One canonical registry.** Exactly one registry artifact is the authority for
  every identity: code, symbolic name, area, status (`ACTIVE`, `RETIRED`,
  `RESERVED`), `schema_version`, and the ordered field schema. Templates
  (3.3) reference registry entries but are not the identity authority. Any
  other list of identities (the Rust `DiagnosticCode` enum, RFC-proposed names
  such as those in [`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md) 3.9,
  test snapshots) is derived from or checked against the registry and never
  allocates.
- **Proposed names are not allocations.** An RFC that proposes an identity name
  allocates nothing; the registry entry is created only by the allocation
  workflow below.
- **Atomic allocation workflow.** A code is allocated only by a single change
  that adds the registry entry (including its schema and both mandatory
  language templates) and advances that area's `next_code` counter, which lives
  in the registry. The first use of the code lands in the same change or a
  later one, never an earlier one. Two concurrent changes that allocate in the
  same area both edit the same counter, so the second to merge conflicts and
  must rebase and re-allocate; no code is chosen outside the counter.
  The registry validator (3.9) rejects duplicate codes, a counter at or below
  an existing code, reuse of a `RETIRED` code, and an entry without its
  mandatory templates.
- **Retirement and reservation.** A retired code stays in the registry with
  status `RETIRED`. A reserved code (for example the emergency reasons if the
  owner decides to give them codes) is allocated by the same workflow.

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
  crash/finding classification). The runtime failure-policy invariant
  `INV-RFP-1` lives in the memory RFC (4.1) and is referenced here only.
- Governance: [`../governance/architecture-change-control.md`](../governance/architecture-change-control.md)
  for RFC/label handling.
- `rfc-f64-typed-input-foundation.md` (existing, unmodified): its diagnostic
  contract would consume this catalog later; no change made here.

## 7. Owner decisions (Stage B subset, DG-1..DG-7)

Resolved 2026-12-02. In the table below, where DG-n differs from the
originally proposed text in sections 3 and 8, DG-n governs.

| ID | Resolution | Covers |
|---|---|---|
| DG-1 | NR-2: all message text in `dict/messages.json`, embedded with `include_str!` | OD-DIAG-5 for templates |
| DG-2 | Catalog entries hold a map of languages; `ms` and `en` mandatory; adding a language is catalog data, not a compiler change | D-3 |
| DG-3 | Default output = Malay then English; CLI `--lang ms\|en\|both` added in PR-21; precedence: option > default; project/locale inputs deferred | OD-DIAG-3 |
| DG-4 | `Diagnostic` gains `template: &'static str` and `fields: Vec<(String, String)>`; text rendered at output | D-2 |
| DG-5 | F-DIAG-001 fixed in Stage B: `main.rs` span recovery reads structured fields, not prose (PR-21) | — |
| DG-6 | Identity = frozen `DiagnosticCode` names (D17), registry `docs/governance/stage-b-diagnostic-identities.json` (PR-22); `LDX-` numbering deferred | OD-DIAG-1, OD-DIAG-2 |
| DG-7 | Machine-readable output, version window and emergency encoding: deferred | OD-DIAG-4, OD-DIAG-6, OD-DIAG-7 |

Original design-stage table (historical; rows resolved above are superseded):

| ID | Decision | Default if undecided |
|---|---|---|
| OD-DIAG-1 | Identity format and allocation rule (`LDX-<area><number>` proposed) | No new identities allocated |
| OD-DIAG-2 | One-time mapping of existing `DiagnosticCode` variants to stable codes | Existing enum remains the only identity |
| OD-DIAG-3 | Language/profile precedence order | Built-in bilingual default only |
| OD-DIAG-4 | Machine-readable serialization format and version-selection mechanism (3.10), within the D-10 rules | Not selected; tests pin identity/fields in-process only |
| OD-DIAG-5 | Registry storage format and location, and catalog embedding mechanism (3.12) | Not selected |
| OD-DIAG-6 | Compatibility policy choices in D-10: default `format_version`, supported-version window, and whether a `schema_version` may be raised compatibly | Conservative: one `format_version`; no compatible raise |
| OD-DIAG-7 | Emergency representation encoding, reason enumeration, and registry codes (if any) for it (3.11) | Not selected; no emergency encoding exists |
| OD-RFP-1 (= OD-MEM-4 = OD-TEXT-2) | Runtime failure policy `INV-RFP-1` in [`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md) 4.1; this RFC supplies identity and the emergency form only and owns no part of the decision | Not selected. **BLOCKING, UNRESOLVED** |

Decision classes: sections 3.10–3.12 are design-only recommendations; OD items
are owner decisions, none implied by this document; section 8 lists the later
implementation gates.

## 8. Implementation-entry gates

1. Owner design approval recorded.
2. OD-DIAG-1 through OD-DIAG-7 decided; OD-RFP-1 decided where a diagnostic
   is emitted at run time.
3. `current-authority.md` names the work; roadmap rule 1 (RFC approved) holds.
4. A separate bounded PR with an exact migration scope (which existing
   diagnostics move first), `rfc-approved` labelling, and the catalog
   validator included in the same PR.
5. Existing diagnostics end-to-end tests (CPB-2S evidence) must still pass
   unchanged before and after migration.

## 9. Validation and acceptance predicates

Design acceptance (documentation only):

- P-DIAG-1: D-1..D-12 each stated with a rule and a test in section 10.
- P-DIAG-2: fallback paths enumerate all of: missing selected language, missing
  both languages, malformed catalog; each is observable and non-permissive.
- P-DIAG-3: no section prescribes compiler source edits in this change.
- P-DIAG-4: repository-relative links only; `git diff --check` clean; no
  protected path changed.
- P-DIAG-5: D-10 defines canonical record and field ordering, the absent
  optional-field encoding, the four version axes and their independence,
  version negotiation, and consumer behavior for unknown versions, codes, and
  fields.
- P-DIAG-6: D-11 defines an emergency representation that uses no catalog,
  template, or allocation, and states why it cannot fail recursively.
- P-DIAG-7: D-12 designates exactly one canonical registry and an atomic
  allocation workflow, and states that RFC-proposed names allocate nothing.
- P-DIAG-8: the runtime failure policy is referenced to `INV-RFP-1` and
  OD-RFP-1 and is not decided here.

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
| DT-14 | Record ordering: header first, then records in emission order; fields in schema declaration order, identical across `ms`, `en`, and bilingual selection |
| DT-15 | Absent optional field is omitted (no key, no `null`, no sentinel); a present empty text value is distinct; a missing required field is rejected by the validator |
| DT-16 | Version axes: the header carries compiler version, `catalog_version`, and `format_version`, and each record its `schema_version`; changing a template changes only `catalog_version` |
| DT-17 | Negotiation: a supported `format_version` is honored; an unsupported one yields the emergency record and never a substituted version |
| DT-18 | Consumer conformance: a reference consumer ignores unknown optional fields, keeps unknown codes at their stated severity, and rejects an unknown `format_version` |
| DT-19 | Emergency record: with the catalog removed, then corrupted, then with serialization forced to fail, the emergency record is emitted or the documented exit status results; no recursion, no allocation, severity not downgraded |
| DT-20 | Registry: duplicate code, counter at or below an existing code, reuse of a `RETIRED` code, and concurrent allocations in one area are rejected by the validator or surface as a counter conflict |

Test IDs are proposals; implementing PRs must enumerate actual tests.

## 11. Design approval vs implementation authorization

Design approval records the owner's acceptance of this contract only. It does
not add code, change `Diagnostic`, or authorize migration. Implementation
authorization is a separate owner decision recorded in `current-authority.md`
and a bounded PR. Merging this document is neither. No Stage B/CPB-2L closure,
release readiness, or implementation is claimed.

## 12. Rollback / abandonment

- Pre-implementation: mark `WITHDRAWN`/`SUPERSEDED`; nothing to revert.
- A migration PR that fails DT-1..DT-20 or DT-13 regression is reverted in full;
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
| External review item 5: machine-consumer compatibility, emergency representation, single registry and atomic allocation (design-only recommendations; owner decisions OD-DIAG-4..7; later gates: section 8) | 3.10–3.12, 7, 8, 10 (DT-14..DT-20) |
| External review item 4: runtime failure policy referenced to `INV-RFP-1` (owner decision OD-RFP-1) | 3.11, 7 |
| Roadmap section 8: no closure from docs alone | 11 |
