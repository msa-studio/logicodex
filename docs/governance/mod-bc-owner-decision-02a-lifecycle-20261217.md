# Owner decision — MOD-02a: code-lifecycle inventory update

**Decision ID:** `OD-MOD-BC-02A-LIFECYCLE-01`
**Date:** 2026-12-17
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-02a owner question — code-lifecycle inventory conflict"
**Base checked:** `origin/main` = `e26374402a0b99a08f66efff0f5a069f3996237c` (MOD-LV2, PR #201)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-02a-lifecycle-20261217.md`, in the MOD-02a PR.

---

## 1. Decision

**Option A, extended by one factual line.** Option B is rejected: keeping a local `mod semantic` in `src/main.rs` would keep the second module graph that MOD-02a exists to remove.

The stale row describes a declaration that no longer exists. After MOD-02a, `semantic` is declared once, in `src/lib.rs`, as `pub mod semantic;` with no suppression attribute. Its lifecycle stays governed by the semantic lifecycle record and by MOD-03 (D-MOD-3), not by this row.

## 2. MOD-02a file manifest — amended

`src/main.rs` (commit `b6eea23`, unchanged) plus, in **one separate commit**, `docs/architecture/code-lifecycle-inventory.md`, plus this decision file. Commit subject: `docs(mod-02a): update code-lifecycle inventory for one module graph (OD-MOD-BC-02A-LIFECYCLE-01)`.

## 3. Exact changes to `code-lifecycle-inventory.md`

1. Delete the row `| \`src/main.rs\`: \`#[allow(dead_code)] mod semantic\` | Active | … |` (line 62).
2. In "Audit baseline":
   - `13 explicit dead-code, unused-variable, or related suppression attributes;` → `12 …`
   - `6 item-level suppression attributes;` → `5 …`
   - `7 crate-level suppression attributes;` stays.
3. The warning figure `87 warnings visible under warning-enabled cargo check --all-targets` (lines 43 and 47) will also change, because the binary no longer compiles its own copy of the modules. It is not checked by a validator, but it must stay true. Measure it on the base (`e263744`) and on the MOD-02a head with the same command and toolchain, and replace `87` with the head value in both places. Put both numbers and the exact command in the PR body.
4. Add this paragraph directly under the "Audit baseline" list:

   > MOD-02a (`OD-MOD-BC-02A-LIFECYCLE-01`, 2026-12-17): the binary's duplicate `#[allow(dead_code)] mod semantic` declaration in `src/main.rs` was removed when `main.rs` switched to the library module graph. `semantic` is declared once, in `src/lib.rs`, without a suppression attribute. Its lifecycle is governed by the semantic lifecycle record and MOD-03 (D-MOD-3). Counts above reflect that removal.

No validator script changes. No other row changes.

## 4. Acceptance (from the MOD-02a card, unchanged)

- `make quick` PASS, including `code_lifecycle`.
- `bash scripts/dev/mod_bc_baseline.sh verify` PASS: `records.jsonl` byte-identical; every help output byte-identical.
- Clean build time and incremental build time after touching `src/codegen.rs`, measured as in the MOD-01 baseline, reported against `perf.json` (a drop is expected).
- `make integrity` PASS.
- Fresh external review on the final HEAD; push and open the PR; do not merge.

## 5. Stop if

- `code_lifecycle` still fails after section 3, or reports an error other than the three in the owner question before it.
- Any other suppression attribute count changes.
- `verify` shows any record difference.

**Owner:** msa-studio — ACCEPT — 2026-12-17.
