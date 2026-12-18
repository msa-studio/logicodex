# Owner decision — MOD-05 amendment: drop `ValidatedHir::codegen_input`

**Decision ID:** `OD-MOD-BC-05-VALIDATED-HIR-01-A1`
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-05 ratchet conflict at `ValidatedHir::codegen_input`"
**Amends:** `OD-MOD-BC-05-VALIDATED-HIR-01` section 2, last two bullets
**Base checked:** `origin/main` = `f031ab1e940c7723fdc55cf42e2ad753bbf0dc42`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-05-validated-hir-a1-20261218.md`, directly after `90fe337` in the MOD-05 PR.

---

## 1. Decision — Option C: the method is removed from MOD-05

The stop was correct; the owner decision was inconsistent. It asked for `ValidatedHir::codegen_input()` returning `CodegenInput` **and** for no ratchet change, and the return type alone creates `semantic_gate → codegen_contract`.

Checked on `f031ab1`: **no production module uses `codegen_contract`** (no edge points into it); `CodegenInput` is used only by `tests/cpb3_api_freeze.rs` (a size check) and the test mock behind `CodegenBackend`. `codegen_input()` would therefore be production code with no caller, a new edge, and a likely dead-code warning. Its only purpose is a future backend, which D-MOD-4 already defers to FUT-40.

So:

- **Do not add** `ValidatedHir::codegen_input()` in any form, and do not add a `CodegenInput` adapter anywhere (Options A and B are rejected).
- `codegen_contract` and `CodegenInput` stay exactly as they are; `cpb3_api_freeze` stays green unchanged.
- `allowed-edges.json` stays unchanged in MOD-05, as section 1 of the original decision says.

## 2. Replacement text for section 2 of `OD-MOD-BC-05-VALIDATED-HIR-01`

Delete the bullet beginning "`ValidatedHir::codegen_input(&self, layouts: &LayoutRegistry)` …". Everything else in section 2 stands: private fields, `pub(super)` constructor, ownership of the values codegen receives today, read-only `pub(crate)` accessors for `driver` and `codegen`, no setters, no `&mut`, no `Clone`, rustdoc on the type.

## 3. Record the deferral

In the stage boundary note `docs/architecture/stage-boundaries.md` (section 7 of the original decision), under the codegen stage, add one line: "A `ValidatedHir` → `CodegenInput` adapter is deferred to FUT-40 together with any real `CodegenBackend` implementation (D-MOD-4); adding it would create a production edge into `codegen_contract`, which no production module has today."

## 4. Stop if

- Any other part of MOD-05 adds a production edge.
- The ratchet fails for any reason after this amendment.

Everything else in `OD-MOD-BC-05-VALIDATED-HIR-01` applies unchanged.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
