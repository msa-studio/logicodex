# Owner decision — MOD-09 test layout and path set; MOD-01h before MOD-09

**Decision ID:** `OD-MOD-BC-09-LAYOUT-01`
**Date:** 2026-12-20
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-09 Owner Question — Semantic Gate Test Layout and Split Manifest"
**Base checked:** `origin/main` = `d136fc9` (MOD-08b, PR #217)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-09-layout-20261220.md`, first commit of the MOD-01h PR. The MOD-09 PR body cites it.

---

## 1. Findings (owner side, on `d136fc9`)

**A. M3 and R2 widen visibility in top-level module files. This is a defect in my own rules.**

For a top-level module file (`src/X.rs`), `pub(super)` means visible to the crate root, which is the same as `pub(crate)`. The verifier still treats it as narrow:

| Check | Result on `src/semantic_gate.rs` |
|---|---|
| `vis_forms` | returns `['pub(super) ']` (the same for `src/parser.rs`, `src/hir.rs`, `src/lexer.rs`) |
| `vis_inserted('fn secret() {}', 'pub(super) fn secret() {}', …)` | accepted |
| `new_mod_ok(…, 'pub(super) mod zz;')` (R2) | accepted |

So a `wire:` commit in a coordinator could make a private item, or a new submodule, visible to the whole crate. That contradicts work-order rule 6, and for MOD-09 it would undermine the "no outside imports" rule.

**Merged history is clean.** `src/lexer.rs`, `src/parser.rs` and `src/hir.rs` contain no `pub(super)`. The three in `src/semantic_gate.rs` are inside the nested `test_affine_override` module, where they mean `semantic_gate` reach. They predate MOD-BC.

**B. Test layout.** M2 extracts an inline module only to `NAME.rs`, never to `NAME/mod.rs`. MOD-07 and MOD-08b used `tests.rs`.

**C. A second test-only module.** `#[cfg(test)] mod test_affine_override` (line 64) is used by production code under `#[cfg(test)]` (`ownership_class`, lines 2296 and 2313) and by the tests. Its members are `pub(super)`, which here means `semantic_gate` reach.

**D. The fitness rule** in the MOD-09 card ("no module outside `semantic_gate` imports its submodules") is a change to `tests/architecture_fitness.rs`. That is a `tool:` change, and `tool:` changes cannot share a PR with `move:` commits.

## 2. MOD-01h — `tool:` PR before MOD-09

**Files:**

- `scripts/dev/verify_move_only.py`
- `tests/architecture_fitness.rs`
- this decision file

Gate per `OD-MOD-BC-01E-TOOL-CLASS-01` §2.

### T1 — no crate-wide reach through `super`

For a file whose module is top-level (`src/X.rs` or `src/X/mod.rs`, module path of length 1):

- `vis_forms` no longer offers `pub(super) `;
- R2 rejects `pub(super) mod NAME;`.

`pub(in crate::X)` stays accepted; it is equivalent to private. Files nested deeper are unchanged.

**Self-tests:**

| Case | Expected |
|---|---|
| `pub(super) fn` inserted in `src/semantic_gate.rs` | FAIL |
| `pub(super) mod x;` (new file) in `src/semantic_gate.rs` | FAIL |
| `pub(in crate::semantic_gate) mod x;` in `src/semantic_gate.rs` | PASS |
| `pub(super) fn` in `src/semantic_gate/x.rs` | PASS (unchanged) |
| R1/R2 in `src/hir/lowering/*.rs` and `src/hir/lowering/mod.rs` | unchanged |

**Real history:** re-run `--wiring` on every merged `wire:` commit you can reach (MOD-06, MOD-07, MOD-08a, MOD-08b), with `--surface-base` where it was used. All must still pass. If one fails, stop: it would mean that commit used the hole.

### T2 — sealed submodules fitness rule

Add a test to `tests/architecture_fitness.rs`:

- **Sealed list:** `["semantic_gate"]`.
- **Rule:** for each sealed module `S`, no production or test source file outside `src/S.rs` and `src/S/**` may reference `crate::S::CHILD` (or, for `S` itself, `self::CHILD` / `super::…::CHILD` resolving to it), where `CHILD` is a module declared in `src/S.rs`. Grouped imports count: `use crate::S::{CHILD::x, …}`.
- **Allowed:** references to items re-exported by `S` (`crate::S::ValidatedHir`).

**Self-tests (with `synth`):**

| Case | Expected |
|---|---|
| `src/driver.rs` using `crate::semantic_gate::types::X` | FAIL |
| grouped `use crate::semantic_gate::{types::X}` | FAIL |
| `crate::semantic_gate::ValidatedHir` | PASS |
| `src/semantic_gate/ownership.rs` using `super::types::X` | PASS |

The live test passes on `main`: today only `validated` exists, and it is reached through the re-export.

**Acceptance:** baseline `verify`, `architecture_fitness` (all tests), `cpb3_api_freeze`, `make quick`, `make integrity`. External review, push, PR titled `MOD-01h: …`. No merge.

## 3. MOD-09 decisions (after MOD-01h merges)

### 3.1 Test layout: Option A

Extract the inline `#[cfg(test)] mod tests { … }` to **`src/semantic_gate/tests.rs`** by M2, byte-identical. The card's "`semantic_gate/tests/`" is read as the module `semantic_gate::tests`.

- Option B is rejected: M2 does not support `mod.rs`, and the layout gains nothing.
- Option C is rejected: the card says move-only.

### 3.2 `test_affine_override` stays inline in the coordinator

Do not extract it. It is a test hook used by production code, not a test suite. Wherever `ownership_class` lands, add `#[cfg(test)] use super::test_affine_override;` there by W1. Its `pub(super)` members already reach `semantic_gate` and its descendants. The extracted tests keep reaching it through `use super::*;`.

### 3.3 Production path set: confirmed

- `src/semantic_gate/context.rs`
- `src/semantic_gate/types.rs`
- `src/semantic_gate/ownership.rs`
- `src/semantic_gate/control_flow.rs`
- `src/semantic_gate/callables.rs`
- `src/semantic_gate/metadata.rs`
- `src/semantic_gate/numerics.rs`
- `src/semantic_gate/text.rs`
- `src/semantic_gate/arrays.rs`
- `src/semantic_gate/generics.rs`
- `src/semantic_gate/io.rs`
- `src/semantic_gate/ffi.rs`
- `src/semantic_gate/tests.rs`
- the existing `src/semantic_gate/validated.rs`

Splitting the card's "callables and metadata integrity" into two files is accepted.

**Name rule.** `types`, `ffi` and `context` also exist as crate-level modules or concepts. Moved code keeps its absolute paths (`crate::types::…`, `crate::ffi::…`), as it uses them today. Stop if any moved or wiring line would make a bare `types::`, `ffi::` or `context::` refer to a different module than at base.

### 3.4 Coordinator and API

- The `validate_*` entry points stay in `src/semantic_gate.rs`.
- Every `pub` item moved out, for example `SemanticContext`, `AffineState`, `TargetClass`, `IoGrants`, `IoGate`, `IoCapability`, `io_intrinsic_capability`, `IoGateViolation` and `LpeTypeObservation`, is re-exported by `facade:` from its direct child, with `--facade --surface-base PR_BASE`.
- Show the coverage table (§2.1 of `OD-MOD-BC-08A-BOUNDARIES-01`).
- Submodule declarations in the coordinator stay private (`mod x;`); T2 then enforces the card's fitness rule.

### 3.5 Standard items

- **Dividers:** the two dividers (lines 4295 and 4517) are inside the test module and move whole with M2. No divider preparation is needed.
- **Commit runs:** per `OD-MOD-BC-08B-DIVIDERS-02` §3.
- **NR-3:** retarget production child files; test-only files stay excluded (MOD-01d). Catalog anchors follow the standing metadata rule; any `anchor.function` change means stop.
- **CODEOWNERS:** add `/src/semantic_gate/`.
- **Corpus:** check every changed path against `corpus.json` before the first commit.
- **Negative scans:** additive paths only.
- **Tests:** all memory and rejection tests unchanged.
- **Size:** the coordinator file is at most 300 lines, or the PR body explains the excess with an item count.

**Sequence:** MOD-01h → MOD-09 → MOD-10.

**Owner:** msa-studio — ACCEPT — 2026-12-20.
