# Owner decision — start MOD-14 (qualification and closure)

**Decision ID:** `OD-MOD-BC-14-START-01`
**Date:** 2026-12-22
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**, conditional on all tests being intact (condition verified in §1)
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-14 sequence after merged PR #227"
**Base checked:** `origin/main` = `3efb15ac6f64f0f87015a733d0b418ebdc898af9` (MOD-13, PR #227)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-14-start-20261222.md`, first commit of the MOD-14 PR.

---

## 1. Owner condition: "approve only if all tests are intact" — verified

Static inventory over the whole MOD-BC range, from `d5e54dd` (MOD-00 base) to `3efb15a`:

| Check | Result |
|---|---|
| `#[test]` functions in `src/`, `tests/`, `benches/` and `fuzz/` | **1,284 → 1,323** (+39) |
| Test files deleted under `tests/` | **none** |
| Test names absent at `3efb15a` | **14, all accounted for** (below) |
| `#[ignore]` | **3 → 5**. The two new ones, `update_allowed_edges` (`tests/architecture_fitness.rs`) and `mod_bc_capture` (the equivalence harness), are manual harness switches run by environment variable. They are not disabled checks. |

**The 14 absent names:**

- **13 moved with dormant modules** into `research/quarantine/os/` (`source_provider.rs`: 5; `interrupts.rs`: 8) under the MOD-03 quarantine decision. They are kept in quarantine, not deleted.
- **1 renamed** in MOD-LV1 (#200): `plain_hir_codegen_entry_point_fails_closed` → `plain_hir_codegen_has_no_entry_point_and_fails_closed`. The new test adds assertions on the `compile_lowered` entry points.

**Limit of this verification.** This is a source-level inventory, so it shows that no test was removed or weakened without trace. The owner side cannot run the suite: it needs LLVM 23.1, and CI is not readable from here. Execution proof is part of MOD-14 itself (§3, item 1).

**The condition is met. MOD-14 is approved to start.**

## 2. Sequence: Option A

Start MOD-14 now from `3efb15a`. Option B (a separate pointer PR) is rejected: the stale `current-authority.md` pointer is corrected **inside MOD-14**, because the amended MOD-14 card already requires a `current-authority.md` update (`OD-MOD-BC-LEX-ALIGN-01` B2).

**The governing card** is the MOD-14 card in `mod-bc-work-order-a-mod-1.md` §6, **as amended by `OD-MOD-BC-LEX-ALIGN-01` Part B (B2)**.

## 3. MOD-14 deliverables

1. **Final equivalence report**, `docs/governance/stage-bc-modularization-final-report.md`. It contains:
   - `mod_bc_baseline.sh verify` passing twice on the final HEAD;
   - full `make integrity` output, with the enumerated test count;
   - the §1 test inventory, re-run on the final HEAD, with the 14 reconciled names;
   - the list of every MOD-BC PR (#196–#227, including the inserted MOD-00b, 01b–01h, LV1 and LV2, D1–D3, and the docs PRs), each with its merge commit and owner decision IDs;
   - the CI status of the final HEAD.
2. **Performance table versus MOD-01**, under `OD-MOD-BC-PERF-PRACTICAL-01`: run `mod_bc_baseline.sh perf` on `3efb15a` against the MOD-01 `perf.json`, as medians with the noise band. If that is not practical, state the reason. No re-pin.
3. **LMAMS checklist per PR**, a table in the final report: for each PR, the LMAMS 9.3 rules it touched, with evidence pointers. Use "not applicable" where that is true.
4. **`docs/architecture/master-roadmap.md` §6.1:** change the MOD-BC row status from `Active (OD-MOD-BC-A-MOD-1)` to `Closed (docs/governance/stage-bc-modularization-closure.json)`. **Leave the Stage C entry gate unchanged** (protected; LEX-ALIGN B2). This is a protected change; the owner approves it in the PR.

   **Also change line 73**, which would otherwise contradict the closure. Replace "MOD-BC remains the active milestone under `current-authority.md`." with "MOD-BC is closed (`docs/governance/stage-bc-modularization-closure.json`)." Leave the rest of that line unchanged. No other roadmap text changes.
5. **`docs/architecture/current-authority.md`:** replace the paragraph headed "**MOD-BC sequence (2026-12-18):**" with:

   > **MOD-BC closed (2026-12-22):** MOD-BC is closed by `docs/governance/stage-bc-modularization-closure.json`. LEX-BC starts only when this file names it as active and its RFC is approved; LEX-BC is not active.

   Change no other text.
6. **`docs/governance/stage-bc-modularization-closure.json`**. It contains:
   - the final HEAD;
   - the baseline digest;
   - the list of PRs;
   - the decision IDs;
   - the test inventory;
   - the performance summary;
   - the **LEX hotfix row** (LEX-ALIGN B2). No `LEX-HF-<n>` was merged during MOD-BC, so record `"none"`.
   - the open items carried forward:
     - the post-MOD-BC function-size candidates from the size report (18 functions over 150 lines, including `lower_expr_ast`);
     - the five unlayered modules;
     - the MOD-13 visibility "unused candidates";
     - stale remote `mod/*` branches, which may be deleted after closure;
   - `"owner_signature": "PENDING"`. The owner signs by merging, or by an owner commit that sets it. **Awang never fills it.**
7. **Two independent reviews**, recorded in the PR body, before asking for the owner signature.
8. **After merge**, per LEX-ALIGN B2: LEX-00 is finalized on the post-MOD-14 tree under `OD-LEX-BC-01`. LEX-BC work starts only after its RFC is approved, and Stage C only after NCL-BC closes.

## 4. Rules

- **Docs and records only.** No change to `src/`, `tests/`, the baselines or the workflows. If the full suite or `verify` fails on `3efb15a`, stop and report; do not fix inside MOD-14.
- **No public statement about Stage H or any private material** anywhere in MOD-14.
- **External review, push, PR titled `MOD-14: …`. No merge** (the owner signs).

**Owner:** msa-studio — ACCEPT — 2026-12-22.

---

## Owner signature

| Field | Value |
|---|---|
| Decision | `OD-MOD-BC-14-START-01` |
| Status | **APPROVED AND SIGNED** |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 05:40 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to sign this approved file on his behalf |
| Scope of signature | This decision only. The MOD-14 closure record's `owner_signature` remains `"PENDING"` until the Owner signs it at closure. |
