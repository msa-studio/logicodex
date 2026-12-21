# Owner decision — MOD-10: coordinator move path and in-impl section dividers

**Decision ID:** `OD-MOD-BC-10-PREP-01` (amends `OD-MOD-BC-10-MANIFEST-01` §6)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-10 move verifier blockers"
**Base checked:** `origin/main` = `a05203e38d3b7d771d2440bce0ba2c0ea173ea5f`; branch checkpoint `6ced6e1`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-10-prep-20261221.md`, the next commit on the MOD-10 branch.

---

## 1. Blocker 1 — Choice A accepted

Leaving `src/codegen.rs` out of `move_paths` was my omission in `OD-MOD-BC-10-MANIFEST-01` §6. In every split the coordinator is a move path, as `src/semantic_gate.rs` was in MOD-09.

Commit `chore(mod-10): register codegen coordinator move path`, which adds only `src/codegen.rs` to `strict.move_paths`. Choice B is rejected.

## 2. Blocker 2 — Choice C rejected; the standing divider rule applies

I checked with `impl_parts` on the raw block-2 text at `a05203e`:

| Variant | Members | Non-member text |
|---|---|---|
| As is | 52 | the 4 `// ─── … ───` comments |
| **Choice C** (blank lines before and after each comment) | 52 | the same 4 comments — **no effect** |
| Remove only the blank line **after** each comment | 52 | none |

In the last variant, each comment is attached to the member below it.

Inside an impl, a comment separated by blank lines is always non-member text. Only attaching it to a member works. This is exactly the standing rule of `OD-MOD-BC-08B-DIVIDERS-01` §3, gated by `OD-MOD-BC-08B-DIVIDERS-02` §2. It is pre-approved, and a future case needs no question. Choice D is not needed: attachment follows from the source order. Choice E is not needed either.

Commit `chore(mod-10): attach codegen impl section dividers`. It deletes only the one empty line directly after each of the four dividers:

- `// ─── HIR Block / Statement / Expression Emitters ───`
- `// ─── HIR Type Helpers ───`
- `// ─── CallableRegistry predeclaration ───`
- `// ─── Struct registration ───`

**Gate (show each output in the PR body; `PREV` is the commit before it):**

1. `git diff --numstat PREV..HEAD` prints exactly `0	4	src/codegen.rs`.
2. `git diff --ignore-blank-lines PREV..HEAD | wc -c` prints `0`.
3. `git diff -U0 PREV..HEAD | grep -E '^[+-]' | grep -vE '^(\+\+\+|---) '` prints exactly four lines, each `-` alone.
4. `git diff -U1 PREV..HEAD | grep -B1 -E '^-$'` shows each deleted line directly preceded by one of the four divider lines.
5. `cargo fmt --check` passes.

**Resulting placement (comment text unchanged):**

| Divider | Attaches to | Ends up in |
|---|---|---|
| "HIR Type Helpers" | `hir_type_to_llvm` | `types.rs` |
| "CallableRegistry predeclaration" | `predeclare_callables` | `functions.rs` |
| "Struct registration" | `register_hir_struct` | stays in the coordinator |
| "HIR Block / Statement / Expression Emitters" | `local_ptr` | `context.rs` |

The last label no longer describes the code around it after the move. That is accepted for MOD-10, because the text must not change in a split. Record it in the PR body as a MOD-13 cleanup item: reword or drop section dividers that no longer describe their file.

## 3. Sequence from `6ced6e1`

1. `docs:` — this decision.
2. `chore:` — coordinator move path (§1).
3. `chore:` — attach dividers (§2).
4. `move:` — `context.rs`, then the other five destinations, per the binding manifest. Each runs in default mode with zero mismatches, on a non-empty range.
5. Then `wire:`, `facade:`, `fmt:` and `test:` as in `OD-MOD-BC-10-MANIFEST-01` §6, with its acceptance unchanged.

**Stop if** any mismatch remains after steps 2 and 3. Send an OWNER-QUESTION with the exact output.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
