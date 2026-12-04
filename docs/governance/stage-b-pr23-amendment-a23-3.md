# Logicodex Stage B — Amendment A23-3: PR-23 protected test fixture exception

**Date:** 2026-12-04
**Repository:** `msa-studio/logicodex`
**Baseline:** `origin/main` `97d2791` (#172, PR-22 merged)
**Status:** OWNER DECISION.

## Approved mechanical exception

Exactly one change is allowed in `src/semantic_gate.rs`:

```rust
tests: Vec::new(),
```

Location: the existing `#[cfg(test)]` `LoweredModule` struct literal in `ffi_test_artifact` at approximately line 3418.

Constraints:

- no other line in `src/semantic_gate.rs`;
- no production semantic-gate logic;
- no test behavior or assertion changes;
- separate commit: `test: add tests field to semantic_gate test fixture`;
- PR body must list this under `MECHANICAL-PROTECTED` with the exact one-line diff;
- `git diff <base> -- src/semantic_gate.rs` must show only that line.

All A23-2 protected boundaries remain unchanged.

## Reserved-prefix correction

- No name-pattern exemption is permitted.
- User-written names beginning with `ldx_`, including `ldx_test_<digits>`, remain rejected by the existing check in `src/hir.rs`.
- Compiler-generated test callables are exempt by provenance only: they are created by lowering and listed in `LoweredModule` test metadata.
- If the reserved-name check runs before synthesis, no exemption is needed.
- Required regression: source declaring `function ldx_test_1()` or `let ldx_test_1` is rejected.
