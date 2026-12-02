# Logicodex Stage B Memory — D7 Scope Amendment A7-1 and Standing Rule SR-1

**Date:** 2026-12-02
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `f7c1c2f2fd1e3cbaf060d1e4029b2a397d852321` (#148)
**Applies to:** PR-3 (D7 passing modes) and all later PRs in the D5–D9 plan
**Status:** OWNER-APPROVED for agent execution when this file is committed or handed to the agent by the owner

---

## 1. Why this amendment exists

The PR-3 agent correctly stopped with `BLOCKED_PENDING_D7_SCOPE_AMENDMENT`.
Adding a passing-mode field to the parameter structs breaks existing struct literals in test files that the PR-3 task card did not list. This was a gap in the task card, not a design problem.

Verified at `f7c1c2f`:

| Struct | Definition | Literals outside card-listed source files |
|---|---|---|
| `ast::Param` | `src/ast.rs:178` | `tests/cpb2_callable_metadata_boundary.rs` (2), `tests/cpb2_diagnostic_span_propagation.rs` (1), `tests/cpb2_callable_semantic_consumers.rs` (1) |
| `hir::ParamAst` | `src/hir.rs:47` | `tests/cpb2_callable_closure.rs` (3) |
| `HirParam` | `src/hir.rs:385` | `tests/cpb2_callable_semantic_consumers.rs` (1) |

No alternative design avoids touching these files: every Rust struct literal must name all fields, and storing modes on the function declaration would break the function-declaration literals in the same tests.

Two clarifications:

1. `tests/m13_pass_modes.rs` was already in scope: the PR-3 card names it as the new test file under "Tests". It was omitted only from the "Files" line.
2. The D3-A budget is not exceeded: D3-A excludes tests and docs. The source file count stays at 8 or fewer.

---

## 2. Amendment A7-1 (PR-3 scope)

PR-3 may additionally change:

**(a) Mechanical fixture updates only** in:

- `tests/cpb2_callable_metadata_boundary.rs`
- `tests/cpb2_diagnostic_span_propagation.rs`
- `tests/cpb2_callable_closure.rs`
- `tests/cpb2_callable_semantic_consumers.rs`

"Mechanical" means: add the new mode field, set to the default `Let`, to existing `Param` / `ParamAst` / `HirParam` literals. Nothing else. No assertion, expected value, diagnostic text, test name or test logic may change.

**(b) New file** `tests/m13_pass_modes.rs`, as already named in the PR-3 card.

**(c) Clarification:** `ParamAst` in `src/hir.rs:47` is in scope as part of `src/hir.rs`. It must receive the same mode field as `ast::Param` and `HirParam`, and AST→HIR lowering (`src/hir.rs` ~1022, 1089, 1122, 1212) must carry the mode through.

Budget: unchanged. PR-3 source budget remains 8 files / 600 changed lines (tests excluded). Report q = max(files/8, lines/600).

Everything else in the PR-3 card is unchanged: rules 1–4 of D7, the three new diagnostics (`InoutArgumentNotLocal`, `InoutAliasConflict`, `MoveOutOfBorrowedParam`), the seven required tests, and the stop conditions.

---

## 3. Standing rule SR-1 (all later PRs)

Stop condition 2 ("a change needs a file not named in its card") is amended as follows:

> Mechanical fixture updates in `tests/` that are forced by adding a field or variant to a struct or enum in a card-listed source file are in scope, provided that no assertion, expected output, diagnostic text or test logic changes. Each such file is listed in the PR body under `MECHANICAL` with one line saying which field or variant forced the change.

SR-1 does **not** allow:

- changing any non-test file outside the card;
- changing what an existing test checks, even to make it pass;
- adding new tests to existing files (new tests go in the card's named new file);
- any change in `research/prototypes/c0_corpus/` (frozen).

If a non-mechanical change to an existing test seems necessary, stop condition 3 still applies: stop and report.

---

## 4. Instructions to the PR-3 coding agent

1. Rebase on latest `origin/main`; record the SHA. Re-verify the line numbers above.
2. Add `PassMode { Let, Inout, Sink }` and the `mode` field to `ast::Param`, `hir::ParamAst` and `HirParam`.
3. Apply mechanical updates (A7-1 a) to the four test files. Do this in a **separate commit** titled `test: add default pass mode to existing param fixtures (mechanical, A7-1)` so the reviewer can check it in isolation.
4. Implement the rest of PR-3 exactly per the D5–D9 card: dictionary tokens (`INOUT`/`UBAH`, `SINK`/`AMBIL`/`CONSUME`), lexer, parser (parameter sites only, not struct fields), lowering, `semantic_gate` rules 1–4, codegen (`inout` lowered to a pointer to the caller's storage, never `TypeKind::Pointer` in HIR), diagnostics in `src/span.rs`.
5. Write `tests/m13_pass_modes.rs` with the seven required tests.
6. Run the full `cargo test`; paste output.
7. PR body must include:

```markdown
Task: C7 (PR-3, D7 passing modes)   Agent: <name>
Baseline: <SHA>   Head: <SHA>
Files changed: <git diff --stat>
Source files: <n>/8   Source lines: <n>/600   q: <value>
MECHANICAL (A7-1 / SR-1):
- tests/cpb2_callable_metadata_boundary.rs — mode: Let added to ast::Param literals
- tests/cpb2_diagnostic_span_propagation.rs — mode: Let added to ast::Param literal
- tests/cpb2_callable_closure.rs — mode: Let added to hir::ParamAst literals
- tests/cpb2_callable_semantic_consumers.rs — mode: Let added to Param/HirParam literals
Tests run: <command> -> <pasted output>
New findings (not fixed): <ID, file:line>
Stop conditions hit: <none | detail>
Not claimed: M13 complete, Stage B closed, any DS/HG PASS
```

---

## 5. Instructions to the PR-3 reviewer (RV-3 additions)

1. Check out the mechanical commit alone. Run `git diff <parent> <mechanical-commit>`:
   every changed line in the four test files must be only the added mode field set to `Let` (plus any formatting forced by it).
   Any other change → **BLOCK**.
2. Confirm `ParamAst`, `ast::Param` and `HirParam` all carry the mode, and that lowering preserves it (dump HIR for one `UBAH` and one `AMBIL` function).
3. Confirm no pointer type represents `inout` in HIR; confirm IR passes a pointer to the caller's alloca.
4. Re-run all `PTR<T>`, FFI and raylib layout tests; they must be unchanged and pass.
5. Confirm source budget figures in the PR body against `git diff --stat` (tests excluded).

Verdict format: reviewer, commit, **APPROVE** / **REQUEST CHANGES** / **BLOCK**, findings with file:line, tests re-run with output, confidence.

---

## 6. Authority

- This amendment changes only the PR-3 file scope and stop condition 2. D5–D9 decisions (`docs/governance/stage-b-memory-owner-decisions-d5-d9.json`, `OWNER_ACCEPTED`) are unchanged.
- `semantic_gate` remains the sole meaning authority; HIR is canonical; LLVM is the sole production backend; no mandatory runtime in freestanding; `PTR<T>` and FFI behaviour must not change.
- Recommended: commit this file as `docs/governance/stage-b-memory-d7-scope-amendment-a7-1.md` (or record A7-1 and SR-1 in the D5–D9 JSON) in a docs-only PR before or together with PR-3.
