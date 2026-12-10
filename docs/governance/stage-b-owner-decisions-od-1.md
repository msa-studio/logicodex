# Logicodex Stage B — Owner Decisions OD-1: entry point, Malay label, closure audit

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-owner-decisions-od-1.md`.
**Verified base:** `origin/main = 6854930` (static reading)
**Closes open owner items:** F-ENTRY-002 (before PR-28), the `integer_comparison` label (before PR-30), and the consolidated independent technical closure auditor (before PR-30)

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

## OD-1.3 — Consolidated independent technical closure audit (A-LEAN-CLOSURE-AUDIT)

### Independence rule

Based on ISO/IEC 17020 impartiality principles. The auditor must:

1. Have authored no Stage B implementation PR, amendment or technical review under audit.
2. Work from the public repository at the immutable audited SHA and the documents in it, without agent scratch files, worktrees or chat history.
3. Have no authority to change code or records during the audit; findings go to the owner.
4. Declare any conflict, including reuse of implementation-agent context.

### One consolidated audit

One genuinely independent auditor performs one consolidated technical audit at the frozen PR-30 candidate SHA. The audit covers both MEM-B (PR-29) and Stage B / CPB-3 (PR-30), using one canonical evidence package and one independently reproduced qualification campaign. Separate audit lanes, duplicate PR-29/PR-30 reviewer quotas and a separate external audit are not required solely by the superseded Stage B proposal.

### Audit protocol

1. **Clean checkout** at the candidate SHA:
   - `make quick`, `make integrity` and full `cargo test`, with raw logs;
   - fresh-corpus fuzz determinism per A24-2;
   - PR-27 native evidence rerun reproducing `results.json` where applicable.
2. **Mandatory gates:** B-Q1..B-Q5; `no_unknown_after_gate`; P0 with zero unapproved `DEFECT` rows; matrix 88/88 or an owner-approved scope disposition; empty `stage-b-known-lowering-gaps.json`; diagnostic identity freeze; CPB-3 API freeze test; and the PR-30 doc-drift test.
3. **Exit proof:** `examples/stage_b_exit_proof.ldx` matches goldens; Malay and English spellings agree; integration suite is green.
4. **Residual register:** every accepted residual has an owner record and FUT/Stage C pointer; no unrecorded `DEFECT-PIN` remains.
5. **Independent probes:** re-derive at least 5 closure claims from code, write at least 10 new B-Q1 programs, and attempt at least 3 recorded decision boundaries.
6. **Finding classification:** Critical/Major blocks closure; Minor requires evidence, rationale and owner disposition; Observation and Out of scope require a recorded boundary; environment failure is BLOCKED/NOT TESTED, never PASS.

### Output and verdict

- Report: `docs/governance/reviews/stage-b-closure-audit.md`, bound to the audited SHA. For each predicate: method, evidence, result and limitations. Findings are graded **Blocker / Major / Minor / Observation**.
- The report issues separate conclusions for MEM-B and Stage B / CPB-3.
- **PASS:** no Blocker or Major; **PASS-WITH-FINDINGS:** Minor findings only with dispositions; **FAIL:** at least one Blocker or Major.
- On FAIL or material change: owner-authorized fix PR(s), then targeted revalidation within the same audit campaign where possible. Material source, toolchain or configuration changes invalidate affected evidence.

### Timing

The consolidated audit executes only after PR-29 merges and the PR-30 candidate, toolchain, configuration, test scope and full SHA are frozen.
