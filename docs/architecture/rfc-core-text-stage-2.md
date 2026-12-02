# RFC: `core.text` Stage 2

Status: `APPROVED_WITH_RESOLUTIONS_TX_1_TX_10` — owner design approval recorded
2026-12-01
([`../governance/stage-b-rfc-design-approval.json`](../governance/stage-b-rfc-design-approval.json));
approved on 2026-12-02 with resolutions TX-1..TX-10 (section 9) by owner
`adyabd79`, section 12 of
[`../governance/stage-b-master-decisions-and-pr-plan.md`](../governance/stage-b-master-decisions-and-pr-plan.md)
(section 4.1; machine-readable in
[`../governance/stage-b-decisions-final.json`](../governance/stage-b-decisions-final.json)).
Implementation is authorized only through plan cards PR-07 (text operations),
PR-08 (`PAPAR` text output) and PR-18 (`std.path`); none is implemented by this
document. `core.text` Stage 2 closure: NOT recorded.

Historical text: sections 1–8 and 10–13 are the original design proposal and
are preserved. Where they say "unresolved", "BLOCKING" or "not selected"
(OD-TEXT-1..5, OD-RFP-1, OD-MEM-1), section 9 below and the decision records
govern. Where the original `concat`/`slice` signatures differ from TX-6, TX-6
governs (in-place forms).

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
  `concat` has no authorized implementation.
- **Operation sequencing relative to OD-MEM-1 (T-7a).**
  - `length` and equality read the payload and its byte length and produce a
    non-`String` result (an integer or a boolean). They create no `String`, so
    they involve no allocation, ownership, or lifetime decision. They may be
    considered for implementation before OD-MEM-1 only if the owner confirms
    (OD-TEXT-3) that they are independent of OD-MEM-1, that is, their contract
    uses nothing beyond the abstract ABI contract in T-8.
  - `slice` returns a `String`. Its result either refers to the input's
    storage (a lifetime relation) or occupies new storage (an allocation
    decision), and either choice is an ownership decision. `slice` therefore
    requires the ownership, lifetime, and allocation decisions of the memory RFC
    and is sequenced after OD-MEM-1, like `concat`. This replaces any reading
    that `slice` is an allocation-free early candidate.
  - `concat` requires fresh storage and is sequenced after OD-MEM-1.
- **ABI representation (T-8): abstract, ownership-neutral contract.** At any
  call/FFI boundary, a `String` is abstractly (a) a byte-addressable payload
  holding the UTF-8 bytes and (b) an explicit byte length. This RFC fixes only
  that abstraction. Physical fields, indirection (whether the payload is held
  inline, behind a pointer, or behind a header), field order, widths,
  alignment, any ownership or capacity metadata, and the calling convention
  are not fixed here: they are left to `LayoutEngine` (per target) and to the
  selected memory RFC. The requirements this RFC places on that later
  definition: byte length is explicit (no NUL termination reliance); the length
  type is target-sensitive and recorded; NUL bytes inside a `String` are legal
  data; and the definition must not make T-1..T-6 depend on a particular
  ownership strategy. Exposing `String` to C requires the FFI RFC and is out of
  scope.

### 3.8 Invalid input and failure behavior (T-9)

- Failure modes are exactly: (a) compile-time rejection with a structured
  diagnostic, (b) defined runtime failure governed by the cross-RFC invariant
  `INV-RFP-1` ([`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md)
  4.1), whose per-profile failure action, emission, exit, unwinding, and
  freestanding observability are the single owner decision OD-RFP-1 (OD-TEXT-2
  is that decision, not a separate one), (c) never silent continuation or
  clamping. This RFC does not restate or vary `INV-RFP-1`.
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
  allocation/ownership rule; blocks `slice` and `concat` implementation; also
  hosts `INV-RFP-1` (4.1), the runtime failure-policy invariant this RFC
  references.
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
| TT-10 | ABI: layout assertion for `String` on each supported target comes from `LayoutEngine`, not from this RFC; the test asserts only the T-8 abstraction (payload reachable, explicit byte length, NUL-in-data round trip) |
| TT-11 | Stage 1 predicates unchanged (regression) |

Test numbers and names are proposals; the implementing PR must enumerate its
tests in the repository's test-entry accounting.

## 8. Implementation-entry gates

1. Owner design approval of this RFC recorded.
2. OD-TEXT-1 through OD-TEXT-5 decided.
3. Memory RFC: owner approval plus OD-MEM-1 and OD-RFP-1 (= OD-MEM-4) decided.
   Required for `slice` and `concat` (ownership, lifetime, allocation) and for
   any runtime-failure behavior. Only equality and length may proceed earlier,
   and only if OD-TEXT-3 confirms they are independent of OD-MEM-1 (T-7a).
4. Diagnostic catalog foundation approved (identity allocation rule available).
5. `current-authority.md` names the work; separate bounded PR with
   `rfc-approved` labelling per
   [`../governance/architecture-change-control.md`](../governance/architecture-change-control.md).
6. Roadmap rule: no start unless authority names it and the RFC is approved.

## 9. Owner decisions and resolutions TX-1..TX-10

Resolved 2026-12-02. These resolutions amend sections 3 and 8 where they differ.

| ID | Resolution |
|---|---|
| TX-1 (OD-TEXT-1) | `length` = bytes. Scalar count is separate: `text_scalar_count(t) -> I64` |
| TX-2 (OD-TEXT-2) | = D1 failure policy (`INV-RFP-1`). Runtime IDs: 1002 capacity, 1003 range, 1004 not on a UTF-8 scalar boundary, 1005 invalid byte for text |
| TX-3 (OD-TEXT-3) | Moot: OD-MEM-1 is decided (D10); all operations may ship |
| TX-4 (OD-TEXT-4) | No new literal escapes in Stage B |
| TX-5 (OD-TEXT-5) | Abstract ABI accepted. Physical layouts: literal `String` = existing pointer form (Copy, static); `STR[N]` = `{U32 len, bytes[N]}` via `LayoutEngine` |
| TX-6 | The RFC's value-returning `concat`/`slice` are realised in place under D7: `text_append(UBAH dst, src)`, `text_slice(UBAH dst, src, start, end)` with half-open byte offsets `[start, end)` |
| TX-7 | UTF-8 invariant holds for every `STR[N]`: literals validated by the lexer; `text_append` preserves validity; `text_slice` checks scalar boundaries (1004); `text_push_byte` accepts only ASCII 0–127 (1005 otherwise); I/O input validated (`IoError::InvalidUtf8`) |
| TX-8 | `==` and `!=` supported between text values (`STR[N]` with `STR[M]` or with a literal), lowered to the same code as `text_eq`; ordering `<`/`>` stays out of scope |
| TX-9 | Stage B intrinsic set (English names in code; Malay aliases only in `dict/core_map.json`): `text_len`, `text_eq`, `text_append`, `text_copy`, `text_clear`, `text_slice`, `text_byte_at`, `text_push_byte`, `text_append_i64`, `text_scalar_count` |
| TX-10 | `core.text` Stage 2 API = these intrinsics; `lib/core/text.std.toml` documents them; the Stage 1 emptiness helpers stay |

Memory-relevant rules (D12): no borrowed views; results written into an
`UBAH dst: STR[N]`; every capacity overflow → 1002; every range or boundary
violation → 1003/1004.

Original design-stage table (historical; superseded by the resolutions above):

| ID | Decision | Default if undecided |
|---|---|---|
| OD-TEXT-1 | Confirm byte-length `length` and separate `scalar_count` naming | Byte length proposed; no implementation |
| OD-TEXT-2 (= OD-RFP-1 = OD-MEM-4) | Runtime failure behavior for slice/concat violations under `INV-RFP-1`; one shared decision, not a text-specific one | Not selected; only compile-time-checkable cases testable. **BLOCKING, UNRESOLVED** |
| OD-TEXT-3 | Whether equality and length may ship before OD-MEM-1 because they are independent of it (T-7a). `slice` and `concat` cannot: they need ownership/lifetime/allocation decisions | None ship before selection |
| OD-TEXT-5 | Confirm the abstract ABI contract (T-8) as the only ABI statement in this RFC, leaving physical layout to `LayoutEngine` and the memory RFC | Abstract contract only; no layout fixed |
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
- P-TEXT-5: T-8 states only the byte-addressable-payload-plus-explicit-byte-length
  abstraction and names no physical field, indirection, ownership metadata, or
  calling convention; no other section describes a pointer/length pair.
- P-TEXT-6: T-7a places `slice` and `concat` after OD-MEM-1, permits `length`
  and equality earlier only through OD-TEXT-3, and sections 3.7, 8, and 9 agree.
- P-TEXT-7: the runtime failure behavior is referenced to `INV-RFP-1` and
  OD-RFP-1 and is not restated or resolved here.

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
| External review item 3: ownership-neutral abstract ABI contract; explicit slice/concat sequencing (design-only recommendation; owner decisions OD-TEXT-3, OD-TEXT-5; later gate: section 8 item 3) | 3.7 (T-7a, T-8), 8, 9, 10 |
| External review item 4: runtime failure referenced to `INV-RFP-1` (owner decision OD-RFP-1) | 3.8, 9 |
