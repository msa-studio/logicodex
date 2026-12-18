# Owner decision — MOD-05: `ValidatedHir` ownership and the codegen boundary

**Decision ID:** `OD-MOD-BC-05-VALIDATED-HIR-01`
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-05 `ValidatedHir` ownership boundary"
**Base checked:** `origin/main` = `f031ab1e940c7723fdc55cf42e2ad753bbf0dc42` (MOD-04, PR #206)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-05-validated-hir-20261218.md`, first commit of the MOD-05 PR.

---

## 1. Decision — Option B, with the codegen edge kept on purpose

`ValidatedHir` is owned by `semantic_gate`. Only that choice lets **Rust** enforce "only `semantic_gate` constructs it": a constructor in `hir` (Option A) or in a new leaf (Option C) could only be `pub(crate)`, which every module can call.

The card's step "codegen proper no longer imports `semantic_gate`" is **withdrawn**. It cannot hold while the test-visible `codegen::compile_lowered*` entries keep their defensive validation, and `tests/semantic_authority_boundary.rs` requires `codegen.rs` to contain `crate::semantic_gate::validate_lowered_module`. The edge `codegen → semantic_gate` already exists, points down the pipeline (codegen consumes the previous stage's output), and creates no cycle. No ratchet change in MOD-05.

## 2. The type

- New file `src/semantic_gate/validated.rs`; `src/semantic_gate.rs` gains `mod validated;` and `pub use validated::ValidatedHir;`.
- `pub struct ValidatedHir` with **private** fields and a `pub(super)` constructor, so only code inside `semantic_gate` can build it.
- It **owns** exactly the values codegen receives today on the production path (`src/driver.rs` lines 657–693), moved in, not referenced:
  - the `LoweredModule`;
  - `types` = the `TypeRegistry` **after** the check (today `semantic.types`);
  - `callables` = the `CallableRegistry` value passed to codegen today (the pre-check clone `callables`); if the check never mutates its copy, say so in the PR with evidence, and either source is fine;
  - `policy` = the `CapabilityPolicy` after the check (today `semantic.policy.clone()`).
- Read-only `pub(crate)` accessors for what `driver` and `codegen` need (for example `lowered()`, used by the F-ENTRY-001 `main` check in the driver). No setters, no `&mut` access, no `Clone`.
- `ValidatedHir::codegen_input(&self, layouts: &LayoutRegistry) -> CodegenInput<'_>` returns the frozen view. Take `layouts` as an argument if `ValidatedHir` does not hold them. `CodegenInput` is unchanged.
- Rustdoc on the type: what it proves, who builds it, and that it is consumed by `codegen::compile_validated`.

## 3. Construction paths

1. `SemanticContext::check_lowered_module_for_codegen(self, lowered: LoweredModule) -> Result<ValidatedHir, Vec<Diagnostic>>` — runs the same `check_lowered_module` once and wraps the result. The production driver uses this.
2. `semantic_gate::validate_lowered_module_for_codegen(lowered, types, callables, policy, io_gate) -> Result<ValidatedHir, Vec<Diagnostic>>` — the defensive path: builds the context exactly as `validate_lowered_module_with_gate` does today, then calls (1).
3. `validate_lowered_module` and `validate_lowered_module_with_gate` keep their signatures and diagnostics; they call (2) and drop the value. The 8 test files that call them stay unchanged.

## 4. Codegen

- `codegen::compile_validated(validated: ValidatedHir, object_path: &Path, options: &CodegenOptions) -> Result<CodegenArtifact>` holds the LLVM work now inside `compile_lowered_with_gate` after the gate. It never validates.
- `compile_lowered` and `compile_lowered_with_gate` keep their signatures, doc comments and the exact `anyhow!("semantic gate rejected lowered codegen input:\n…")` message. They call `crate::semantic_gate::validate_lowered_module_for_codegen(…)`, map errors as today, then call `compile_validated`.
- Place `compile_validated` **after** both wrappers in `codegen.rs`: `cpb2_callable_semantic_consumers.rs` (line ~2283) requires `validate_lowered_module` to appear before `Context::create()` in the text that follows `pub fn compile_lowered(`.
- Add a `compile_fail` doc-test on `compile_validated` showing a `LoweredModule` cannot be passed where `ValidatedHir` is required, and one showing `ValidatedHir` cannot be built outside `semantic_gate`.

## 5. Driver — single validation

In `src/driver.rs`, replace the `check_lowered_module(&lowered)` + `codegen::compile_lowered_with_gate(…)` pair (lines 657–693) with `check_lowered_module_for_codegen(lowered)` + `codegen::compile_validated(…)`. The F-ENTRY-001 check stays between them, reading `validated.lowered()`. Diagnostic rendering (`semantic_diagnostics_error(…, language)`) is unchanged. The `check` and `test` paths (lines ~991, ~1213) are not changed.

## 6. One test assertion — approved change

`tests/semantic_authority_boundary.rs` (lines ~16–21) requires the production source to contain `codegen::compile_lowered`. After MOD-05 the production path deliberately does not call it. Replace only that assertion with:

```rust
assert!(
    main_source.contains("codegen::compile_validated(")
        && main_source.contains("check_lowered_module_for_codegen(")
        && !main_union.contains("codegen::compile_lowered")
        && !main_union.contains("codegen::compile("),
    "production codegen must validate once and consume ValidatedHir"
);
```

Keep the `.check_lowered_module(&lowered)` requirement as it is (the `check` path still has it). This is stricter than before: it also proves the production path no longer validates twice. No other test changes.

## 7. Records and evidence

- Boundary note `docs/architecture/stage-boundaries.md`: one short section per stage (input type, output type, errors, owner), including `ValidatedHir`, the decision that `CodegenBackend` stays contract-only (D-MOD-4), and why `codegen → semantic_gate` remains.
- Classification metadata (`src/semantic_gate/validated.rs` in scope files) under `OD-MOD-BC-CLASSIFICATION-METADATA-01`.
- Corpus check: none of the files above is in `corpus.json`; `records.jsonl` must stay byte-identical.
- Performance: corpus compile time (median of 5) against `perf.json`; report the change from one validation pass instead of two.

## 8. Commits and acceptance

1. This decision file.
2. `edit(mod-05): add ValidatedHir and validating constructors in semantic_gate`.
3. `edit(mod-05): codegen compile_validated behind unchanged wrappers`.
4. `edit(mod-05): driver validates once` + the section 6 assertion, in the same commit.
5. `docs(mod-05): stage boundary note`, classification metadata, `CHANGELOG.md` ("Internal API" line).

Acceptance: `verify` PASS with `records.jsonl` byte-identical; `cpb3_api_freeze`, `semantic_authority_boundary`, `cpb2_callable_semantic_consumers` and all tests calling `validate_lowered_module*` green; doc-tests pass; `make quick`; `make integrity`; fresh external review; push; PR; no merge. Edit commits are not move-only; if they exceed 500 lines in total, `size-exception` is granted with a per-commit breakdown.

## 9. Stop if

- `ValidatedHir` would need a public constructor, `Clone`, or mutable access.
- Any diagnostic text, exit code or `verify` record changes.
- A test other than the one in section 6 needs a change.
- `codegen` would need anything from `semantic_gate` besides `ValidatedHir` and the defensive validation call.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
