# Owner decision — MOD-07 parser split and impl-member move verification

**Decision ID:** `OD-MOD-BC-07-IMPL-SPLIT-01`
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-07 parser split move-verifier boundary"
**Base checked:** `origin/main` = `de083eeef74ac4b12db317ffa2c444d6ef43e9b3` (MOD-06, PR #208)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-07-impl-split-20261218.md`, first commit of the **MOD-01c** PR (§2). The MOD-07 PR body cites it.

---

## 1. Decision

**Option B, delivered as a separate prerequisite PR `MOD-01c`, before MOD-07.** Options A and C are rejected. Your stop was correct.

Reasons:

1. **The boundary repeats in later PRs.** Large single inherent `impl` blocks on `de083ee`:

   | File | Block | Lines | MOD-BC PR |
   |---|---|---|---|
   | `src/parser.rs` | `impl Parser` | 1,941 | MOD-07 |
   | `src/hir.rs` | `impl<'a> LoweringContext<'a>` | 1,587 | MOD-08b |
   | `src/hir.rs` | `impl Monomorphizer` | 1,286 | MOD-08b |
   | `src/semantic_gate.rs` | `impl SemanticContext` | 3,312 | MOD-09 |
   | `src/codegen.rs` | `impl<'ctx> LlvmCompiler<'ctx>` (three blocks) | 2,988 / 1,083 / 1,261 | MOD-10, MOD-11 |

   Under Option A, about 13,000 lines across five PRs would be relocated in `edit:` commits that no tool checks. That defeats D-MOD-2.

2. **The extension restores the original intent rather than loosening it.** The MOD-01 card (work order, MOD-01 item 4) defined the verifier at line level: every added line must match a removed line. The item-level verifier is stricter on structure but cannot see inside an `impl`. Matching at member level keeps every body, visibility and residual check.

3. **A verifier must not change in the same PR whose moves it verifies.** So the extension goes in its own PR.

Correction to the question's trade-off note: `verify_move_only.py` is not in `harness-lock.json`. It is MOD-01 tooling listed in `move-allowlist.json` `bootstrap_paths`, so it changes under `--bootstrap`, as in MOD-01b.

**Your local attempt:** discard it (`reset` to `origin/main`). Nothing in it is reused. The `cursor.rs:1: unparsable (unbalanced delimiter …)` failure: report its cause in the MOD-01c PR body. A likely cause is a cut that included the closing `}` of the original block; the base file itself parses cleanly (11 items, empty residual). If the cause is the tokenizer, MOD-01c fixes it with a regression self-test.

## 2. MOD-01c — impl-member and module-extraction granularity

**Files:** `scripts/dev/verify_move_only.py` (including its built-in self-test), this decision file. Nothing else. Commit the code under `--bootstrap`. Allowlist schema stays `mod-bc-move-allowlist-v1`.

### Rule M1 — inherent impl members

- An **inherent impl** is a top-level `impl` item whose header (text before the opening `{`) has no `for` keyword at depth 0.
- **Header key:** the header normalized as today (`norm`), including generics and any `where` clause. Headers must match exactly.
- **Members:** each `fn`, `const` or `type` inside the block, together with the outer attributes, `///` doc comments and adjacent plain `//` lines immediately above it. Attachment uses the same rule as for top-level items.
- **Matching:** when a commit deletes or adds an inherent impl, compare per header key. The multiset of deleted members must equal the multiset of added members. Member text is compared exactly as items are today.
- **Block counts may differ** (1→N, N→1, N→M), and blocks may sit in any allowlisted move paths.
- **Each of these is a failure:**
  - a member moved to a different header key;
  - a member duplicated or dropped;
  - any visibility difference (reported as "visibility change");
  - any non-member text inside a block, on either side.
- **Trait impls** (`impl … for …`) stay whole-item only.

### Rule M2 — inline module to file

- **Deletion side:** in file `F`, the deleted item `ATTRS VIS mod NAME { BODY }`.
- **Addition side:**
  - in the same file `F`, the line `ATTRS VIS mod NAME;`, with attributes and visibility identical to the deleted item;
  - a new file at the standard child path: `F` without `.rs` plus `/NAME.rs`, or the directory of `F` plus `NAME.rs` when `F` is `lib.rs`, `main.rs` or `mod.rs`.
- **Match:** `BODY` is split into items and residual with the existing rules, and must equal the new file's items and residual. Indentation is ignored, as `norm` already does.
- **Failures:**
  - a `#[path]` attribute;
  - an inner attribute `#![…]` in `BODY`;
  - any other difference.

### Rule M3 — `--wiring` mode, for `wire:` commits

Every changed file must be in `move_paths`. Allowed changes are only these:

- `mod NAME;` lines added or removed, optionally with `#[cfg(test)]`;
- non-`pub` `use` lines added or removed, including `use super::*;`;
- one-for-one replacements of a line where the only difference is an inserted `pub(super) ` or `pub(in crate::P) `. `P` must be the parent module of the file, so the reach equals today's private reach.

Anything else fails, explicitly including `pub`, `pub(crate)`, `pub use`, and any body change.

### Self-tests to add (all existing self-tests keep their outcome)

M1:

1. 1→3 split under the same header: PASS.
2. 3→1 merge: PASS.
3. One member body edited by one character: FAIL.
4. Member visibility widened, and separately narrowed: FAIL.
5. Member moved to `impl Other`: FAIL.
6. `impl<'a> X<'a>` vs `impl X`: FAIL.
7. Trait impl split: FAIL.
8. Member duplicated: FAIL.
9. Member dropped: FAIL.
10. Doc comment and attribute moving with their member: PASS.
11. Attribute dropped: FAIL.
12. Changed stray comment inside a block: FAIL.
13. Bodies containing `'{'`, `"}"`, `r#"{"#`, lifetimes and nested closures: PASS (tokenizer regression).

M2:

1. `#[cfg(test)] mod tests { … }` extracted to a file: PASS.
2. Attribute dropped: FAIL.
3. Body edited: FAIL.
4. Wrong path: FAIL.
5. `#[path]`: FAIL.

M3:

1. `pub(super)` insertion: PASS.
2. `pub(in crate::parent)` insertion: PASS.
3. `pub(crate)`: FAIL.
4. `pub`: FAIL.
5. `pub use` added: FAIL.
6. Body change: FAIL.
7. `mod x;` and `use super::*;` added: PASS.

### Acceptance

- `verify_move_only.py --self-test` passes, and the PR body shows old and new self-test counts.
- **Dry run, scratch branch only (not pushed):** apply the MOD-07 member split of `impl Parser` (§3) on `de083ee`. The default mode must PASS on the `move:` commit and `--wiring` must PASS on the `wire:` commit.
- **Negative dry run:** the same branch with one character changed in `primary` must FAIL, naming `primary`.
- **Equivalence:** `mod_bc_baseline.sh verify` PASS, records unchanged (no `src/` change).
- `make quick`, `make integrity`, fresh external review, push, PR. No merge.

**Stop if:** any existing self-test changes outcome, or the dry run needs any relaxation of body, visibility or residual checks.

## 3. MOD-07 after MOD-01c merges

**Placement.** `CompilerPipeline`, `ParseError`, the `Parser` struct and `impl Default for CompilerPipeline` stay in `src/parser.rs`. The four external uses of `parser::{CompilerPipeline, ParseError, Parser}` keep resolving unchanged, which satisfies the card's "re-exported". No `parser/error.rs`.

Suggested method placement. It is not binding, but put the final table in the PR body:

| File | Methods |
|---|---|
| `cursor.rs` | `new`, `with_pipeline`, `nested`, token access and layout (`matches`, `consume*`, `check`, `advance`, `is_at_end`, `peek`, `previous`, `span_between`, `previous_statement_end`, the `allows_*_line_terminator` pair) |
| `declarations.rs` | `parse`, `declaration_or_statement`, struct, enum, extern, use, hardware, function and test-function declarations |
| `statements.rs` | statement forms, `match`, `block`, `block_body`, assignment peeks, actor and service statements, `unsafe_block` |
| `type_syntax.rs` | `parse_type`, `type_parameter_list`, `consume_type_close` |
| `expressions.rs` | `expression` through `factor`, `parse_postfix`, `peek_channel_baru`, `typed_integer`, `float_literal`, `consume_integer_literal`, `primary` |

`primary` must stay unchanged; it is decomposed later in MOD-D1.

**Commits:**

1. `chore(mod-07): register parser split paths` — add `src/parser.rs` and `src/parser/{cursor,declarations,statements,expressions,type_syntax,tests}.rs` to `move_paths`.
2. `move(mod-07): split impl Parser members and extract tests` — default mode PASS (M1 + M2). Not compiling is allowed (`OD-MOD-BC-06-LEXER-01` Q3 conditions).
3. `wire(mod-07): module declarations, imports, pub(super)` — `--wiring` PASS. Must compile.
4. `fmt(mod-07): cargo fmt` — only if needed. It must equal `cargo fmt` run on commit 3; the reviewer reproduces it.
5. `test(mod-07): retarget NR-3 parser paths` — `PR19_FILES` and `scope_files` keep `src/parser.rs` and add the new files. The classification `file`/`line` changes follow `OD-MOD-BC-CLASSIFICATION-METADATA-01`; any `anchor.function` change means stop.
6. CODEOWNERS: add `/src/parser/` next to `/src/parser.rs`.

**No other commit types.** Every line that changes must sit in a commit verified by default mode or `--wiring`, or in commits 1, 4, 5 or 6. If anything else is needed: OWNER-QUESTION.

**Acceptance:**

- `verify` PASS with `records.jsonl` byte-identical (parse-error spans live there);
- ratchet unchanged;
- `parser_nesting_limit`, `lexer_parser_test`, `v2_dictionary_identity`, the NR-3 suites, `cpb3_api_freeze`, `architecture_fitness`, `diag_identity_freeze`, `cargo test --lib parser`;
- `src/parser.rs` 300 lines or fewer;
- `make quick`, `make integrity`, external review, push, PR, no merge;
- `size-exception` under D-MOD-2.

## 4. D-MOD-2 clarification (from MOD-07 onward)

A split PR qualifies for `size-exception` when:

- every `move:` commit passes the default mode;
- every `wire:` commit passes `--wiring`;
- a `fmt:` commit reproduces exactly from `cargo fmt`;
- all remaining changed lines are in `chore`, `test`, `docs` or CODEOWNERS commits and are listed in the PR body.

The same pattern applies to MOD-08b, MOD-09, MOD-10 and MOD-11 without a new owner question.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
