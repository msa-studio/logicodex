# Owner decision — MOD-10: classification metadata repin (standing rule applies, full scope)

**Decision ID:** `OD-MOD-BC-10-METADATA-01` (clarifies `OD-MOD-BC-09-READERS-01` §3 and applies `OD-MOD-BC-CLASSIFICATION-METADATA-01`)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-10 metadata anchor repin required by integrity"
**Base checked:** `origin/main` = `a05203e`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-10-metadata-20261221.md`, the next commit on the MOD-10 branch.

---

## 1. Findings

1. **This repin is already pre-approved.** The standing rule `OD-MOD-BC-CLASSIFICATION-METADATA-01` §2 (`docs/governance/mod-bc-owner-decision-classification-metadata-20261217.md`) pre-approves these changes, in their own commit, in any MOD-BC PR whose source change is move-only:
   - `sites[].line`;
   - `sites[].file` and `sites[].anchor.file` (top level and `m3.sites`);
   - `scope_files` and `m3.scope_files`;
   - `counts.per_file`.

   No question was needed. The words "anchor change means stop" in `OD-MOD-BC-09-READERS-01` §3 mean what that rule lists as not pre-approved: `key`, `class`, `text`, `anchor.function`, `anchor.ordinal` and `anchor.text_anchor`, adding or removing a site, and any change to a total. I worded it too broadly.

2. **Your requested scope is too narrow.** On `main`, 405 sites have `file: "src/codegen.rs"`. Of these, **74** are anchored to functions that MOD-10 moved into child files:

   | Destination | Functions with sites |
   |---|---|
   | `context.rs` | `create_entry_alloca`, `create_entry_alloca_typed`, `local_ptr` |
   | `types.rs` | `type_id_to_llvm`, `basic_type_fn_type`, `int_llvm_type`, `hir_type_to_llvm`, `wrap_width_int_type` |
   | `abi.rs` | `bits_to_abi_value`, `float_abi_to_working`, `narrow_for_storage`, `widen_from_storage` |
   | `functions.rs` | `expect_frozen_function`, `emit_hir_function`, `wrap_native_entry_point` |
   | `statements.rs` | `emit_hir_stmt` (27 sites) |
   | `control_flow.rs` | `emit_hir_if`, `emit_hir_while`, `emit_hir_loop` |

   For these sites, `file` and `anchor.file` must change to the child path, as well as `line`. Updating `line` alone cannot pass: the anchor would no longer resolve in `src/codegen.rs`. The current failure is only the first assertion to fire. The other 331 sites stay in `src/codegen.rs` and change `line` only.

## 2. Decision

**One metadata commit:** `docs(mod-10): repin classification metadata after codegen split (OD-MOD-BC-CLASSIFICATION-METADATA-01)`. It contains only these changes in `docs/governance/nr2-message-classification.json`:

1. `sites[].file` and `sites[].anchor.file` change from `src/codegen.rs` to the child file that now holds `anchor.function`. This applies only to sites whose function moved under the manifest (`OD-MOD-BC-10-MANIFEST-01` §3).
2. `sites[].line` changes to the line the unchanged anchor resolves to, for every affected site.
3. `scope_files` and `m3.scope_files` gain each child file that now holds a site. `src/codegen.rs` stays in scope while it holds sites.
4. `counts.per_file` is redistributed. `counts.total`, `U`, `I` and `R` stay unchanged.

**Generate it, do not hand-edit it:**

- Use a one-off script, not committed, built on the existing anchor resolver.
- In the PR body, include:
  - a table of every changed field (site key, field, old → new);
  - entry counts by file, before and after;
  - a field-wise diff showing that `key`, `class`, `text`, `anchor.function`, `anchor.ordinal` and `anchor.text_anchor` are identical for all 405 sites;
  - `counts.total`, `U`, `I` and `R`, which must be unchanged.

**Validation:**

- `cargo test --test nr3_enforcement` passes, including `every_classification_anchor_resolves_and_is_consistent`.
- `cargo test --test nr3_language_catalog` passes.
- Then `make integrity` passes on the final HEAD, including `semantic_authority`.

**Stop if:**

- any anchor fails to resolve after the update;
- an `anchor.function` would need to change;
- the site count or any total changes;
- a site resolves to a file outside the manifest.

**Standing note for MOD-11 and MOD-12.** Expect the same repin, with `file`/`anchor.file` changes for every site whose function moves. It is pre-approved under the same rule and needs no question.

## 3. Then

Complete the acceptance of `OD-MOD-BC-10-MANIFEST-01` §6 on the final HEAD. Then external review, push, and the PR titled `MOD-10: …`. No merge.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
