# Owner decision — classification metadata during MOD-BC (MOD-02a and standing rule)

**Decision ID:** `OD-MOD-BC-CLASSIFICATION-METADATA-01`
**Date:** 2026-12-17
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-02a owner question — classification line metadata after module-graph move"
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-classification-metadata-20261217.md`, in the MOD-02a PR.

---

## 1. MOD-02a — Option A approved

Add one separate commit to the MOD-02a PR that changes only the legacy `line` values of the affected `src/main.rs` entries in `docs/governance/nr2-message-classification.json` (37 top-level `sites` are in `src/main.rs`; update those whose line moved).

- Commit subject: `docs(mod-02a): update classification line pins after module-graph change (OD-MOD-BC-CLASSIFICATION-METADATA-01)`.
- Generate the values from the anchors (the resolver rule in `anchor_scheme`), not by hand-counting. Paste the old → new table in the PR body.
- Then: `nr3_enforcement`, `nr3_language_catalog`, `verify`, `make quick`, `make integrity`, fresh external review, push, PR, no merge.

## 2. Standing rule for the rest of MOD-BC

Every later MOD PR will move message sites: MOD-02b moves pipeline code into `driver`, and MOD-06 to MOD-12 split files into submodules. To avoid a stop on each PR, the following updates to `nr2-message-classification.json` are **pre-approved** in any MOD-BC PR, in their own commit, when the source change that caused them is move-only or covered by an owner decision:

| Field | Allowed change | Condition |
|---|---|---|
| `sites[].line` | new value | equals the line the unchanged anchor resolves to |
| `sites[].file` and `sites[].anchor.file` (top-level and `m3.sites`) | new path | the message literal moved in a commit that passes `verify_move_only.py`; `anchor.function`, `anchor.key`, `anchor.ordinal`, `anchor.text_anchor`, `text`, `class` and `key` are unchanged |
| `scope_files`, `m3.scope_files` | add the new files, remove files that no longer exist | must equal the files on disk as the tests require; no file in scope may be dropped while it still holds a site |
| `counts.per_file` | redistribute counts between files | `counts.total`, `U`, `I`, `R` unchanged |

**Not pre-approved — stop and ask:**

- any change to `key`, `class`, `text`, `anchor.function`, `anchor.ordinal` or `anchor.text_anchor`;
- adding or removing a site, or changing a total count;
- any change caused by an edit commit that is not covered by an owner decision (for example the MOD-D function decompositions, which change `anchor.function` and need their own decision);
- any change to the tests that read this file.

**Evidence in each PR body:** commit hash of the metadata commit; a generated table of every changed field (old → new); `nr3_enforcement` and `nr3_language_catalog` PASS.

## 3. Note for later

The legacy `line` pins exist only because `tests/nr3_language_catalog.rs` still reads them (`anchor_scheme` says to remove them together with that reader). Removing them would end this maintenance. It changes tests, so it is **not** part of MOD-BC; it can be proposed after MOD-14.

**Owner:** msa-studio — ACCEPT — 2026-12-17.
