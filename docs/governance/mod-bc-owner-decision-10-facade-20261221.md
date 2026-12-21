# Owner decision — MOD-10: façade in two commits (replace, then add)

**Decision ID:** `OD-MOD-BC-10-FACADE-01` (amends `OD-MOD-BC-10-MANIFEST-01` §4, and the per-child name rule of `OD-MOD-BC-01E-FACADE-REPLACE-01`, rule 3)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-10 facade verifier conflict"
**Base checked:** `origin/main` = `a05203e`; branch checkpoint `657d514`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-10-facade-20261221.md`, the next commit on the MOD-10 branch.

---

## 1. Finding (my error)

My rule 3 in `OD-MOD-BC-01E-FACADE-REPLACE-01` says the names imported from a child must be **identical** before and after a façade commit. The verifier implements exactly that. It checks it only for a child from which a line was **removed** (`gone`/`kept` in `check_facade`).

That rule was written for pure replacements. It did not provide for a commit that replaces a private import **and** adds a new re-export from the same child, as `types` needs here (replace `wrap_width_int_type`, add `basic_type_fn_type`). The verifier is correct to the rule; the rule was incomplete.

A pure addition, with no removed line, is checked only by the original M4 add-rules. A pure replacement keeps the name set identical. Both pass today.

## 2. Decision: Choice C, in an exact shape — two façade commits, no tool change

Choice A (a `tool:` PR) is not needed. Choice B is rejected: a private and a public import of the same name is a duplicate (E0252).

**F1 — `facade(mod-10): replace private imports with re-exports`.** Replacement only:

```rust
-use context::LlvmCompiler;
+pub use context::LlvmCompiler;
-use types::wrap_width_int_type;
+pub use types::wrap_width_int_type;
```

**F2 — `facade(mod-10): re-export basic_type_fn_type`.** Addition only, with no removed line:

```rust
+pub use types::basic_type_fn_type;
```

Run each with `--facade --surface-base a05203e --range <parent>..<commit>` (non-empty range). Each must PASS with 0 mismatches.

**Final shape** (replaces the grouped `pub use types::{…};` in `OD-MOD-BC-10-MANIFEST-01` §4):

```rust
pub use context::LlvmCompiler;
pub use types::basic_type_fn_type;
pub use types::wrap_width_int_type;
```

Line order is whatever `cargo fmt` keeps. The public paths `codegen::LlvmCompiler`, `codegen::basic_type_fn_type` and `codegen::wrap_width_int_type` are what the manifest requires; grouping is not. Do not merge the lines afterwards: removing a `pub use` line is not allowed in a façade commit.

## 3. Standing rule (MOD-11 onward)

If a child needs both a replacement and a new re-export, use two façade commits: replacement first (names identical), then additions (no removed lines). No owner question is needed. A single commit that does both stays a failure under rule 3.

## 4. Continue from `657d514`

1. `docs:` — this decision.
2. F1, then F2 (§2).
3. `fmt:` — only if needed.
4. `test:` — reader retargets.
5. The acceptance of `OD-MOD-BC-10-MANIFEST-01` §6 on the final HEAD:
   - equivalence `verify` twice;
   - freestanding `nm -u` before and after;
   - `architecture_fitness`;
   - `cpb3_api_freeze`;
   - `make quick`;
   - `make integrity`;
   - the coverage table and the reader inventory in the PR body;
   - external review, push, PR. No merge.

**Stop if** F1 or F2 fails. Send the exact output.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
