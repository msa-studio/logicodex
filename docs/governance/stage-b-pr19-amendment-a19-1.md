# Logicodex Stage B — Amendment A19-1 (rev 2): Language Rule NR-3 and NR-2 message classes (PR-19 / NR-2 M2)

**Date:** 2026-12-03
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `25b0fc7` (#168, PR-18 merged)
**Commit as:** `docs/governance/stage-b-pr19-amendment-a19-1.md` (first commit of `feat/stage-b-pr19-nr2-m2-20261203`). Rev 2 replaces rev 1 entirely.
**PR order:** unchanged. PR-19 keeps its purpose; PR-20 (M3) enforcement and PR-26b are adjusted.
**Status:** OWNER DECISION — adds standing rule NR-3, which consolidates NR-1 and NR-2; amends DG-2. Effective when committed or handed to the agent by the owner.

---

## 0. Standing rule NR-3 — English in code, Malay in dictionary and language templates

NR-3 applies to every PR from now on and replaces the separate wording of NR-1 and NR-2.

1. **Code is English only.** All identifiers (types, variants, fields, functions, parameters, variables, constants, modules, intrinsic names, diagnostic codes, runtime ID names, test names) and all message text that appears in source are English.
2. **Messages have one canonical English template.** Every user-facing message is defined once, in English, in the canonical catalog `dict/messages.json`, keyed by a stable English key, with named placeholders.
3. **Malay lives only in the dictionary and in language templates.**
   - Malay **keywords and identifier aliases**: `dict/core_map.json`, consumed by the lexer alias tables in `src/lexer.rs`.
   - Malay **message text**: the language template `dict/lang/ms.json`, which maps each catalog key to its Malay template.
   - Nowhere else: no Malay word in Rust source, tests' Rust code, HIR names or diagnostics built in code. (Test `.ldx` inputs may use Malay spellings to prove lexer normalisation.)
4. **Adding a language = adding data.** A new language is a new file `dict/lang/<code>.json`; no compiler change.
5. **Malay is mandatory for every user-facing message.** Each canonical key must have a Malay template in `dict/lang/ms.json`. `ms = en` copies are not allowed.
6. **Developer-only text stays English and is not translated** (class I below). It is always shown under a bilingual header.

---

## 1. Finding (verified at `25b0fc7`)

| Location | Count | Nature |
|---|---|---|
| `src/codegen.rs` | 70 `anyhow!`/`bail!` + 299 `.context()` | Almost all describe compiler invariants. About 12 are **reachable rejections**, e.g. "array literals are only supported as typed local initializers", "owned text (STR[N]) array elements are not lowered in Stage B", "Color constructor currently requires literal byte arguments", "global symbol / address-of / dereference expressions are not implemented yet" |
| `src/main.rs` | ~31 | User-facing CLI/tool errors, English only; `fn main() -> Result<()>` (`src/main.rs:221`) lets Rust print `Error: …` |
| `src/semantic/registry.rs` | 7 | FFI type-validation rejections (user-facing), English only |
| HIR / FFI / layout / parser / lexer | ~30 | Bilingual pairs in source (`ms` and `en` strings side by side) |
| `dict/messages.json` (after M1) | `{ "schema_version": 1, "messages": { key: { "ms", "en" } } }` | Malay and English stored together in one file |

---

## 2. Decisions

### 2.1 Catalog restructuring to NR-3 (done in PR-19)

| File | Content |
|---|---|
| `dict/messages.json` | Canonical catalog: `{ "schema_version": 2, "messages": { "<key>": { "en": "<English template>", "params": ["…"], "class": "U" \| "R" } } }` |
| `dict/lang/ms.json` | Malay language template: `{ "schema_version": 1, "language": "ms", "messages": { "<key>": "<Malay template>" } }` |

- PR-19 moves every existing `ms` string from `dict/messages.json` into `dict/lang/ms.json` **unchanged** (data move only). Output stays byte-identical for every already-migrated message.
- `src/messages.rs` embeds both files (`include_str!`) and renders `ms` and `en` from them. Validation: every canonical key has a Malay template; placeholder sets match in both; no extra keys in the language file; `ms != en` for every key.
- The renderer API stays the same for callers, so M1 call sites in `semantic_gate.rs` need no change.

### 2.2 Three message classes

| Class | Definition | Rule under NR-3 |
|---|---|---|
| **U — user diagnostic** | Anything a user can trigger with their own source, flags, manifest or files: compile diagnostics, CLI/tool errors, FFI rejections | English template in `dict/messages.json` + Malay template in `dict/lang/ms.json`; code passes only the key and named fields |
| **I — internal compiler error (ICE)** | Only possible if the compiler itself is wrong: invariant violations, impossible states, wrapped LLVM API failures | English developer detail may stay in source (`anyhow!`/`bail!`/`.context()`/`panic!`/`expect`). It is always printed under the bilingual catalog header `cli.internal_compiler_error` (English template + Malay template). Not translated |
| **R — reachable lowering rejection** | A codegen message reachable by a program that `semantic_gate` accepted | Temporary only. Gets a class-U catalog entry (English + Malay) and an entry in `docs/governance/stage-b-known-lowering-gaps.json`. Must be removed before Stage B closure (moved into `semantic_gate` as a real diagnostic or fixed in lowering) |

### 2.3 ICE rendering (no per-site edits)

- `main` becomes a thin wrapper (`fn main() -> ExitCode`). Any error that is not a catalog diagnostic prints:
  ```
  <Malay header from dict/lang/ms.json: cli.internal_compiler_error>
  <English header from dict/messages.json: cli.internal_compiler_error>
  detail (developer, English): <error chain>
  ```
  and exits with the existing compile-failure status (record it in the PR).
- The header says, in both languages, that this is a compiler defect and asks the user to report it with the detail line.
- The 299 `.context()` strings and the invariant `anyhow!`/`bail!` sites in `codegen.rs` are not edited.

### 2.4 Classification evidence

PR-19 commits `docs/governance/nr2-message-classification.json`: every message site in the PR-19 files with file:line, current text, class (U/I/R), catalog key (U/R) or `ice` (I), and gap ID for R. Rule: a `codegen.rs` site is **R** if any program that passes `logicodex check` can reach it; otherwise **I**. When unsure, write a probe program.

### 2.5 Malay templates for new class-U/R entries

- The agent drafts Malay templates (about 31 for `main.rs`, 7 for `registry.rs`, about 12 for R sites) in `dict/lang/ms.json`, reusing terminology already in the language template.
- Each new Malay template is listed in the PR body under `MALAY-REVIEW`, and tracked in a review list `dict/lang/ms.review.json` (keys pending owner review). The **owner** reviews the Malay in the PR; on approval the agent empties the review list. PR-19 does not merge while the review list is non-empty.
- No machine-translated text is presented as reviewed.

---

## 3. PR-19 scope (amended)

| File | Work |
|---|---|
| `docs/governance/stage-b-pr19-amendment-a19-1.md` | This document (rev 2) |
| `docs/governance/nr2-message-classification.json` | New (2.4) |
| `dict/messages.json` | Schema 2: English canonical templates only (+ `params`, `class`); new class-U/R keys; `cli.internal_compiler_error` |
| `dict/lang/ms.json` | New: all Malay templates (moved from M1 + new drafts) |
| `dict/lang/ms.review.json` | New: pending owner review keys (must be empty before merge) |
| `src/messages.rs` | Load both files; NR-3 validation; unchanged render API |
| `src/main.rs` | ICE wrapper; migrate ~31 user-facing sites to catalog keys |
| `src/semantic/registry.rs` | Migrate 7 FFI rejections to catalog keys |
| `src/hir.rs`, `src/parser.rs`, `src/lexer.rs` (incl. `LexError`), `src/ffi.rs`, `src/layout.rs` | Replace in-source bilingual pairs with catalog keys; English template → `dict/messages.json`, Malay → `dict/lang/ms.json`; byte-identical output |
| `src/codegen.rs` | Only R sites: catalog-backed class-U error, control flow unchanged |
| `docs/governance/stage-b-known-lowering-gaps.json` | Add every R site with gap ID and owning PR (PR-26b) |
| Tests | New `tests/nr3_language_catalog.rs`; existing tests unchanged except SR-1 mechanical |

**Tests required:**

1. Byte-identical output for every message migrated from a bilingual pair (M1 and PR-19 sets), including the span-recovery pins.
2. Catalog validation: missing Malay template, extra key in `ms.json`, placeholder mismatch, `ms == en`, unknown class — each fails.
3. A test-only third language file (fixture `dict/lang/xx.json` in a temp dir) renders without code change.
4. One test per class: U renders Malay + English; I renders bilingual header + English detail; R renders bilingual and its key appears in the gaps file.
5. NR-3 scan of the PR-19 files: no Malay words outside `src/lexer.rs` alias tables; no message prose passed to `Diagnostic` except via catalog keys.
6. Previously English-only user messages now print Malay + English: listed in the PR body under `OUTPUT-CHANGED` with before/after.

Size: expected > 1,000 changed lines (catalog data, classification file) → two reviews (AUD-1 §3.1).

---

## 4. Effects on other PRs (order unchanged)

| PR | Change |
|---|---|
| **PR-20 (M3)** | Migrates `semantic.rs`, `semantic/type_checker.rs`, `net/*`, `tier2/*` under NR-3; makes `Diagnostic` message fields private (constructed from catalog keys only); full NR-3 enforcement test: (a) no Malay in `src/` outside lexer alias tables; (b) every user-facing message comes from a catalog key; (c) English literals only at sites classified I in `nr2-message-classification.json`; (d) every R entry is in the gaps file; (e) every canonical key has a reviewed Malay template |
| **PR-21** | Structured fields and `--lang ms\|en\|both` read `dict/messages.json` and `dict/lang/*.json`; ICE keeps its detail line |
| **PR-22** | Freezes catalog keys (including `cli.internal_compiler_error`) and the `dict/lang/` file format |
| **PR-26b** | Removes all R gaps (move to `semantic_gate` diagnostics or implement lowering) |
| **PR-30** | Closure: no R entries; `ms.review.json` empty; NR-3 enforcement green |
| All later PRs | NR-3 applies: new messages are added as an English canonical template plus a Malay template, never as text in code |

---

## 5. Why not the other options

| Option | Problem |
|---|---|
| `ms = en` for internal errors | Fake bilingual data; violates NR-3 rule 5 |
| ~400 Malay templates for compiler internals | Large, unreviewable volume for messages a correct program never shows |
| Limit PR-19 to ~30 bilingual sites | Leaves English-only user messages; M3 enforcement cannot pass |
| Keep `ms` and `en` together in `dict/messages.json` | Works, but mixes languages in the canonical file; NR-3 keeps English canonical and every language as a separate template, so adding a language never edits the canonical catalog |
