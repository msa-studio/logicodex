# Owner decision — ROADMAP-H1: Stage H Enterprise Engineering placement (docs only)

**Decision ID:** `OD-STAGE-H-ENTERPRISE-01`
**Date:** 2026-12-19
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Source:** owner directive "Stage H Enterprise Engineering", 19 December 2026. Commit it verbatim as `docs/governance/stage-h-owner-directive-01.md`, SHA-256 `18973881b91ecd7a3af245267cfd4f4985b5a5d0b20141113fe431cd1db61aa7`.
**Base checked:** `origin/main` = `0413ffd2f303ccc0105e1fa14c9c5a96fa576673` (MOD-01e, PR #213)
**Commit this file verbatim as:** `docs/governance/stage-h-owner-decision-01-20261219.md`

---

## 1. Placement and authorization boundary

- **What this decision covers:**
  - Roadmap placement only.
  - No implementation, architecture selection, procurement or qualification.
  - No change to `src/`, `tests/`, `lib/`, `stdlib/`, `dict/`, `Cargo.*`, workflows, toolchain, baselines or test harnesses.
- **Stage H entry gate (unchanged):** Stage G formally closed, and a dedicated architecture RFC approved.
- **What is not affected:**
  - the active work and its sequence: MOD-BC (`OD-MOD-BC-NEXT-01D-01` and later decisions), LEX-BC, NCL-BC and Stages C–G;
  - licensing;
  - edition assignment;
  - the commercial model, which is reserved for a separate owner decision.

## 2. Integration point

**Separate docs-only PR, `ROADMAP-H1: Stage H Enterprise Engineering placement`.**

- **Branch:** prepare it in its own worktree from the then-current `origin/main`.
- **Timing:** open it after the PR in flight (MOD-01f, see `OD-MOD-BC-08B-REACH-01`) merges, and before the MOD-08b branch is cut. If MOD-01f is already merged when you read this, open it before MOD-08b.
- **No mixing:** do not combine it with any MOD-BC PR.
- **No waiting:** do not pause any MOD-BC card for it.

## 3. Exact changes

### 3.1 New files

1. **`docs/governance/stage-h-owner-directive-01.md`** — the verbatim directive. The SHA-256 must match the header above.
2. **`docs/architecture/master-roadmap-addendum-03.md`** — a provenance record in the same form as Addendum 02:
   - Title: "Master Roadmap Addendum 03 — Stage H Enterprise Engineering placement".
   - Status: "Approved amendment — folded into `master-roadmap.md`".
   - Decision: `OD-STAGE-H-ENTERPRISE-01`.
   - Recorded: 2026-12-19.
   - Baseline: the `origin/main` SHA the PR is based on.
   - Body sections:
     - purpose and effect (provenance only; `master-roadmap.md` stays the sole authority);
     - the folded changes (list of §3.2 items);
     - source provenance (directive path and SHA-256);
     - validation boundary (§4).
3. **This decision file.**

### 3.2 `docs/architecture/master-roadmap.md`

**(a) Header.** After the Addendum 02 line, add:

> Amended: 2026-12-19 (Addendum 03, Stage H Enterprise Engineering placement, [`master-roadmap-addendum-03.md`](master-roadmap-addendum-03.md))

Change the `Scope:` line to:

> Scope: Logicodex Community compiler, standard library, tooling and runtime profiles (Stages A–G); Stage H Enterprise Engineering placement (Addendum 03)

**(b) §2 rule 3.** Replace it with:

> 3. Assurance work — tool qualification artifacts, auditor-facing evidence packages, conformity and certification determinations, and customer-specific assurance policy — is outside this roadmap and remains in its separate private repository. Stage H (Enterprise Engineering) is placed in this roadmap; the edition, licensing and commercial model of its deliverables are reserved for a separate owner decision. No Stage A–G deliverable depends on Stage H or on Assurance work.

**(c) §5.2 table.** Replace the last row with:

> | LIM-3 (LDB bytecode / VM), LIM-4 (native backend), MEL (LDX Measurement & Evidence Layer) | H |

**(d) §6 stage table.** Replace the H row with:

> | H | Enterprise Engineering — Backend Independence and Measurement Infrastructure | Post-stable | `1.x`; `2.0.0` only for breaking API change |

**(e) §6 Stage H section.** Replace the whole section with:

> ### Stage H — Enterprise Engineering: Backend Independence and Measurement Infrastructure *(post-stable, separately authorized)*
>
> - **Goal:** backend independence and a backend-independent measurement and evidence infrastructure, without changing Core language semantics. Stages A–G remain the primary development roadmap for the Logicodex Core language and toolchain.
> - **Scope:**
>   - LIM-3 Logicodex bytecode (LDB), verifier and VM with sandboxed, deterministic execution;
>   - LIM-4 independent native backend;
>   - LLVM remains the optimized production backend;
>   - **LDX Measurement & Evidence Layer (MEL):** a lean, modular, backend-independent infrastructure for objective measurement of software and execution parameters; defined measurement methods and parameter specifications; reproducible measurement records and evidence; evidence integrity, traceability and provenance; and extensible measurement adapters across supported backends.
> - **MEL boundary:** MEL is strictly limited to measurement and evidence generation. It does not determine conformity, safety, quality, risk acceptance or certification outcomes.
> - **Invariants:** `semantic_gate` remains the sole Meaning Authority; canonical HIR remains the shared semantic representation; Enterprise capabilities preserve Core language compatibility; no mandatory runtime is introduced; existing licensing arrangements are unchanged.
> - **Entry gate:** Stage G closed and a dedicated architecture RFC approved.
> - **Exit proof:** a common conformance suite producing matching observable behavior through LLVM, the VM and the native backend. The MEL exit proof is defined by the Stage H architecture RFC.
> - **Non-goals:** removing LLVM; a mandatory runtime; conformity, safety, quality, risk-acceptance or certification determinations; any change to Core semantics. Stage H does not block Logicodex being production-grade.

**(f) §7.2.** Replace the first sentence ("The Assurance / Enterprise edition remains separate and private.") with:

> The Assurance edition remains separate and private. Stage H Enterprise Engineering (section 6) is a roadmap stage, not the Assurance edition: MEL produces measurements and evidence only, and every conformity, safety, quality, risk-acceptance or certification determination stays on the Assurance side of this boundary.

The table is unchanged.

**(g) §9 table.** Add after the row "Independent VM and native backend":

> | LDX Measurement & Evidence Layer (MEL) | — | — | — | — | — | — | — | ✓ |

**(h) §10.** Add after decision 21:

> 22. Stage H is repositioned as Enterprise Engineering — Backend Independence and Measurement Infrastructure (owner directive `OD-STAGE-H-ENTERPRISE-01`, 2026-12-19). It retains LIM-3, LIM-4 and LLVM as the optimized production backend, and adds the LDX Measurement & Evidence Layer (MEL), limited to measurement and evidence generation. Placement only: implementation, architecture selection, procurement and qualification remain deferred to Stage H authorization; licensing, edition and commercial model are reserved for a separate owner decision.

**No other text in `master-roadmap.md` changes.** In particular, these stay unchanged:

- §4 "LLVM is the sole production backend until Stage H is separately authorized";
- §11.

### 3.3 `CHANGELOG.md`

Under `## Unreleased` / `### Added`, next to the LEX-R1 entry, add:

> - ROADMAP-H1 roadmap amendment (2026-12-19, owner directive `OD-STAGE-H-ENTERPRISE-01`). Repositioned Stage H as Enterprise Engineering — Backend Independence and Measurement Infrastructure and added the LDX Measurement & Evidence Layer (MEL), limited to measurement and evidence generation. Placement only; no implementation, licensing or sequencing change. Addendum 03 records provenance.

### 3.4 Files deliberately unchanged

| File | Why unchanged |
|---|---|
| `docs/architecture/current-authority.md` | Its locked facts already agree: "LLVM is the sole production backend until Stage H … separately authorized", and "Community compiler semantics remain separate from future Enterprise assurance policy". MOD-BC stays the active milestone. |
| `docs/architecture/master-roadmap-adoption-report.md` | A historical report. |
| `.github/ROADMAP_POLICY.md` | Contains no Stage H text. |

**Stop if** any other file is found to contradict the amended text. Send an OWNER-QUESTION naming the file and line.

## 4. Validation (docs only)

- `scripts/dev/verify_authority_docs.py` and `scripts/dev/test_authority_docs.py` pass.
- The version-reference hygiene gate passes.
- `make quick` passes.
- `git diff --stat` shows only the five files above:
  - `stage-h-owner-directive-01.md`;
  - `stage-h-owner-decision-01-20261219.md`;
  - `master-roadmap-addendum-03.md`;
  - `master-roadmap.md`;
  - `CHANGELOG.md`.
- No `mod_bc_baseline.sh` re-pin. No path under `docs/` is a corpus member; confirm this against `corpus.json` in the PR body.
- External review, push, PR. No merge.

**Owner:** msa-studio — ACCEPT — 2026-12-19.
