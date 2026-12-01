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
requires one.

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
- Comparison is on canonical, serialization-stable forms of the AST and HIR
  with spans and source spelling excluded. Anything excluded must be listed in
  a versioned exclusion list; an unlisted difference is a failure.
- Dictionary identity key = (dictionary content hash, language-pair set,
  translator version). A V2 result is valid only for that key and is
  invalidated by any change to it.
- Per-language-pack extension: each new language pack adds its own V2 case set;
  a pack without a V2 run carries no identity claim.
- Mixed-spelling programs (some Malay, some English keywords) are in the corpus:
  identity must hold for any consistent token-level mix the dictionary allows,
  or the dictionary must reject the mix with a diagnostic.
- Diagnostics identity: for rejected programs, diagnostic identities and fields
  must be identical across spellings; rendered text may differ by language only.

### 3.3 Crash, timeout, and resource handling

- **Isolation:** every input runs in a separate process or equivalent isolation
  with CPU-time, wall-time, memory, and output limits fixed in the harness
  configuration (limits are owner decisions, OD-ASSURE-3; the existing stdlib
  contract pattern already records per-case timeouts and output limits, which is
  the precedent).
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
  cases and count as correct only if rejected with a diagnostic.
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
> identity key `<key>`, profile `<profile>`: `<N>` inputs across `<targets>`
> produced no defects under oracles O-1..O-5 with limits `<limits>`; V2 identity
> held for `<M>` pairs."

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

## 8. Implementation-entry gates

1. Owner design approval recorded.
2. OD-ASSURE-1 through OD-ASSURE-6 decided.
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
- A harness PR that fails AT-1..AT-10 is reverted in full.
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
| `current-authority.md`: Stage B / CPB-2L `NOT_STARTED`; separate bounded PR | 8, 10 |
