# Logicodex Stage B — Amendment A23-2: PR-23 Native Test Framework HIR and execution contract

**Date:** 2026-12-04
**Repository:** `msa-studio/logicodex`
**Baseline:** `origin/main` `97d2791` (#172, PR-22 merged)
**Status:** OWNER DECISION. Supersedes the unresolved HIR, mixed-entry, result-normalization, provenance, and scope-audit points from the PR-23 clarification request v2.

## Decisions

### H1 — HIR and namespace

- Test bodies lower to ordinary private HIR functions named `__ldx_test_<n>`.
- The `__ldx_test_` prefix is reserved and unspellable by users.
- `LoweredModule` carries ordered metadata records:
  `{source_name, synthesized_callable, source_span, root_module}`.
- Source test names are unique across all root top-level function and test names.
- Uniqueness is enforced before callable resolution with the existing `semantic_gate.duplicate_function_definition` condition.
- Source test names never enter the callable symbol table.
- Metadata order is source order.
- Only root-module records are executable.
- Imported-module records are dropped in `lower_with_modules`.
- Root provenance comes from the module loader, never from names or spans.

### M1 — mixed `main` and tests

Correction to A23-1 rule 2:

- `check` accepts a root file containing `main` and tests.
- `logicodex test` rejects a root file defining `main` with a catalog-backed CLI diagnostic.
- A new catalog key is allowed; no new `DiagnosticCode` is allowed.
- `compile` builds `main` normally; private test functions are unused.
- Test-only files remain rejected by `compile` per A23-1 rule 7.
- Distinct `main` and test names are not treated as duplicate definitions.

### R1 — result normalization

- Each synthesized entry computes the full `I64` result.
- It returns literal `0` or `1` through a HIR branch.
- Each test is compiled and run as a separate artifact.
- The runner asserts only the normalized `0/1` result.
- `return 256` produces `FAIL` and process exit `1`.

### Provenance and protected boundaries

- Only root-module test metadata is executable.
- Imported-module test metadata is dropped.
- Provenance comes from the module loader.
- No changes are permitted to `semantic_gate`, `codegen`, `layout`, `lib/**`, Cargo manifests, ABI, backend, or ownership.
- Stop if any protected change is required.

### Scope audit

Before commit, run:

```bash
git status --short
git diff --name-only "$BASE"
git diff --cached --name-only
git ls-files --others --exclude-standard
```

After commit, run:

```bash
git diff --name-only "$BASE..$HEAD"
```

Conditional paths:

- `tests/fixtures/tf1/**` only if used;
- `docs/governance/reviews/**` only if the final diff exceeds 1,000 changed lines and two review records are required;
- `docs/governance/stage-b-pr23-amendment-a23-1.md` is committed evidence and must not be modified.
