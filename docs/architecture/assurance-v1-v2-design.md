# Assurance V1/V2 Design (Community)

Status: `DRAFT_DESIGN_PROPOSAL` — design only. Owner design approval: not yet
recorded. Implementation authorization: not granted.

Document ID: `RFC-B-ASSURE`. Gate: Stage B B-01 docs-only RFC gate.

**This design document provides no assurance.** Assurance exists only for
corpora, profiles, and revisions on which the harness and tests have actually
executed, with retained evidence (section 10).

## 1. Objective

Define the Community Assurance and Verification layers **V1 (fuzzing)** and
**V2 (dictionary identity)** required by
[`master-roadmap.md`](master-roadmap.md) sections 6 (Stage B) and 7.1, so that
a later bounded implementation has exact claims, boundaries, crash/timeout
handling, replay rules, identity rules, and non-claims.

## 2. Authority and ownership

- Direction: [`master-roadmap.md`](master-roadmap.md) section 7.1 (V1: Stage B
  onward, harness required at B closure; V2: required at B closure) and 7.2
  (Community/Assurance boundary). Current authority:
  [`current-authority.md`](current-authority.md). Neither is changed here.
- Owner: repository owner (`adyabd79`) for design approval and implementation
  authorization.
- This track belongs to **Community**. Tool-qualification artifacts,
  auditor-facing evidence packages, certification-oriented profiles, and
  customer assurance policy belong to the separate Assurance/Enterprise
  edition and are out of scope. Assurance may consume but never redefine
  Community meaning.
- Preserved boundaries: `semantic_gate` is the sole Meaning Authority (V1/V2
  observe it and never define accept/reject); HIR canonical; LLVM sole
  production backend; `semantic.rs::Analyzer` `LegacyReferenceOnly` is not a
  fuzz target or oracle; `LayoutEngine` is not re-implemented by the harness;
  unsupported behavior fails closed; dormant/`FutureReserved` paths inactive
  and not targeted; Community and Enterprise isolated.

## 3. Exact scope

### 3.1 V1 — fuzzing

Targets (roadmap: lexer, parser, HIR lowering, `semantic_gate`), on the
canonical path source → lexer/parser → AST → HIR → `semantic_gate`. LLVM
codegen is **not** a V1 target at Stage B.

Defect definitions (from the roadmap): any panic, abort, hang beyond the
timeout, resource exhaustion, or **silent acceptance** is a defect. Silent
acceptance = an input the oracle rules mark as must-reject that the pipeline
accepts, or an accepted input that yields no diagnostic when a fail-closed rule
requires one. "Resource exhaustion" is a defect only within the explicit
input-size and process limits of 3.3; the claim never extends beyond them.

**Oracle provenance for must-reject cases (V1-P).** Every must-reject case
carries a provenance record, and a case without one is invalid: it cannot
produce `SILENT_ACCEPT_VIOLATION` and cannot count toward any claim. The record
holds the case id, the rule that makes the input invalid, and one provenance
class:

- `SPEC_RULE`: a numbered rule in an approved RFC or specification, or a
  roadmap fail-closed rule, independent of the pipeline's output.
- `EXISTING_TEST`: an existing executable test (named, with its commit) that
  already asserts rejection with a given diagnostic identity.
- `OWNER_DECISION`: an owner decision recorded in an owner-controlled record.

The pipeline's own observed output at the tested commit is never a provenance
class, because deriving "must reject" from what the pipeline rejects makes
silent acceptance undetectable. `semantic.rs::Analyzer` is never a provenance
source (`LegacyReferenceOnly`). A must-reject case whose rule is later
withdrawn is retired with the record kept, not deleted.

Oracles (all deterministic, no network, no wall clock dependence):

- O-1 No panic/abort at any target stage for any byte input.
- O-2 Termination within a fixed per-input budget (section 3.3).
- O-3 Rejected inputs yield at least one structured diagnostic with a stable
  identity (see [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md));
  never a bare panic message.
- O-4 Determinism: the same input twice yields identical outcome class and
  identical diagnostic identities and fields.
- O-5 Stage monotonicity: if the lexer rejects, no later stage reports
  acceptance of the same input.

### 3.2 V2 — dictionary identity

Claim under test: the same program written in Malay spelling and in English
spelling yields an **identical canonical AST and identical HIR**.

Identity rules:

- The dictionary authority is `dict/core_map.json` (existing). V2 reads it; it
  never modifies it and never contains a second keyword table.
- Equivalence is defined per dictionary version: a program P in spelling set S1
  is translated to spelling set S2 by a mechanical keyword substitution derived
  **only** from the dictionary's declared pairs, at token granularity (never
  inside string literals, comments, or identifiers).
- Comparison is on the canonical serialization of the AST and HIR defined in
  3.2.1, with location and spelling fields excluded as classified there.
  Anything excluded must be listed in the versioned classification; an
  unclassified difference is a failure.
- Dictionary identity key = (dictionary content hash, language-pair set,
  translator version, `canon_version`). A V2 result is valid only for that key and is
  invalidated by any change to it.
- Per-language-pack extension: each new language pack adds its own V2 case set;
  a pack without a V2 run carries no identity claim.
- Mixed-spelling programs (some Malay, some English keywords) are in the corpus
  under the validity rules of 3.2.3: identity must hold for any mix those rules
  allow, or the dictionary must reject the mix with a diagnostic.
- Diagnostics identity: for rejected programs, diagnostic identities and fields
  must be identical across spellings, with location-class fields compared by
  the normalized mapping of 3.2.2; rendered text may differ by language only.

#### 3.2.1 Canonical AST/HIR serialization and canonicalization (versioned)

Design-only recommendation; the byte encoding and digest algorithm are owner
decision OD-ASSURE-8. The algorithm carries a `canon_version`; any change to
it, to the node-kind set it covers, or to a field classification below is a new
`canon_version` and invalidates earlier V2 results (it is part of the identity
key, 3.2).

1. **Field classification (closed).** Every node-kind field is classified
   exactly once, in a versioned table, as `SEMANTIC`, `LOCATION`, or
   `SPELLING`. A field present in a node but absent from the table makes the
   canonicalizer fail closed (a V2 failure), never be ignored.
   - `SEMANTIC`: node kind, operators, resolved types, identifier bytes exactly
     as written, literal values (numeric value and type; string bytes after
     escape decoding), child order, and dictionary concept identity of every
     keyword (below).
   - `LOCATION`: spans, byte offsets, line and column, file identity, source
     text slices, comments, and whitespace.
   - `SPELLING`: the surface spelling of a dictionary keyword token. It is
     replaced by the dictionary concept id (the id shared by its Malay and
     English spellings); the spelling itself is not serialized.
2. **Traversal.** Deterministic pre-order following each node kind's declared
   child order. No dependence on hash-map iteration order, pointer values,
   arena indexes, or allocation order.
3. **Per-node record.** Canonical kind tag, then `SEMANTIC` fields in declared
   order, then child count, then children. `LOCATION` and `SPELLING` fields are
   never written. The encoding is self-delimiting and has no maps, only ordered
   lists.
4. **Synthetic names.** Any compiler-generated identifier, node id, or temporary
   (for example in HIR) is renumbered by first occurrence in the traversal, so
   equal programs get equal numbers regardless of creation order.
5. **No normalization of user data.** Identifier bytes and literal contents are
   compared exactly; no Unicode normalization and no case folding.
6. **Comparison.** Two programs are identical iff their canonical byte streams
   are byte-equal. A digest may be reported but is never the comparison.
7. **Both layers.** The procedure applies separately to the AST and to the HIR;
   identity requires both to match.

#### 3.2.2 Normalized location mapping for diagnostics

Translating Malay to English (or the reverse) changes keyword byte lengths, so
raw byte offsets legitimately differ between spellings and must not be
compared. Location-class diagnostic fields (for example the primary span) are
compared through a normalized location: the **token ordinal** in the token
stream plus an **intra-token offset**.

- The translator is token-level (3.2), so it emits a one-to-one map between the
  S1 tokens and the S2 tokens; ordinals are equal by construction.
- For tokens that are not translated (identifiers, literals), the intra-token
  offset is compared exactly; for example `byte_offset` in
  `text.literal.invalid_utf8` ([`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md)
  3.9) is an offset inside a literal and must be equal in both spellings.
- For a keyword token, only the whole token is a valid location; a location
  inside a keyword spelling is a failure.
- Each diagnostic field type in the catalog schema
  ([`diagnostic-message-catalog.md`](diagnostic-message-catalog.md) 3.2) is
  classified `SEMANTIC` (compared exactly), `LOCATION` (compared through the
  mapping), or `INTRA_TOKEN` (compared exactly). An unclassified field type is a
  V2 failure.
- Raw offsets, lines, and columns are never used as a V2 comparison key.

#### 3.2.3 Valid mixed-spelling rules

- **MS-1.** Mixing is at token granularity. A token is wholly one spelling; a
  keyword is never composed from two spellings.
- **MS-2.** A mix is valid for identity iff the dictionary's own lexing of it
  assigns every keyword token a concept id under the language set in the
  identity key. Whether the dictionary permits mixing is determined by
  `dict/core_map.json` and the existing lexer, not by this design.
- **MS-3.** If the dictionary does not permit a mix, the expected outcome is
  rejection with a diagnostic whose identity and `SEMANTIC`/`INTRA_TOKEN` fields
  match across every spelling of the same program. An accepted mix that yields
  a different canonical form is a V2 failure; a mix that is neither identical
  nor rejected is a failure.
- **MS-4.** The translator never rewrites identifiers, literals, or comments.
  An identifier equal to a keyword spelling in any language of the key is a
  collision case. It is kept in the corpus; its expected outcome follows MS-2
  and MS-3. If translating it would change tokenization, the pair is
  classified `TRANSLATION_UNSAFE`, is recorded with the reason, and counts
  toward no identity claim.
- **MS-5.** A mix must be reproducible: the manifest records, per case, the
  token-level choice of spelling used.

### 3.3 Crash, timeout, and resource handling

- **Isolation:** every input runs in a separate process or equivalent isolation
  with CPU-time, wall-time, memory, and output limits fixed in the harness
  configuration (limits are owner decisions, OD-ASSURE-3; the existing stdlib
  contract pattern already records per-case timeouts and output limits, which is
  the precedent).
- **Scope of resource claims.** Any statement about hangs or resource
  exhaustion is bounded by two explicit, recorded limits: a maximum input size
  `L_in` (bytes; owner decision OD-ASSURE-7) and the process limits above. The
  claim covers only inputs of at most `L_in` bytes run under those limits. An
  input larger than `L_in` is outside the claim; the harness includes oversize
  inputs only to check that they are rejected or limit-classified without a
  panic, and a result on them supports no resource claim. No claim is made
  about unbounded input size, other machines, or other limits.
- **Classification (closed set):** `ACCEPTED`, `REJECTED_WITH_DIAGNOSTIC`,
  `PANIC`, `ABORT_OR_SIGNAL`, `TIMEOUT`, `OOM_OR_LIMIT`, `NONDETERMINISTIC`,
  `SILENT_ACCEPT_VIOLATION`. Only the first two are non-defects, and only
  when oracles O-1..O-5 hold.
- **Handling:** each defect input is stored verbatim, minimized by a
  deterministic reducer, assigned a stable finding ID (hash of minimized input
  plus classification plus target stage), and retained with its seed, harness
  version, and commit. A timeout is a defect, not a skip. A harness crash or
  inability to run is `HARNESS_ERROR` and fails the run; it is never counted as
  a pass.
- **Runtime failures of compiled programs.** V1 targets the compiler stages in
  3.1 and does not execute compiled output at Stage B. A defined runtime
  failure under the cross-RFC invariant `INV-RFP-1`
  ([`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md) 4.1; owner
  decision OD-RFP-1, unresolved) is not a compiler defect and is not classified
  by this harness; a compiler panic or abort is a defect and is never treated as
  a defined runtime failure. If the harness is later extended to execute
  compiled programs, the classification of such failures requires OD-RFP-1 to
  be decided first, and until then no claim covers them.
- **Triage rule:** no finding is closed by deleting the input. A fix lands with
  the minimized input promoted to the regression corpus.

### 3.4 Deterministic seeds and replay

- Every run records: harness version, target commit, toolchain versions
  (resolved from live repository authority), dictionary identity key, corpus
  manifest hash, master seed, per-input derived seeds, limits, and platform.
- Generators and mutators use an explicitly seeded PRNG; no ambient entropy,
  time, or thread-scheduling dependence in input generation.
- Replay contract: given the recorded tuple and a finding ID, a single command
  reproduces the same classification, or the harness records
  `NONDETERMINISTIC` (itself a defect).
- Required modes: **bounded deterministic CI run** (fixed seed set and input
  count, same result every time) and **exploratory run** (fresh seeds, results
  recorded but not used for any pass claim until replayed).
- Pass claims come only from the bounded deterministic mode plus the regression
  corpus.

### 3.5 Corpus and profile boundaries

| Corpus | Contents | Claim it supports |
|---|---|---|
| `seed` | Hand-written valid and must-reject programs, both spellings | Baseline coverage of listed constructs only |
| `regression` | Minimized past findings | Specific previously found defect does not recur |
| `generated` | Grammar-aware generation from the supported subset | Behavior over the generated distribution only |
| `mutational` | Mutations of seed/regression | Robustness near known inputs only |
| `v2-pairs` | Spelling pairs from the dictionary-derived translator | Identity for the pairs in the manifest only |

Boundaries:

- Claims are scoped to: the **supported language subset** at the tested commit,
  the **language pairs** in the dictionary identity key, the **target stages**
  in 3.1, and the **execution profiles** actually exercised (freestanding and
  hosted core are separate; a claim for one never extends to the other).
- Constructs that fail closed as unsupported are in the corpus as must-reject
  cases (each with a provenance record, 3.1) and count as correct only if
  rejected with a diagnostic.
- Dormant/`FutureReserved` constructs are excluded from generation; any
  acceptance of one is itself a defect.
- Text and memory features (see [`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md),
  [`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md)) enter the
  generator grammar only after they are implemented and authorized; until
  then they are not covered and no claim covers them.
- Corpus changes are versioned; the manifest hash is part of every result.

### 3.6 Allowed claims (evidence-bounded)

A claim is allowed only in this form, with all bracketed items filled from
retained evidence:

> "On commit `<sha>`, harness `<version>`, corpus manifest `<hash>`, dictionary
> identity key `<key>` (including `canon_version`), profile `<profile>`: `<N>`
> inputs of at most `<L_in>` bytes across `<targets>` produced no defects under
> oracles O-1..O-5 (must-reject cases: `<P>` with recorded provenance) with
> process limits `<limits>`; V2 identity held for `<M>` pairs."

Nothing broader is allowed. In particular, results for one corpus, seed set,
commit, dictionary version, language pair, or profile are not extended to
others.

### 3.7 Explicit non-claims

This design and any harness run based on it do **not** claim: absence of bugs;
memory safety; semantic correctness or compiler correctness; backend (LLVM)
correctness; security or vulnerability freedom; completeness of coverage;
safety-critical suitability or tool qualification; certification readiness;
V3–V6 status; Stage B or CPB-2L closure; release readiness. Coverage metrics,
if reported, are descriptive and not a pass criterion unless the owner defines
a threshold (OD-ASSURE-4).

## 4. Non-goals

- Implementing a harness, corpora, or CI jobs in this change.
- V3–V6 (policy model checking, differential execution, formal core, audit).
- Fuzzing LLVM, linker, OS, or the Rust standard library.
- Proof of whole-compiler correctness; proof maintenance blocking development.
- Enterprise tool-qualification or customer assurance policy.
- Requiring any specific fuzzing engine (selection is OD-ASSURE-1).

## 5. Rejected alternatives

| Alternative | Reason rejected |
|---|---|
| Count harness existence or this design as assurance | Violates evidence-bounded claims invariant |
| Treat timeouts as skips | Hides hangs; fail-closed requires defect status |
| Unseeded/ambient-entropy fuzzing as pass evidence | Not replayable |
| V2 via textual diff of source | Spelling differs by design; must compare canonical AST/HIR |
| V2 translator with its own keyword table | Creates a second dictionary authority |
| Fuzz LLVM codegen at Stage B | Roadmap target list excludes it; backend diffing is V4 (Stage D) |
| Use `semantic.rs::Analyzer` as oracle | `LegacyReferenceOnly`; no production role |
| Delete failing inputs to restore green | Destroys evidence |

## 6. Dependencies

- Live: `dict/core_map.json`; canonical pipeline stages; existing contract-test
  timeout/output-limit conventions (`lib/core/*.std.toml`).
- Diagnostics identity for O-3/O-4:
  [`diagnostic-message-catalog.md`](diagnostic-message-catalog.md) (until it is
  implemented, O-3 uses existing diagnostic codes; no claim about stable
  identity is made).
- Coverage extension: [`rfc-core-text-stage-2.md`](rfc-core-text-stage-2.md),
  [`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md).
- Roadmap Stage B exit conditions and section 8 closure rules, section 7.1.

## 7. Open owner decisions

| ID | Decision | Default if undecided |
|---|---|---|
| OD-ASSURE-1 | Fuzzing engine/tooling and where harness code lives | None selected; no harness |
| OD-ASSURE-2 | CI placement (per-PR bounded run vs scheduled) and input counts | Not set |
| OD-ASSURE-3 | Per-input CPU/wall/memory/output limits | Not set |
| OD-ASSURE-4 | Coverage threshold, if any, as a gate | None; coverage descriptive only |
| OD-ASSURE-5 | Retention location and period for findings and corpora | Not set |
| OD-ASSURE-6 | Language pairs in scope at Stage B (Malay/English proposed) | Malay/English only |
| OD-ASSURE-7 | Maximum input size `L_in` that bounds every resource claim (3.3) | Not set; no resource-exhaustion claim may be made |
| OD-ASSURE-8 | Canonical serialization byte encoding, digest algorithm, and the initial field-classification table for `canon_version` 1 (3.2.1) | Not selected; no V2 run is valid |
| OD-ASSURE-9 | Acceptable provenance classes for must-reject cases (3.1: `SPEC_RULE`, `EXISTING_TEST`, `OWNER_DECISION`) and where provenance records live | The three classes as written; no must-reject case without a record |
| OD-RFP-1 (= OD-MEM-4 = OD-TEXT-2) | Runtime failure policy `INV-RFP-1` ([`rfc-stage-b-memory-model.md`](rfc-stage-b-memory-model.md) 4.1). This RFC only references it and owns no part of the decision | Not selected. **BLOCKING, UNRESOLVED** for any harness extension that executes compiled programs |

Decision classes: sections 3.1–3.3 recommendations are design-only; OD items
are owner decisions, none implied by this document; section 8 lists the later
implementation gates.

## 8. Implementation-entry gates

1. Owner design approval recorded.
2. OD-ASSURE-1 through OD-ASSURE-9 decided.
3. `current-authority.md` names the work; RFC approved (roadmap rule 1);
   separate bounded PR with `rfc-approved` labelling per
   [`../governance/architecture-change-control.md`](../governance/architecture-change-control.md).
4. Any new dependency (fuzzing engine) approved separately by the owner under
   the anti-bloat invariant.
5. The harness must not modify compiler source behavior; any defect fix is a
   separate bounded change.

## 9. Validation and acceptance predicates

Design acceptance (documentation only):

- P-ASSURE-1: allowed-claim template (3.6) and non-claims (3.7) present.
- P-ASSURE-2: crash, timeout, and harness-error classes are closed and every
  class has a handling rule.
- P-ASSURE-3: replay tuple (3.4) and dictionary identity key (3.2) fully
  specified.
- P-ASSURE-4: the statement that design provides no assurance appears at the top
  and in section 10.
- P-ASSURE-5: repository-relative links only; `git diff --check` clean; no
  protected path changed.
- P-ASSURE-6: 3.2.1 gives a versioned canonicalization algorithm with a closed
  `SEMANTIC`/`LOCATION`/`SPELLING` classification; 3.2.2 compares locations by
  token ordinal plus intra-token offset and never by raw offset; 3.2.3 states
  the mixed-spelling validity rules.
- P-ASSURE-7: 3.1 requires oracle provenance for every must-reject case and
  excludes observed pipeline output as provenance.
- P-ASSURE-8: every resource claim is scoped to `L_in` and the process limits
  (3.3), and the 3.6 template carries both.
- P-ASSURE-9: the runtime failure policy is referenced to `INV-RFP-1` and
  OD-RFP-1 and is not decided here.

Implementation acceptance (later; not authorized here):

| ID | Predicate |
|---|---|
| AT-1 | Two runs with the same recorded tuple produce identical classifications |
| AT-2 | A planted panic, a planted infinite loop, and a planted silent-accept case in a test target are classified `PANIC`, `TIMEOUT`, `SILENT_ACCEPT_VIOLATION` respectively |
| AT-3 | A harness failure yields `HARNESS_ERROR` and a failing exit status |
| AT-4 | Finding minimization is deterministic and the stored input reproduces by finding ID |
| AT-5 | V2 passes for every pair in the manifest; a deliberately mistranslated pair fails |
| AT-6 | Changing one dictionary entry changes the identity key and invalidates prior V2 results |
| AT-7 | Mixed-spelling cases are either identical or rejected with matching diagnostics |
| AT-8 | Harness runs read dictionary and corpus but modify neither |
| AT-9 | Excluded/dormant constructs are never generated; their acceptance is reported as a defect |
| AT-10 | Result report contains exactly the 3.6 fields and no broader claim text |
| AT-11 | Canonicalization: two spellings of one program yield byte-equal canonical AST and HIR streams; a `LOCATION`-only change (whitespace, comments, offsets) leaves the stream unchanged; a `SEMANTIC` change alters it; an unclassified field fails closed |
| AT-12 | Synthetic-name renumbering: programs differing only in compiler-generated name creation order yield equal streams |
| AT-13 | Location mapping: a diagnostic on a program and on its translation compares equal through token ordinal plus intra-token offset although raw offsets differ; a raw-offset comparison is never used |
| AT-14 | Mixed spelling: a permitted mix is identical to its pure-spelling forms; a non-permitted mix is rejected with matching identities; a collision case is identical, rejected consistently, or classified `TRANSLATION_UNSAFE` and excluded from the count |
| AT-15 | Provenance: a must-reject case without a provenance record, or whose only source is observed pipeline output, is refused by the harness and cannot yield `SILENT_ACCEPT_VIOLATION` |
| AT-16 | Resource scope: the result report states `L_in` and the process limits; an input above `L_in` is never counted toward a resource claim |

## 10. Design approval vs implementation authorization

**Design documents provide no assurance until the harness/tests execute.**
Design approval records the owner's acceptance of this contract only. It builds
no harness and authorizes no implementation. Implementation authorization is a
separate owner decision recorded in `current-authority.md` and a bounded PR.
Even after implementation, assurance is limited to executed, retained,
replayable evidence under section 3.6. Merging this document claims no Stage B
or CPB-2L closure, no release readiness, and no assurance.

## 11. Rollback / abandonment

- Pre-implementation: mark `WITHDRAWN`/`SUPERSEDED`; nothing to revert.
- A harness PR that fails AT-1..AT-16 is reverted in full.
- If the harness proves non-replayable or too costly, the owner may abandon V1
  (marking `ABANDONED` here); in that case no V1 claim of any kind may be made,
  and the roadmap's Stage B closure requirement for V1 stays unmet until the
  owner amends the roadmap through its own change-control.
- Findings and corpora recorded before abandonment are retained as history.

## 12. Traceability

| Requirement (live source) | Section |
|---|---|
| Roadmap Stage B scope: V1 fuzzing harness and V2 dictionary identity tests | 3.1, 3.2 |
| Roadmap 7.1 V1: lexer, parser, HIR lowering, `semantic_gate`; panic or silent acceptance is a defect | 3.1 |
| Roadmap 7.1 V2: same program in Malay and English → identical canonical AST and HIR | 3.2 |
| Roadmap 7.1 gate status: harness required at B closure | 8, 10 (no closure claimed) |
| Roadmap 7.2: Community/Assurance boundary; no safety-critical suitability claim | 2, 3.7 |
| Roadmap invariant: evidence-bounded claims | 3.6, 3.7 |
| Roadmap invariant: bilingual identity (`dict/core_map.json`) | 3.2 |
| External review item 6 (V2): versioned canonical AST/HIR serialization, semantic vs location fields, normalized location mapping, mixed-spelling rules (design-only recommendations; owner decision OD-ASSURE-8; later gate: section 8; tests AT-11..AT-14) | 3.2.1–3.2.3, 7, 9 |
| External review item 6 (V1): oracle provenance for must-reject cases; resource claims scoped to input-size and process limits (owner decisions OD-ASSURE-7, OD-ASSURE-9; tests AT-15, AT-16) | 3.1, 3.3, 3.6, 7, 9 |
| External review item 4: runtime failure policy referenced to `INV-RFP-1` (owner decision OD-RFP-1) | 3.3, 7 |
| `current-authority.md`: Stage B / CPB-2L `NOT_STARTED`; separate bounded PR | 8, 10 |
