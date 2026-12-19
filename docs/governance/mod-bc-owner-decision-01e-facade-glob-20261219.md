# Owner decision — MOD-01e: M4 replacement of a private child glob

**Decision ID:** `OD-MOD-BC-01E-FACADE-GLOB-01` (amends `OD-MOD-BC-01E-FACADE-REPLACE-01`)
**Date:** 2026-12-19
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-01e M4 private glob replacement"
**Base checked:** `origin/main` = `5f3c218e42831ff26318860ea26ee43690bb8a8d` (MOD-08a, PR #212)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-01e-facade-glob-20261219.md`, in the MOD-01e PR, right after `OD-MOD-BC-01E-FACADE-REPLACE-01`.

---

## 1. Finding

The MOD-08a façade commit replaced `use model::*;` with explicit names. I missed this in `OD-MOD-BC-01E-FACADE-REPLACE-01`: I checked only the final `src/hir.rs`, not the commit diff. Merged history cannot be repaired, so **Option 2 is rejected**.

Owner-side check on `main`. `src/hir/model.rs` is unchanged since the façade commit, so this reflects the commit's head:

- `model.rs` has **41** top-level items visible to `hir` (`pub`, `pub(crate)`, `pub(super)`, `pub(in crate::hir)`);
- it has **no** non-private `use`, and **no** top-level macro invocation or `macro_rules!`;
- `src/hir.rs` imports exactly those **41** names from `model` explicitly (40 by `pub use model::{…}`, plus `use model::TEST_CALLABLE_PREFIX;`);
- `src/hir.rs` itself defines none of them;
- no `model` glob remains.

The replacement was therefore complete.

**Why completeness is the condition:**

- An explicit import shadows every glob and the prelude. With full coverage, every name that resolved through `use model::*;` still resolves to the same `model` item.
- With partial coverage, an uncovered name could silently resolve somewhere else, for example through the remaining `use builtins::*;` or the prelude.

So the rule demands exact coverage, not just a successful compile.

## 2. Decision: Option 3, an exact rule

In addition to `OD-MOD-BC-01E-FACADE-REPLACE-01` rules 1–4, a `facade:` commit may remove one private child glob when all of the following hold:

- **G1 — Form of the removed line:** exactly `use CHILD::*;`. It is non-`pub`, and `CHILD` is a direct child module declared in the façade file.
- **G2 — Computable surface.** The verifier computes the glob surface `S` from `CHILD`'s file at the commit head: the names of top-level `fn` (with any qualifiers), `struct`, `enum`, `union`, `const`, `static`, `type`, `trait` and `mod` items whose visibility is `pub`, `pub(crate)`, `pub(super)` or `pub(in crate::P)`, where `P` is the façade module or one of its ancestors. Fail closed with "glob surface not computable" if `CHILD`'s file contains:
  - a non-private `use`;
  - `macro_rules!` or `#[macro_export]`;
  - a top-level macro invocation;
  - a top-level item that `classify()` reports as `unknown`.
- **G3 — Façade definitions excluded.** Names defined by the façade file itself are removed from `S`, because they shadowed the glob.
- **G4 — Exact coverage.** After the commit, the set of names the façade imports from `CHILD` (public and private lines together) equals `S` exactly. Each such line passes the existing M4 rules: no alias, no glob, correct visibility for re-exports.
- **G5 — No glob left.** After the commit, the façade has no glob import from `CHILD`. Globs from other children stay untouched; removing more than one glob in the same commit is allowed only if each passes G1–G5 independently.
- **G6 — Everything else stays strict.** Single façade file only, and no other removed or reordered line. Removing `pub use CHILD::*;`, `use crate::…::*;` or `use super::*;` is still a failure.

## 3. Self-tests

**Replace** the earlier row "`use child::*;` removed → FAIL" with these rows:

| Case | Expected |
|---|---|
| glob → explicit imports covering every visible item | PASS |
| glob → explicit imports missing one visible item | FAIL |
| covering imports mixing `pub use` and private `use` | PASS |
| child has a private item plus a `pub(super)` item; only the `pub(super)` one imported | PASS |
| façade defines a name the child also has; that name not imported | PASS |
| child contains `pub use other::X;` | FAIL (not computable) |
| child contains a top-level macro invocation | FAIL (not computable) |
| `pub use child::*;` removed | FAIL |
| `use crate::a::*;` removed | FAIL |
| glob removed but another `use child::*;` remains | FAIL |

Every other earlier outcome must stay unchanged. Report the new self-test total in the PR body.

## 4. Real-history check

Run `--facade` on the façade commit **alone**: range `7b679ae^..7b679ae`, from the PR branch or an exact scratch reproduction, with the parent commit as base. Do not use the whole-PR base `2d3a431`, because a range that includes the move and wire commits is not a façade commit.

The expected PASS covers:

- the `model` glob, under G1–G6 with |S| = 41;
- the `context` and `symbols` replacements, under `OD-MOD-BC-01E-FACADE-REPLACE-01`;
- the added `use model::TEST_CALLABLE_PREFIX;`.

If `context` or `symbols` still fail after the glob rule passes, stop with OWNER-QUESTION and the exact message.

## 5. Acceptance (unchanged otherwise)

- Self-test passes.
- `--wiring` passes on the MOD-07 and MOD-08a `wire:` commits and on the `public_callables` commit.
- `--facade` passes as in §4.
- `verify` passes.
- `architecture_fitness` and `cpb3_api_freeze` pass.
- `make quick`, `make integrity`.
- External review, push, PR titled `MOD-01e: …`. No merge.

**Next:** MOD-08b.

**Owner:** msa-studio — ACCEPT — 2026-12-19.
