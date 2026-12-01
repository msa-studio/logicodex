# RFC: `core.text` Stage 2

Status: `DRAFT_DESIGN_PROPOSAL` — design only. Owner design approval: not yet
recorded. Implementation authorization: not granted.

Document ID: `RFC-B-TEXT`. Gate: Stage B B-01 docs-only RFC gate.

## 1. Objective

Define the Stage 2 semantic contract of `core.text` named in
[`master-roadmap.md`](master-roadmap.md) Stage B (CPB-2L: "equality, length,
concat, slicing, UTF-8 policy"): arbitrary equality, length semantics, concat,
slice boundaries, UTF-8/byte policy, invalid-input behavior,
allocation/ownership interface, ABI representation, deterministic diagnostics,
and tests — without pre-committing the unresolved memory model
([`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md), OD-MEM-1).

## 2. Authority and ownership

- Stage placement: CPB-2L / Stage B, `NOT_STARTED` per
  [`current-authority.md`](current-authority.md). This RFC does not start it.
- Current baseline (evidence: `lib/core/text.ldx`, `lib/core/text.std.toml`,
  stage 1 contract): `core.text` ships only predicates built on comparison with
  the empty string; general equality between two arbitrary non-empty `String`
  values is documented there as not contract-verified and deferred. This RFC
  asserts nothing beyond that evidence about current behavior.
- Meaning rules are owned by `semantic_gate`; HIR is canonical; LLVM is the sole
  production backend; `LayoutEngine` owns the `String` ABI layout;
  `semantic.rs::Analyzer` is `LegacyReferenceOnly`; unsupported behavior fails
  closed; dormant/`FutureReserved` paths stay inactive; Community and Enterprise
  semantics are isolated.
- Owner: repository owner (`adyabd79`) for design approval and implementation
  authorization.

## 3. Exact scope (proposed semantics)

All rules below are proposed and become normative only after owner design
approval. Items needing a choice are in section 9.

### 3.1 Text value and encoding

- A `String` is an immutable sequence of bytes that is **valid UTF-8** (T-1).
  Validity is an invariant of the type, established at creation (literals,
  conversions, I/O boundaries) and preserved by every operation in this RFC.
- Raw, possibly invalid bytes are not `String`. A separate byte-sequence type is
  out of scope (non-goal); until it exists, any boundary that can produce
  non-UTF-8 input (file/IO, FFI) must apply T-9 (invalid-input behavior).

### 3.2 Length (T-2)

- `length` is defined in **bytes**: the number of UTF-8 code units. It is O(1)
  and total on valid `String`.
- Scalar (Unicode code point) count is a distinct, explicitly named operation
  (`scalar_count`), O(n), never implied by `length`.
- Grapheme or display-width length is out of scope and must not be called
  `length`.

### 3.3 Equality (T-3)

- `==`/`!=` on two `String` values compares byte sequences exactly:
  equal iff same byte length and identical bytes. No Unicode normalization,
  no case folding, no locale. Total, deterministic, and independent of
  allocation or ownership.
- Comparison with `""` remains consistent with the stage 1 behavior
  (`length == 0`).
- Ordering (`<`, `>`) is out of scope for Stage 2.

### 3.4 Concat (T-4)

- `concat(a, b)` returns a new `String` whose bytes are `a` followed by `b`.
  Concatenation of valid UTF-8 is valid UTF-8, so T-1 is preserved without a
  runtime validity check.
- `length(concat(a, b)) == length(a) + length(b)`. If that sum is not
  representable in the target length type, the result is a defined failure
  (diagnostic or trap per section 3.8), never a wrapped length.
- Where the result is stored and who releases it is not specified here
  (section 3.7).

### 3.5 Slice boundaries (T-5)

- `slice(s, start, end)` uses **byte offsets**, half-open `[start, end)`.
- Preconditions: `0 <= start <= end <= length(s)`, and both `start` and `end`
  lie on UTF-8 scalar boundaries (a byte that is not a continuation byte
  `0b10xxxxxx`, or the offset equals `length(s)`).
- Violation of any precondition is a defined failure (section 3.8). The
  operation never clamps, never truncates mid-scalar, and never returns invalid
  UTF-8.
- `slice(s, 0, length(s))` equals `s`; `slice(s, k, k)` is the empty `String`.
- Negative offsets are not supported in Stage 2 (typed-integer rule rejects).

### 3.6 UTF-8 / byte policy (T-6)

- No implicit conversion between `String` and bytes. Any explicit conversion is
  deferred to a separate RFC.
- Source literals must be valid UTF-8; invalid literal bytes are a lexer-level
  rejection with a structured diagnostic (existing behavior is not asserted
  here; the required behavior is stated for tests).
- Overlong encodings, surrogate code points (U+D800–U+DFFF) and code points
  above U+10FFFF are invalid.

### 3.7 Allocation, ownership, and ABI interface (T-7, T-8)

- **No memory-model pre-commitment (T-7).** The semantic contract of `concat`
  and `slice` is expressed purely by value and by the length/bytes relations
  above. Whether a result owns fresh storage, borrows from the input, shares
  via counting, or lives in a region is **not decided here**; it is the first
  slice of the memory model (string ownership). Every test in section 7 must be
  written against observable values only, so it passes under any model that
  satisfies the memory RFC gates.
- Any operation that needs fresh storage must obtain it only through the
  allocation policy defined by the memory RFC. Until that policy is selected,
  `concat` has no authorized implementation; `slice`/equality/length may be
  implemented only if they require no allocation, which is for the owner to
  confirm (OD-TEXT-3).
- **ABI representation (T-8).** The representation of a `String` at the
  call/FFI boundary is a pair (data pointer, byte length). Field order, widths,
  alignment and any capacity/ownership field are defined by `LayoutEngine` per
  target and are not fixed by this RFC. The requirements this RFC places on
  `LayoutEngine`: byte length is explicit (no NUL termination reliance),
  length type is target-sensitive and recorded, and NUL bytes inside a `String`
  are legal data. Exposing `String` to C requires the FFI RFC and is out of
  scope.

### 3.8 Invalid input and failure behavior (T-9)

- Failure modes are exactly: (a) compile-time rejection with a structured
  diagnostic, (b) defined runtime failure with a deterministic outcome chosen
  by the owner (OD-TEXT-2, aligned with OD-MEM-4), (c) never silent continuation
  or clamping.
- Static-checkable violations (constant offsets out of range, invalid literal)
  are compile-time rejections.
- Boundary inputs that may not be UTF-8 (file/IO bytes, FFI) must either be
  validated at the boundary with a typed failure result (for example via the
  `IoError` model in Stage B scope) or be rejected as unsupported. They never
  create a `String` unvalidated.

### 3.9 Deterministic diagnostics (T-10)

Each failure above has a stable identity and structured fields per
[`diagnostic-message-catalog.md`](diagnostic-message-catalog.md). Proposed
identity names (final codes allocated only by the catalog's allocation rule):

| Name | Condition | Structured fields |
|---|---|---|
| `text.slice.out_of_range` | offset outside `[0, length]` or start > end | `start`, `end`, `length` |
| `text.slice.not_on_boundary` | offset not on a scalar boundary | `offset`, `length` |
| `text.length.overflow` | concat length exceeds length type | `left_length`, `right_length`, `max` |
| `text.literal.invalid_utf8` | invalid UTF-8 in a literal | `byte_offset` |
| `text.input.invalid_utf8` | invalid UTF-8 at a boundary | `byte_offset`, `source_kind` |

Messages are rendered in Malay and English from the catalog; neither language
is the identity.

## 4. Non-goals

- Selecting any ownership/allocation strategy or memory model.
- Normalization, case mapping, collation, locale, grapheme clusters, regex.
- Ordering comparison; `String`↔bytes conversion; mutable strings; builders.
- C-string interop, FFI exposure of `String`, `std.io`/`std.file` design
  (only the invalid-input rule above).
- Changing stage 1 predicates' behavior or `lib/core/text.ldx` in this change.

## 5. Rejected alternatives

| Alternative | Reason rejected |
|---|---|
| `length` = scalar count | O(n) on a primitive operation; hides cost; byte length is what slicing and ABI need |
| `length` = grapheme count | Depends on Unicode version and tables; non-deterministic across data updates |
| Slice by scalar index | O(n) and a second index domain; byte offsets plus boundary check are O(1) |
| Clamp or round-to-boundary on bad slice | Silent fallback violates fail-closed |
| Allow invalid UTF-8 inside `String` | Makes every operation partial and `concat`/`slice` validity unprovable |
| Normalizing equality | Needs tables, locale/version dependence; breaks deterministic identity |
| Define `concat` as in-place append | Presupposes mutability and a memory model |
| NUL-terminated representation | Forbids NUL data, hides length, unsafe at boundaries |

## 6. Dependencies

- [`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md): provides the
  allocation/ownership rule; blocks `concat` implementation.
- [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md): provides
  identity and rendering for T-10.
- [`assurance-v1-v2-design.md`](assurance-v1-v2-design.md): fuzz/identity
  coverage of text operations.
- `LayoutEngine` (existing authority): ABI layout of `String`.
- CPB-2L runway order ([`cpb-self-hosting-runway.md`](cpb-self-hosting-runway.md)):
  `core.text` follows `core.prelude`; `core.option`/`core.result` stage 1
  already ship per that record.
- `rfc-f64-typed-input-foundation.md` (existing, unmodified): no dependency.

## 7. Tests (design-level predicates; to be implemented later)

Tests assert observable values only (T-7). Each row is a required test family.

| ID | Predicate |
|---|---|
| TT-1 | Equality: equal strings equal; differ by one byte unequal; differ by length unequal; `""=="""`; NUL-containing strings compare bytewise; precomposed vs decomposed `é` are **unequal** |
| TT-2 | `length` of ASCII, 2-, 3-, 4-byte scalars equals byte count; `scalar_count` of same strings equals scalar count |
| TT-3 | `concat` length law and byte content; `concat(s, "")==s`; `concat("", s)==s` |
| TT-4 | `slice` boundary matrix: `[0,0]`, `[0,len]`, `[len,len]`, start>end, end>len, mid-scalar start, mid-scalar end → each result or exact diagnostic identity and fields |
| TT-5 | Invalid literal: overlong, surrogate, >U+10FFFF, truncated sequence → `text.literal.invalid_utf8` with correct `byte_offset` |
| TT-6 | Boundary invalid input → typed failure, no `String` produced |
| TT-7 | Diagnostics: identity stable, fields exact, Malay and English both render, language switch does not change identity |
| TT-8 | Fail-closed: unsupported text operation or type combination yields a structured rejection, not a default value |
| TT-9 | Ownership-agnostic: the same TT-1..TT-4 suite passes unchanged for every memory-model candidate the owner selects |
| TT-10 | ABI: layout assertion for `String` on each supported target comes from `LayoutEngine`; explicit length, NUL-in-data round trip |
| TT-11 | Stage 1 predicates unchanged (regression) |

Test numbers and names are proposals; the implementing PR must enumerate its
tests in the repository's test-entry accounting.

## 8. Implementation-entry gates

1. Owner design approval of this RFC recorded.
2. OD-TEXT-1 through OD-TEXT-4 decided.
3. Memory RFC: owner approval plus OD-MEM-1 and OD-MEM-4 decided (required for
   `concat` and for runtime-failure behavior); allocation-free operations
   (equality, length, slice) may proceed earlier only if OD-TEXT-3 says so.
4. Diagnostic catalog foundation approved (identity allocation rule available).
5. `current-authority.md` names the work; separate bounded PR with
   `rfc-approved` labelling per
   [`../governance/architecture-change-control.md`](../governance/architecture-change-control.md).
6. Roadmap rule: no start unless authority names it and the RFC is approved.

## 9. Open owner decisions

| ID | Decision | Default if undecided |
|---|---|---|
| OD-TEXT-1 | Confirm byte-length `length` and separate `scalar_count` naming | Byte length proposed; no implementation |
| OD-TEXT-2 | Runtime failure behavior for slice/concat violations (aligned with OD-MEM-4) | Not selected; only compile-time-checkable cases testable |
| OD-TEXT-3 | Which operations may ship before the memory model is selected (equality, length, slice are allocation-free candidates) | None ship before selection |
| OD-TEXT-4 | Source-literal escapes (for example `\xNN`, `\u{...}`) policy | Out of scope; none added |

## 10. Validation and acceptance predicates

Design acceptance (documentation only):

- P-TEXT-1: every item in the objective has a numbered rule (T-1..T-10) and a
  test family (TT-n).
- P-TEXT-2: no rule requires a specific ownership/allocation strategy (grep for
  words such as "owns", "borrows", "refcount" appears only in non-normative
  rejection or neutrality text).
- P-TEXT-3: every failure mode names a diagnostic identity in section 3.9.
- P-TEXT-4: repository-relative links only; `git diff --check` clean; no
  protected path changed.

Implementation acceptance (later; not authorized here): TT-1..TT-11 pass on a
clean checkout, quick gate and full integrity pass, and
fuzz/identity evidence from the assurance harness exists for text operations
before any assurance claim.

## 11. Design approval vs implementation authorization

Design approval records that the owner accepts these semantics. It edits no
source and does not authorize any implementation. Implementation authorization
is a separate owner decision recorded through `current-authority.md` and a
bounded PR. Merging this document is neither. No Stage B/CPB-2L closure,
release readiness, or implementation is claimed.

## 12. Rollback / abandonment

- Before implementation: mark `WITHDRAWN` or `SUPERSEDED`; no code to revert.
- If a rule proves incompatible with the selected memory model or
  `LayoutEngine`, amend through an owner-approved RFC revision; do not
  implement a divergent behavior.
- After a later implementation lands: a failing acceptance test reverts that
  PR in full; the stage 1 predicates remain the fallback surface.

## 13. Traceability

| Requirement (live source) | Section |
|---|---|
| Roadmap Stage B CPB-2L: `core.text` Stage 2 (equality, length, concat, slicing, UTF-8 policy) | 3.1–3.6 |
| Roadmap Stage B: memory model implemented for string ownership; RFC selects model | 3.7 (neutral), 6 |
| Roadmap invariant: fail closed; bilingual diagnostics | 3.8, 3.9 |
| Roadmap section 7.1: V1 fuzzing, V2 identity at Stage B | 6, 10 |
| Stage 1 baseline: general String equality deferred | 2 |
| `current-authority.md`: CPB-2L NOT_STARTED; separate bounded PR | 2, 8, 11 |
