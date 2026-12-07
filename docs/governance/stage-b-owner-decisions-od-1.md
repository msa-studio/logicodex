# Logicodex Stage B — Owner Decisions OD-1: entry point, Malay label, closure audit

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-owner-decisions-od-1.md`.
**Verified base:** `origin/main = 6854930` (static reading)
**Closes open owner items:** F-ENTRY-002 (before PR-28), the `integer_comparison` label (before PR-30), and the external closure auditor (before PR-30)

---

## OD-1.1 — F-ENTRY-002: entry name `utama` → option (a)

**Decision:** Stage B keeps `main` as the only named entry point. A unit without `main` but with top-level statements keeps its synthesized entry. `utama` is **not** an entry alias in Stage B.

**Why:**

- `utama` appears in exactly one `.ldx` file in the repo (`examples/poc/03-native/hello_native.ldx`), and nothing in `src/**` or `dict/**` maps it. No existing program depends on it.
- Making it an entry alias is a new language rule, not a fix. It reserves an ordinary identifier, and needs rules for: both `main` and `utama` defined; `utama` in `logicodex test` (`cli.test_root_defines_main`); `lowered_defines_main`; the native wrapper; imported modules; and the B-Q1 classes. Adding that during closure increases the closure surface for no soundness gain.
- Bilingual top-level code already gives Malay programs an entry point: `BINA` / `PAPAR` at top level synthesize `main`.

**Actions:**

1. **PR-28 (A28-1):** rewrite `hello_native.ldx` so it builds a native executable that exits 42, as its README promises, using Malay top-level statements. Keep the commented Expert version consistent. Add the program to the B-Q1 corpus walk (it is already under `examples/`) and to the integration goldens.
2. **DOC-1:** already lists `utama` as a known limitation (A-DOC1-1 §4).
3. **FUT (Stage C):** "Bilingual entry-point alias (`utama`)", a language decision for a future RFC, together with the related question of Malay aliases for other reserved function names.

## OD-1.2 — `integer_comparison` Malay label → **confirmed**

**Decision:** `integer_comparison` = **"perbandingan integer"** is confirmed as it already stands in `dict/lang/ms.json` (`labels.integer_comparison`).

**Why:** "integer" is the established term (18 occurrences in `ms.json`), and "perbandingan" is the standard Malay for "comparison". The earlier owner-reviewed `float_operation_unsupported` text used the same term. There is no conflict with any other label.

**Actions:** none in code. `docs/governance/reviews/pr-26b1-malay-review.md` stays unchanged; this record closes its "pending owner confirmation" item. The PR-30 entry-gate item "integer_comparison confirmed" is **met by this record**.

## OD-1.3 — Independent external closure audit (AUD-C)

### Independence rule

Based on ISO/IEC 17020 impartiality principles. An auditor is independent only if all of the following hold:

1. They authored no Stage B PR, amendment or technical review. That excludes the implementation agent, its reviewers, and the drafter of the A-series amendments.
2. They work only from the public repository at the audited SHA and the documents in it, with no access to agent scratch files, worktrees or chat history.
3. They have no authority to change code or records during the audit. Findings go to the owner.
4. Any conflict, such as reuse of an implementation agent's context, is declared in the report.

### Two lanes, both required

| Lane | Who | Why |
|---|---|---|
| **T — technical reproduction** | A **fresh** agent instance with no Stage B history, run in a clean environment (a new container or VM) with the **approved** toolchain. It is started from the audit protocol below only, and it is not Awang or any session that has worked on Logicodex | The auditor must **execute**. The AUD-1…AUD-4 auditor stated that it could not run the compiler or CI, so it cannot certify closure alone |
| **G — governance and document audit** | The existing AUD-series auditor | Continuity: it raised AUD4-01…08 and can confirm whether they were closed. It is independent of the PR authors |
| H — human sample (recommended, optional) | A qualified human peer, if available | Gives the public "Logicodex Community" closure claim a human sign-off; 2–3 sampled checks are enough |

### Audit protocol (input to both lanes)

The audit is run at the PR-30 candidate SHA. The PR-30 card adds this protocol to its evidence.

1. **Clean checkout** at the SHA:
   - `make quick`, `make integrity` and the full `cargo test`, with logs kept;
   - the fresh-corpus fuzz determinism check per A24-2;
   - re-running PR-27 `research/prototypes/native_evidence/runner` reproduces `results.json`.
2. **Gates:**
   - B-Q1 on three targets, with the A25-3/A25-4 classes and counts;
   - `no_unknown_after_gate`;
   - P0: zero `DEFECT` rows;
   - matrix: 88/88, with no unapproved `NOT_COVERED`;
   - `stage-b-known-lowering-gaps.json` is empty;
   - diagnostic identity freeze;
   - the CPB-3 API freeze test;
   - the PR-30 doc-drift test.
3. **Exit proof:** `examples/stage_b_exit_proof.ldx` matches its goldens; Malay and English spellings give identical output; the integration suite is green.
4. **Residual register:** every accepted residual has an owner record and a FUT or Stage C pointer (R-UNK-1, R-CHAN-1, OBS-ENTRY-1, the FUT entries). No unrecorded `DEFECT-PIN` remains.
5. **AUD4 follow-up (lane G):** each of AUD4-01…08 is CLOSED, ACCEPTED-RESIDUAL or OPEN, with evidence.
6. **Sampling (lane T):**
   - re-derive at least **5** closure claims from code, not from records;
   - write at least **10** new programs of its own and check B-Q1 on them;
   - try to break at least **3** recorded decisions (for example NU-3 Rule A, LG-006 target rules, channel `I64`-only).

### Output and verdict

- Report: `docs/governance/reviews/stage-b-closure-audit-<lane>.md`, at the audited SHA. For each check: method, evidence and result. Findings are graded **Blocker / Major / Minor / Observation**.
- Verdicts:
  - **PASS**: no Blocker or Major;
  - **PASS-WITH-FINDINGS**: Minor findings only, each with an owner disposition;
  - **FAIL**: at least one Blocker or Major.
- Stage B closure (PR-30 merge) needs PASS or PASS-WITH-FINDINGS from **both lanes T and G** at the same SHA.
- On FAIL: owner-authorized fix PR(s), then a **targeted** re-audit of the failed checks plus step 1 at the new SHA.

### Timing

- Lane G may review this protocol now and comment on it.
- Lanes T and G **execute** only at the PR-30 candidate SHA, after PR-29 merges.
