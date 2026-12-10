# Logicodex Stage B — Consolidated Unrecorded Decisions and Re-plan of Remaining Work (R2)

**Date:** 2026-12-04
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `e780575` (#171, PR-21 merged)
**Commit as:** `docs/governance/stage-b-remaining-work-replan-r2.md` — first commit of the PR-22 branch, together with `docs/governance/stage-bc-modularization-gate-and-lmams.md` (owner copy, verbatim).
**Supersedes for agent use:** the "remaining PR" parts of `stage-b-master-decisions-and-pr-plan.md` §6–§8 and every chat-delivered instruction not yet committed. Committed amendments (A7-1 … A21-2, AUD-1, A19-2/AUD-2) stay authoritative for what they decided; this document lists their open carry-overs in one place.
**Status:** OWNER DECISION — effective when committed or handed to the agent by the owner. Includes the answers to Awang's PR-22 clarification request (section 3).

---

## 1. Progress (verified)

| Plan PR | Merged as | Plan PR | Merged as |
|---|---|---|---|
| PR-01 governance | #151 | PR-12 generic Option/Result/IoError | #163 |
| PR-02 RFC-B-GEN | #152 | PR-13 integer widths | #162 |
| PR-03 RFC-B-IO | #153 | PR-14 typed literals and casts | #164 |
| PR-04 numeric record | #154 | PR-15 F32/F64 literals and casts | #165 |
| PR-05 NR-2 M1 | #155 | PR-16 `core.array` Stage 1 | #166 |
| PR-06 memory soundness sweep | #156 | PR-17 hosted I/O | #167 |
| PR-07 text operations | #157 | PR-18 `std.path` + F-BOOL-001 | #168 |
| PR-08 `PAPAR` text | #158 | PR-19 NR-2 M2 / NR-3 | #169 |
| PR-09 embedded dictionary + V2 | #159 | PR-20 NR-2 M3 + Malay review W-19-1 | #170 |
| PR-10 F-SYS-001 | #160 | PR-21 structured diagnostics, `--lang` | #171 |
| PR-11 generics core | #161 | | |

**Remaining:** PR-22, PR-23, PR-24, PR-25, PR-26a, PR-26b-1, PR-26b-2, PR-27, PR-28, PR-29, PR-30.

---

## 2. Decisions made but not yet in the repository (recorded by this document)

### 2.1 Standing rule SR-4 — CHANGELOG and current-authority alignment

1. Every PR appends **one** `CHANGELOG.md` entry for itself (append-only; never edits other entries). This is not a card-scope violation (`AGENTS.md:28`).
2. `docs/architecture/current-authority.md` changes only in a PR that changes authority status: closes a stage or sub-milestone, or adds an authority document.
3. Missing entries are back-filled once, in PR-22.
4. SR-4 supersedes the A17-2 §4 deferral.

### 2.2 PR-21 owner answers (implemented in #171; recorded for traceability)

| Question | Owner answer |
|---|---|
| Q-21-a Allowlist for structured `Diagnostic` | Option 1: expanded mechanical allowlist (A21-1) |
| Q-21-b Public `message_ms`/`message_en` | Make private in PR-21 (frozen API follows in PR-22/PR-30) |
| Q-21-c `DiagnosticNote` | Included in PR-21 with the same API and privacy |
| Q-21-d Line-pinned records | A21-2: regenerate compiler-source line pins only; user-program span pins never change; stable anchors follow in PR-22 |
| Q-21-e CHANGELOG/current-authority | SR-4 (2.1) |

### 2.3 PR-22 clarification answers (A22-1)

See section 3. Delivered to the owner as `stage-b-pr22-amendment-a22-1.md`; its content is carried in full by section 3 of this document, so committing this document records A22-1.

### 2.4 Stage B → C modularization gate (MOD-BC) and LMAMS

Recorded as `DEFERRED_UNTIL_STAGE_B_CLOSED` in `stage-bc-modularization-gate-and-lmams.md` (committed in PR-22 as a document only). No MOD work, branch or move until Stage B is closed and signed; Stage C starts only after MOD-13. During Stage B, maintainability notes go only into PR bodies as `MOD-NOTE:`.

### 2.5 Standing rules in force (consolidated)

| Rule | Content | Source |
|---|---|---|
| NR-3 | English identifiers and English canonical messages in code/catalog; Malay only in `dict/core_map.json` (lexer) and `dict/lang/ms.json`; every user message has a reviewed Malay template; `ms ≠ en` | A19-1 rev 2 |
| Message classes | U (user) catalog; I (internal) English detail under bilingual ICE header; R (reachable codegen rejection) temporary, tracked in gaps file | A19-1, A19-2 §1.3 |
| SR-1 / SR-2 / SR-3 / SR-4 | Mechanical test fixtures; forced display/reject arms; defect-pin inversion by the fixing PR; changelog/authority | A7-1, A8-2, A13-1, 2.1 |
| Entry gate line | `Entry gate: … — MET \| WAIVED by <ID>` in every PR body | A8-2 |
| Check waivers | Red check needs `Check waivers:` owner line; never merge with a pending check | A17-1 §6.2 |
| Large PRs | > 1,000 changed lines → two independent reviews for ordinary PR review; this generic rule does not create a duplicate PR-29/PR-30 closure-review quota, which is governed by A-LEAN-CLOSURE-AUDIT | AUD-1 §3.1, A-LEAN-CLOSURE-AUDIT |
| Review records | `docs/governance/reviews/pr-<nn>-review-<k>.md` | A19-2 §1.4 |
| Defect pins | Never count as feature evidence; list remaining pins at closure | AUD-1 §3.2 |
| `.ldx` first | Library code in Logicodex unless a compiler capability is required; justify every new intrinsic | AUD-2 |
| Size | Blanket size exception stands (`stage-b-size-exceptions-owner-approval.md`); size is a signal, not a stop | A17-2, owner |

---

## 3. PR-22 clarification answers (Awang's request of 2026-12-04)

### 3.1 Verified facts at `e780575`

- `DiagnosticCode` has 31 variants; runtime IDs 1001–1005 mapped.
- `AffineAcrossActorBoundary` does not exist **and D14 is not implemented**: `ChannelSend` is checked only for callable references (`src/semantic_gate.rs:1189-1192`); no rejection of Affine payloads or actor captures. **Soundness gap.**
- `LiteralOutOfRange` / `InvalidCast` do not exist as codes; the behaviour exists under `TypeMismatch` with keys `semantic_gate.literal_out_of_range`, `semantic_gate.float_literal_out_of_range`, `semantic_gate.invalid_cast`.
- `main.rs:680-710` still recovers spans by keyword matching on rendered text (return/condition/index/argument/assignment). PR-21 fixed name-resolution recovery only. **F-DIAG-001 residual.**
- `CHANGELOG.md` misses PR-06..PR-09 and PR-11..PR-20.
- `nr2-message-classification.json` anchors by `file` + `line`.

### 3.2 Question 1 — Allowlist: approved, widened

| File | Content |
|---|---|
| `docs/governance/stage-b-remaining-work-replan-r2.md` | This document |
| `docs/governance/stage-bc-modularization-gate-and-lmams.md` | Owner copy, verbatim |
| `docs/governance/stage-b-diagnostic-identities.json` (new) | Registry (3.5) |
| `tests/diag_identity_freeze.rs` (new) | Freeze tests (3.6) |
| `docs/governance/nr2-message-classification.json` | Stable anchors (3.7) |
| `tests/nr3_enforcement.rs` | Resolve stable anchors; no rule weakened |
| `CHANGELOG.md` | PR-22 entry + back-fill PR-06..PR-09, PR-11..PR-20 (one entry each from merged PR bodies/commits) |
| `docs/architecture/current-authority.md` | Diagnostics row: link the identity registry (new authority document) |

Not allowed: `src/**`, `dict/**`, `lib/**`, `Cargo.toml`, `Cargo.lock`, master roadmap, master plan, any other existing assertion.

### 3.3 Question 2 — Absent planned codes

| Name | Registry list | Owner PR |
|---|---|---|
| `AffineAcrossActorBoundary` | `planned_unimplemented[]` (`decision: D14`, `severity: soundness`) | PR-26b-1 |
| `LiteralOutOfRange` | `planned_distinct_codes[]` (`current_code: TypeMismatch`, current keys) | PR-26b-1 |
| `InvalidCast` | `planned_distinct_codes[]` (same) | PR-26b-1 |

No variant is invented in PR-22. Both lists must be empty before PR-29/PR-30. Distinct codes are added before the CPB-3 freeze because splitting `TypeMismatch` afterwards would break frozen identities.

### 3.4 Question 3 — Size

One cohesive PR-22 with `size-exception`. Back-fill lines reported separately as documentation. Above 1,000 changed lines: two reviews, records committed.

### 3.5 Registry content

Sections: `identities[]` (all 31 codes, each with `trigger: source|internal`, test name, runtime ID), `runtime_ids[]` (1001–1005), `builtin_types[]` (`Option`: `Some`, `None`; `Result`: `Ok`, `Err`; `IoError`: `NotFound`, `PermissionDenied`, `TooLarge`, `InvalidUtf8`, `EndOfInput`, `Interrupted`, `Other`), `capability_grants[]` (`console`, `storage.read`, `storage.write`), `diagnostic_api[]` (exact public API of #171), `catalog` (canonical file, language dir, required languages, key snapshot), `planned_unimplemented[]`, `planned_distinct_codes[]`.

### 3.6 Freeze tests

1. Codes ↔ registry exhaustive both ways; additions only with a registry update in the same PR; rename/removal fails.
2. `trigger: source` → a program producing exactly that code (hosted run for runtime IDs). `trigger: internal` → only for codes a correct program cannot produce, with `reason`; test builds it through the public API. Reviewer checks every reason.
3. Runtime IDs exact, never reused.
4. Built-in type/variant names exist; grant names accepted by `--grant`.
5. Every `diagnostic_api` item compiles in the test.
6. Catalog keys at freeze never removed/renamed; every key has `en` and `ms`.
7. `planned_*` names are not variants yet.

### 3.7 Stable anchors

Replace `line` with `anchor: { file, function, key, ordinal }` (`text_anchor` = first 40 characters for keyless class I sites). Entry count, classes and keys unchanged (comparison output in the PR). `nr3_enforcement.rs` resolves anchors by parsing source; a missing anchor fails.

**Erratum E-R2-1, 2026-12-04:** identity count corrected from 30 to 31; owner-approved.

---

## 4. Open findings register (must be closed before Stage B closure)

| ID | Finding | Owner PR |
|---|---|---|
| F-D14 | D14 not implemented: Affine values (e.g. `STR[N]`, which is a storage address) can cross channels/actors | PR-26b-1 (top priority) |
| F-CODES | `LiteralOutOfRange`, `InvalidCast` reported as `TypeMismatch` | PR-26b-1 |
| F-DIAG-001r | Keyword-based span recovery in `main.rs:680-710` | PR-26b-1 |
| LG-001 | By-value array parameters/returns not lowered | PR-26b-2 (implement; invert pin under SR-3) |
| LG-002 | Bare function/global name as value | PR-26b-2 (reject in `semantic_gate`, class U) |
| LG-003 | Arrays of `STR[N]` | PR-26b-2 (reject in `semantic_gate`, class U; FUT-29 keeps the feature for Stage C) |
| LG-004 | User struct named `Color` with non-literal args hits Raylib path | PR-26b-2 (reject or disambiguate in `semantic_gate`; no Raylib change) |
| LG-005 | `print` of owned text on non-hosted targets | PR-26b-2 (target-aware rejection in `semantic_gate`) |
| LG-006 | Runtime-failure paths on wasm/non-Linux hosted targets | PR-26b-2 (target-aware rejection in `semantic_gate`, using `IoGate.target`/`TargetClass`) |
| LG-007 | Extern signatures with arrays, Option/Result, `String` | PR-26b-2 (reject in FFI type validation, class U) |
| F-NU-6 | F32/F64 arithmetic and comparison missing (roadmap Stage B) | PR-26a |
| AUD2-07 | Scalar boundary coverage matrix not committed | PR-26b-2 (file), PR-25 (enforce) |

---

## 5. Re-plan: remaining PRs

### 5.1 Order (waves)

| Wave | PRs | Why this order |
|---|---|---|
| 1 | **PR-22** | Records all decisions; freezes identities that later PRs must update |
| 2 | **PR-26a** ∥ **PR-23** ∥ **PR-24** | Disjoint files: 26a (`semantic_gate`, `codegen` numerics); 23 (lexer/parser/HIR/CLI `test`); 24 (new `fuzz/` crate + CI) |
| 3 | **PR-26b-1** | Soundness and identity fixes; touches `semantic_gate`, `span.rs`, `main.rs`, catalog — after 26a and 23 to avoid conflicts |
| 4 | **PR-26b-2** | Lowering gaps, arrays, P0 evidence; empties the gaps file |
| 5 | **PR-25** | Fuzz targets and B-Q1 gates run against the final semantics |
| 6 | **PR-27** ∥ **PR-28** | Measurement (research files only) and the exit proof + integration suite |
| 7 | **PR-29** → **PR-30** | Closure records |

Rule: when two open PRs touch the same file, the earlier wave merges first and the other rebases. Any PR that adds a `DiagnosticCode`, runtime ID, catalog key, built-in name or grant updates `stage-b-diagnostic-identities.json` in the same PR.

### 5.2 PR cards (scope consolidated from all amendments)

**PR-22 — Governance record, identity freeze, anchors, changelog back-fill.** Section 3. Entry gate: PR-21 merged (MET).

**PR-23 — Native test framework first slice.** TF-1 (`test function … -> I64`, Malay `UJI` via dictionary; `logicodex test <file>`; exit 0 = pass; `core.assert`). Plus: `test` accepts `--grant` and manifest `[capabilities]` with the same defaults (A17-2.2); all messages via catalog (NR-3); new keyword token in `dict/core_map.json`. No `run` subcommand (FUT-36). Entry gate: PR-22 merged.

**PR-24 — V1 fuzz crate and CI.** Separate `fuzz/` crate, not a compiler dependency (D18); bounded CI smoke run; targets lexer, parser, HIR lowering, `semantic_gate`. Plus CI policy check (A17-1 §6.2): confirm the size-exception path now makes PR Size Check and Policy Summary pass; if not, fix it with a fixture. Entry gate: PR-22 merged.

**PR-26a — Float arithmetic and comparison (NU-6).** `+ - * /`, unary `-`, `== != < <= > >=` for F32/F64; no mixed F32/F64 or int/float without cast; predicates fixed: `==` `oeq`, `!=` `une`, `<` `olt`, `<=` `ole`, `>` `ogt`, `>=` `oge` (AUD2-06); NaN, signed zero, ±inf tests; bit patterns preserved across boundaries; IR bitcast count recorded. Out of scope: float `%`, math library, NaN/Inf literals (FUT-35). Entry gate: PR-22 merged.

**PR-26b-1 — Soundness and identity fixes.**
1. **D14:** reject Affine values in `ChannelSend` and Affine actor captures (`AffineAcrossActorBoundary`, catalog key + reviewed Malay template); tests with `STR[N]`, `Option<STR[N]>`, Affine struct, and Copy payloads still accepted.
2. **Distinct codes:** add `LiteralOutOfRange`, `InvalidCast`; switch the three existing keys to them; tests.
3. **F-DIAG-001 residual:** diagnostics used by `main.rs:680-710` carry the structured field the recovery needs; recovery reads fields; no prose matching remains; every span pin unchanged.
4. Update the identity registry: move the three names into `identities[]`; `planned_*` lists empty.
Entry gate: PR-26a and PR-23 merged.

**PR-26b-2 — Lowering gaps, arrays, P0 evidence.**
1. LG-001: by-value array parameters and returns (callee copy; no `llvm.memcpy`); invert the pin (SR-3).
2. LG-002..LG-007: move each rejection into `semantic_gate` (class U, catalog + Malay) using the target class where needed; codegen keeps only defensive internal errors; empty `stage-b-known-lowering-gaps.json`.
3. Verifier: `expect_bool` / `expect_text` in `tools/verify_stdlib_contracts.py`; back-fill `path.std.toml` and `text.std.toml` cases; `path` security note (lexical only; not a sandbox) (AUD2-05).
4. Scalar boundary matrix file `docs/governance/stage-b-scalar-boundary-matrix.json` (types × boundaries → test name or `NOT_COVERED` with reason) (AUD2-07).
5. P0 type-checking evidence pack (numeric incl. F32/F64 arithmetic rows, string, array) `docs/architecture/stage-b-p0-type-checking.md` + `tests/p0_type_checking.rs`.
Entry gate: PR-26b-1 merged.

**PR-25 — Fuzz targets and B-Q1 gates.** Memory/text targets; property tests (affine never accepts use-after-move; text ops keep length ≤ N and valid UTF-8); B-Q1 property (generated program passes `check` ⇒ passes `compile --emit-ir`); `tests/b_q1_check_implies_compile.rs` over examples, fixtures, C0, V2, integration corpora, including `Bool`-returning programs (A18-1); enforce the boundary matrix (no unexplained `NOT_COVERED`). Entry gate: PR-24 and PR-26b-2 merged.

**PR-27 — Native evidence M13 vs M00.** Research files only. q per memory PR; metadata bytes per `STR[N]` and per struct/`Option` containing text (inline) at 32/64-bit; checks per operation from IR; `.text` delta vs `f89a066`; C0 acceptance and false rejections; NQ-01..NQ-10; **execute** freestanding objects for runtime IDs 1001–1005; differential arithmetic (integer and float, bit-exact) vs Rust reference; stack frame sizes, bytes copied per move, peak RSS (AUD-1 2.5.3); three deterministic reruns. Entry gate: PR-26b-2 merged.

**PR-28 — Exit proof and integration suite.**
1. IO-8: `stdin_read_line` on `TooLarge` discards the rest of the line up to and including the newline (RFC-B-IO amended).
2. IO-9: `file_read_at(path, offset, UBAH buf: STR[N]) -> Result<I64, IoError>` (`open` + `pread64` + `close`; stops at the last complete UTF-8 scalar; same grant/target rules).
3. EXIT-1: `examples/stage_b_exit_proof.ldx` reads a path from stdin, processes a file **larger than one buffer** via `file_read_at`, counts lines/words/bytes, prints an uppercase ASCII copy of the first line, handles missing file / too large / invalid UTF-8; golden output; Malay and English spellings give identical output.
4. `tests/stage_b_integration.rs`: ≥ 12 native programs combining generics × text, `Result<I64, IoError>` × I/O × text, arrays × casts × floats, structs with text across calls, passing modes × generics; golden stdout and exit codes.
Entry gate: PR-26b-2 merged (and PR-23 if tests use the framework).

**PR-29 — MEM-B closure record.** `docs/governance/stage-b-memory-track-closure.json`; RFC-B-MEM Appendix A for M13. Predicates in 6.1. Covered by the one consolidated independent technical audit shared with PR-30; owner signature. Entry gate: PR-25, PR-27, PR-28 merged.

**PR-30 — CPB-3 freeze and Stage B closure.** `docs/architecture/compiler-api-freeze.md` + `tests/cpb3_api_freeze.rs` (includes the `Diagnostic` API); `docs/governance/stage-b-closure.json`; generated README maturity section; generated per-check CI table at each merge SHA (AUD2-01); `current-authority.md` and master-roadmap status (protected change); CHANGELOG complete PR-01..PR-30; one consolidated independent technical audit with separate MEM-B and Stage B / CPB-3 conclusions; owner signature. Predicates in 6.2. Entry gate: PR-29 merged.

---

## 6. Closure predicates (consolidated)

### 6.1 MEM-B (PR-29)

1. All memory decisions IN_FORCE; RFC-B-MEM statuses consistent.
2. HG-1..HG-7 PASS for M13 with evidence (CS-4).
3. Floor table fully evidenced; **D14 implemented and tested**; F-TXT-001 test passing.
4. Rejection tests exist for: use-after-move, maybe-moved, partial move, inout alias, inout non-local, move out of borrowed param, `match` on borrowed Affine param, use of matched Affine scrutinee, Affine across actor/channel, `STR[N]` at FFI, literal over capacity, invalid capacity, generic Affine copy, I/O denied path and target rejection.
5. V1 fuzz and property tests over memory paths green (PR-25).
6. PR-27 evidence recorded, including freestanding execution of 1001–1005.
7. NR-3 complete; `planned_unimplemented[]` empty.
8. No defect pin left as evidence.

### 6.2 Stage B (PR-30)

1. MEM-B closed.
2. CPB-2L libraries (`core.text` Stage 2, `core.array` Stage 1, `std.path`, `std.file`/`std.io` with `IoError`) merged with tests.
3. Generics, numerics incl. **F32/F64 arithmetic**, diagnostics catalog foundation, V1, V2, embedded dictionary, `PAPAR` text, native test framework merged.
4. `stage-b-known-lowering-gaps.json` empty; `planned_distinct_codes[]` empty; no prose matching in span recovery.
5. B-Q1..B-Q5 evidence table complete; scalar boundary matrix complete.
6. P0 type-checking evidence; exit proof and integration suite pass on a clean checkout.
7. CPB-3 freeze recorded; identity registry consistent.
8. `ms.review.json` `REVIEWED` and empty; NR-3 enforcement green.
9. CHANGELOG complete; README maturity generated; per-check CI table generated.
10. One consolidated independent technical audit covers MEM-B and Stage B / CPB-3 at one frozen candidate, with separate conclusions; owner signature.

---

## 7. After Stage B

Stage B closure → **MOD-BC** (MOD-00 … MOD-13, per `stage-bc-modularization-gate-and-lmams.md`) → Stage C. No MOD work before PR-30 is signed; no Stage C feature work before MOD-13 is signed.

---

## 8. Owner sign-off

| Field | Value |
|---|---|
| Decision set | Sections 2, 3, 4, 5, 6 of this document |
| Verdict | ACCEPT / ACCEPT WITH AMENDMENTS |
| Amendments | |
| Owner | |
| Date | |
