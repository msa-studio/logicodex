# Master Roadmap Addendum 01 — Assurance, Interop Safety, Tooling and Community

Status: Approved amendment — folded into master-roadmap.md
Amends: [`master-roadmap.md`](master-roadmap.md)
Baseline: `origin/main` at `1c51c2cdb71046ea5307f5aba15ef9ce2f3d534e` (merge of PR #117, CPB-2S and Stage A closed)
Recorded: 2026-12-01

## 1. Purpose and effect

This addendum records how Logicodex goes beyond functional completion of
stages A–H: stronger assurance, safer C interoperability, earlier tooling, a
general language-pack system, and an open community. It also refreshes the
roadmap's current-position snapshot.

Provenance note (2026-12-01): approved by the owner (`Incorporate tambahan
ke dalam roadmap`) and folded into `master-roadmap.md` with `CHANGELOG.md` in
one change. This file is now a provenance record with no independent
authority; `master-roadmap.md` governs. Sections 3–8 were folded: section 6
(Community and Assurance boundary) as roadmap section 7.2, and section 7
(considered and not adopted) as roadmap section 10.1.

Effect rules:

1. Owner approval has been applied. [`master-roadmap.md`](master-roadmap.md)
   governs direction, and [`current-authority.md`](current-authority.md)
   remains the active execution sequence.
2. Approval was applied by folding sections 3–8 into `master-roadmap.md`
   under its section 11 change control, in one change with `CHANGELOG.md`.
   This file is now a provenance record.
3. Nothing here authorizes implementation. Each item still needs its stage
   RFC and the stage's entry gate.
4. Nothing here changes the active sequence, the Stage B transition record, or
   any protected surface named in
   `docs/governance/stage-b-transition-authorization.json`.

## 2. Refreshed current position

Replaces section 3 of `master-roadmap.md`, which still describes the
pre-closure state at `9a16258`. Status facts below are copied from
`current-authority.md` and the governance JSON records; those records win on
any conflict.

- **Toolchain:** LLVM 23.1.6 and Rust 1.100.0 across CI, release workflow,
  Makefile and contributor docs.
- **Stage A:** `CLOSED`. CPB-2S items 1–3 closed by owner decision
  `CPB2S_AND_STAGE_A_CLOSED` (2026-12-01) against baseline `bf01548`, record
  `docs/governance/cpb2s-stage-a-closure.json`. Component evidence: PRs #104,
  #105, #108, #109.
- **Closure evidence:** clean-checkout full gate passes; full integrity with
  656 enumerated test entries.
- **Release qualification workflow:** Linux x86_64, macOS x86_64 and macOS
  aarch64 qualified (`publish=false`), record
  `docs/governance/macos-qualification-closure.json`. This is workflow
  qualification, not a release.
- **Stage B / CPB-2L:** `NOT_STARTED`. Planning and implementation are
  authorized through a separate bounded PR
  (`stage-b-transition-authorization.json`). Overall CPB-2 remains open until
  CPB-2L closes.
- **Stage B design input:** `rfc-f64-typed-input-foundation.md` is an
  owner-approved design with implementation authorization pending. *(Incorporation
  note, 2026-12-01: this claim was checked against the repository at the
  baseline. The file is present and tracked at
  `docs/architecture/rfc-f64-typed-input-foundation.md`; its own header reads
  "Owner-approved design; implementation authorization pending". It authorizes
  no implementation.)*

## 3. New invariant — evidence-bounded claims

Added to section 4 of `master-roadmap.md`:

- **Evidence-bounded claims.** No document, release note or diagnostic may
  claim formal proof, memory safety, sandboxing, or suitability for
  safety-critical use beyond the evidence actually produced for that exact
  scope and profile. Every execution profile states its guarantees and its
  non-guarantees explicitly; a profile without a check is labelled unchecked,
  not safe.

## 4. New cross-stage track — Assurance and Verification (Community)

Added as a row group to section 7 of `master-roadmap.md`. Each layer is cheap
enough for a small team and strengthens the existing fail-closed invariant.

| Layer | What | Stage | Gate status |
|---|---|---|---|
| V1 Fuzzing | Coverage-guided fuzzing of lexer, parser, HIR lowering and `semantic_gate`; any panic or silent acceptance is a defect | B onward | Harness required at B closure; continuous after |
| V2 Dictionary identity | The same program in Malay and English spelling produces an identical canonical AST and HIR | B onward | Required at B closure; extended per language pack |
| V3 Policy model checking | The capability and FFI policy decision logic modelled in a small checker (Alloy, TLA+ or equivalent) | C (FFI policy), E (runtime capabilities) | Required for each policy surface at its stage closure |
| V4 Differential execution | Interpreter (LIM-2) and LLVM outputs compared on the conformance suite | D onward | Required at D closure |
| V5 Formal core semantics | Mechanized semantics for the canonical HIR core subset, including the memory model's core calculus | D | Required for the subset only |
| V6 Independent audit | Third-party security review of compiler, FFI boundary and runtime | G | Required for Stable 1.0 |

Non-goals of this track: a formal proof of the whole compiler; a formal proof
attached to every stage; proof maintenance that blocks ordinary development.

## 5. Stage amendments

### Stage B — Usable Core (additions)

- **Memory model RFC scope.** The RFC must evaluate generational references,
  reference counting, regions/arenas and mutable value semantics before
  selecting a model. Importing another language's borrow checker is not the
  default. The RFC must state, per execution profile, which memory errors are
  prevented statically, which are checked at runtime, and which are
  unchecked.
- **Diagnostic message catalog foundation.** Diagnostic identity (code and
  structured fields) is separated from rendered text, so additional languages
  are added as catalog entries without compiler changes. Malay and English
  remain mandatory.
- **V1 fuzzing harness** and **V2 dictionary identity tests** (section 4).

### Stage C — C Ecosystem Integration (additions)

- **Verified layout for generated bindings.** `lod bind` also generates a
  C-side check file asserting `sizeof`, `alignof` and `offsetof` for every
  bound type, compiled with the target's real C compiler, plus ABI round-trip
  tests for every by-value struct signature. A binding without passing checks
  is not accepted.
- **Ownership and nullability contracts.** Ownership, borrowing and
  nullability are declared in a reviewable contract annotation file per
  library. They are never inferred from headers.
- **Boundary checks.** In checked profiles, nullable pointers crossing the FFI
  boundary are checked at runtime with bilingual diagnostics. Opaque C
  resources (for example `sqlite3*`) are wrapped in generational handles so
  use-after-close fails closed.
- **Per-function FFI policy.** `ffi.allow` policy is expressed per function,
  not per library. This controls which C functions Logicodex code may call;
  it does not constrain what the C code does internally (see Stage E).
- **Tooling moved forward from Stage D:** LSP foundation — bilingual
  diagnostics, go-to-definition and hover types — and DWARF line-table debug
  information sufficient for source-level breakpoints in a native debugger.
- **Community foundation:** public RFC process, `CONTRIBUTING.md`, code of
  conduct and a contributor ladder, published with the Beta.
- **V3 policy model** for FFI policy decisions.

### Stage D — Language Maturity & Bootstrap (additions)

- LSP completion and rename (remaining LSP scope after Stage C).
- **V4 differential execution** and **V5 formal core semantics**, including
  the memory model core calculus.

### Stage E — Runtime & Web (additions)

- **Sandboxed C library profile.** Behavioral policy over C code (for example
  "may write this database file, may not open network sockets") is enforced
  only through isolation: an OS sandbox (seccomp-bpf and Landlock on Linux)
  and/or running the C library inside a WASM sandbox in the style of RLBox.
  Policy is declared alongside `ffi.allow`. In-process C code without a
  sandbox is documented as unconstrained.
- **Actor memory isolation.** Actor heaps are isolated with capability-scoped
  allocators; cross-actor data moves by copy or explicit transfer.
- **Zero-cost-when-unused runtime capabilities.** Runtime capability checks
  occur only at FFI and mailbox boundaries. A benchmark gate proves no
  measurable regression for programs that do not select the runtime profile,
  and no loss of LLVM inlining or vectorization inside actor bodies.
- **V3 policy model** for runtime capability decisions.

### Stage F — Platform Qualification (additions)

- Full debugger support on every qualified platform (variables, types and
  stepping), extending the Stage C line-table baseline.

### Stage G — Production Community Compiler (additions)

- **Language-pack system.** Surface syntax is a projection of the canonical
  AST: `ldx fmt --lang=<pack>` re-renders any source in any approved pack.
  A third approved pack (Bahasa Indonesia proposed) with V2 identity evidence
  and a complete diagnostic catalog is the proof of generality.
- **V6 independent security audit.**
- **Governance transition.** Once at least three active maintainers exist, a
  technical steering committee or foundation charter replaces owner-only
  closure authorization for Community decisions.

## 6. Community and Assurance boundary

The Assurance / Enterprise edition remains separate and private. To avoid
duplicated work and to keep Community trustworthy on its own:

| Belongs to Community | Belongs to Assurance |
|---|---|
| Fail-closed compiler, V1–V6 verification layers | Tool qualification artifacts (for example IEC 61508 / DO-330 style evidence) |
| FFI boundary checks, generational handles, verified binding layout | Auditor-facing trace and evidence packages |
| Sandboxed C library profile | Extended formal proofs beyond the Community core subset |
| Formal core semantics for the HIR subset | Certification-oriented safety-critical profiles |
| Independent security audit for Stable 1.0 | Customer-specific assurance policy |

Assurance may consume Community meaning but must not redefine it (existing
locked fact). Community must not claim safety-critical suitability.

## 7. Considered and not adopted as stated

| Proposal | Decision | Reason |
|---|---|---|
| Formal proof of every invariant at every stage closure | Replaced by section 4 layers | Proof maintenance at that scale would halt a small team |
| Whole-language memory safety proof without any borrow-style or runtime mechanism | Replaced by Stage B RFC plus V5 core proof | Static use-after-free and data-race freedom requires ownership typing, GC, or runtime checks |
| Language-level enforcement of what in-process C code may do | Replaced by Stage E sandbox profile | C code shares the address space; only isolation can constrain it |
| Formally SMT-proved bindings | Replaced by compiled C layout assertions and ABI round-trip tests | Equivalent assurance for layout at far lower cost; ownership cannot be derived from headers |
| Full LSP, debugger and registry at Beta | Partially adopted (Stage C LSP foundation and line tables) | Full scope would delay Beta |
| Steering committee before contributors exist | Deferred to Stage G with a maintainer threshold | Governance without members is overhead |
| Arbitrary organization dictionaries in shared code | Not adopted | Fragments readability; approved packs plus projection instead |
| Safety-critical use "with full confidence" in Community | Not adopted | Requires tool qualification, which is Assurance scope |

## 8. Proposed recorded decisions

To be appended to section 10 of `master-roadmap.md` on approval:

11. Claims are evidence-bounded per scope and profile (section 3).
12. A Community Assurance and Verification track (V1–V6) runs across stages.
13. The memory model is selected by RFC after evaluating non-borrow-checker
    models, with per-profile guarantees stated.
14. Generated C bindings require compiled layout assertions and explicit
    ownership/nullability contracts.
15. LSP foundation and DWARF line tables move to Stage C.
16. Behavioral control over C libraries is provided only by the Stage E
    sandbox profile.
17. Surface syntax is a projection over the canonical AST; a third approved
    language pack is a Stage G proof.
18. Governance opens progressively: public RFCs at Beta, steering committee
    or foundation at Stage G once the maintainer threshold is met.

## 9. Application checklist

On owner approval, one change applies:

- `master-roadmap.md`: replace section 3 with section 2 of this addendum; add
  the section 3 invariant to section 4; add the section 4 track to section 7;
  merge section 5 into the stage entries in section 6; add the Assurance row
  to the section 9 capability matrix; append section 8 decisions to section
  10.
- `CHANGELOG.md`: one entry recording the amendment.
- This file: status changed to provenance record.
- `current-authority.md`: unchanged unless the owner also changes the active
  sequence.
