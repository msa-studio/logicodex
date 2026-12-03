# Logicodex Stage B — Amendments A12-2 (PR-12) and A13-1 (PR-13), plus Standing Rule SR-3

**Date:** 2026-12-03
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `4c99c2dcbc8a593ecc70a388221a167cb7f0f4a4` (#161). PR-12 branch: A12-1 at `65464a0`, pin commit `76c6ca6`, WIP uncommitted. PR-13: implementation complete, not pushed.
**Commit as:** `docs/governance/stage-b-amendments-a12-2-a13-1.md` — on the PR-13 branch as its first commit (A13-1, SR-3) and on the PR-12 branch after rebase (A12-2).
**PR order:** unchanged. Only scopes change, and the merge order between the two open lanes is fixed in section 4.
**Status:** OWNER DECISION — effective when committed or handed to the agents by the owner.

---

## Part 1 — A13-1 and SR-3 (PR-13 unblock)

### 1.1 Finding

`tests/m13_soundness_sweep.rs:353` (from PR-06) asserts `alloca { i64, i64, i64 }` for `struct Mix { a: I8; b: U16; z: I64 }`, with the message *"F-REP-001 pin: expected the collapsed 24-byte lowering"*. This is a **defect pin**: it records the F-REP-001 defect so that its fix is visible. PR-13 exists to fix F-REP-001, so the pin must flip. Changing it is not mechanical under SR-1 (an assertion changes), so the agent was right to stop.

### 1.2 Standing rule SR-3 — defect-pin inversion

> A test assertion that pins a **known defect** (its assertion message or comment names the defect ID, e.g. `F-REP-001 pin`) may be inverted by the PR whose card fixes that defect ID. The inverted assertion must state the corrected behaviour, keep the same input program, and change its message to `<ID> fixed: …`. The PR body lists each inversion under `DEFECT-PIN-INVERTED` with file:line, old expectation and new expectation. No other assertion in that test may change.

### 1.3 A13-1 — apply SR-3 to PR-13

- PR-13 may change `tests/m13_soundness_sweep.rs` **only** at the F-REP-001 pin: expected IR becomes the corrected lowering (`alloca { i8, i16, i64 }`, or the exact form `LayoutEngine` and LLVM agree on; the test must also assert the struct size equals `LayoutEngine`'s 16 bytes already checked earlier in the same test).
- Message: `"F-REP-001 fixed: codegen field widths match LayoutEngine"`.
- Separate commit: `test: invert F-REP-001 defect pin (SR-3, A13-1)`.
- PR body:

```markdown
DEFECT-PIN-INVERTED (SR-3 / A13-1):
- tests/m13_soundness_sweep.rs:353 — old: alloca { i64, i64, i64 } — new: alloca { i8, i16, i64 }
```

### 1.4 `make quick` and PyYAML

Missing PyYAML is an environment gap, not a code failure. The agent installs it in its environment (`pip install pyyaml`, with `--break-system-packages` where required), re-runs `make quick`, and pastes the output. If CI already provides PyYAML, no repository change is made. If `make quick` needs PyYAML and nothing in the repository documents it, add one line to the existing developer setup documentation in a later docs PR (not PR-13).

### 1.5 PR-13 merge

With A13-1 committed, the full suite green and `make quick` / `make integrity` pasted, PR-13 is ready for the owner's merge instruction.

---

## Part 2 — A12-2 (PR-12 blockers)

### 2.1 Findings (verified at `4c99c2d`)

| # | Blocker | Verified fact |
|---|---|---|
| 1 | `Option<STR[8]>` runtime needs codegen | Owned text is stored in dedicated entry-block storage `{ i32 len, [N x i8] }` and a text **value is the storage address** held in an i64 slot (`src/codegen.rs:2885-2905`). `hir_type_to_llvm` has no `OwnedText` arm: a `STR[N]` **struct field** falls to `_ => i64` (`src/codegen.rs:2611-2626`), i.e. the field stores an address, not the bytes. Text array elements are rejected explicitly (`:2615`) |
| 2 | Same gap affects user structs | `struct Person { name: STR[8]; age: I64 }` is checked as Affine (#150 tests at `tests/m13_owned_text.rs:416`), but no test runs such a program natively. If a function returns a struct whose text field holds the address of the callee's entry-block storage, the caller reads a **dangling address**. This is a suspected use-after-free in generated code (**F-TXT-001**, unverified) |
| 3 | `match_temp` flag needs HIR structure changes | Adding a field to HIR locals forces changes in consumers outside scope |
| 4 | `Option<Option<I64>>` | The lexer emits `>>` as `TokenKind::ShiftR` (`src/lexer.rs:886`); `parse_type` does not split it in type-argument position |
| 5 | `IoError` variant matching | Needs confirmation in lowering |

### 2.2 Decision A12-2.1 — verify F-TXT-001 first

Before any other PR-12 code change, the agent adds a **pin test** (new file `tests/f_txt_001_aggregate_text.rs`) at the current baseline:

1. A function builds `Person("ab", 3)` locally and returns it; the caller calls a second function that writes a different text into its own local, then reads `text_len(p.name)` and the bytes of `p.name`.
2. A struct with a text field is assigned (`let q: Person = make();`) and passed by `let` to another function that reads the text.

Expected correct result: original contents and length. Record the observed result.

- **If wrong or crashing:** F-TXT-001 is confirmed as a soundness defect; the test asserts the correct behaviour and is the acceptance test for A12-2.2. Until A12-2.2 merges, MEM-B cannot claim use-after-free = S.
- **If correct:** keep the test as a regression guard and continue.

### 2.3 Decision A12-2.2 — authorize bounded codegen: inline owned text in aggregates

`STR[N]` inside an aggregate is stored **inline** (its bytes live inside the aggregate), matching `LayoutEngine`, which already lays out `STR[N]` inline as `{U32 len, bytes[N]}` (`src/layout.rs:165`).

Authorized changes in `src/codegen.rs` only:

| Area | Change |
|---|---|
| `hir_type_to_llvm` | `OwnedText { capacity }` → `text_struct_type(capacity)` (inline `{ i32, [N x i8] }`) when used as an aggregate field or enum-instance payload |
| Aggregate construction (struct literal, enum-instance construction) | Copy text contents into the inline field with the existing explicit IR copy loop (never `llvm.memcpy`) |
| Field read of a text field | Produces the address of the inline field (GEP) as the text value, consistent with the existing "text value = storage address" model |
| Field write / whole-aggregate assignment / by-value argument / return | Aggregate copies include the inline text bytes; no address of callee storage escapes |
| `match` payload extraction from an enum instance | Moves the inline payload into the binding's own text storage |

Not authorized: text array elements (stay rejected; see FUT-29), `llvm.memcpy`, heap allocation, changes to the text value model for plain locals, `src/types.rs` changes. `src/layout.rs` may change only if a test shows its inline text layout disagrees with codegen.

Required tests (in `tests/f_txt_001_aggregate_text.rs` and `tests/generic_option_result.rs`):

- The two F-TXT-001 cases above return the correct contents.
- `LayoutEngine` size of `Person` equals the LLVM allocation size on the hosted target.
- `Option<STR[8]>`: construct, return across a call boundary, `match`, read the payload: correct contents.
- Freestanding object: `nm -u` shows no new undefined symbol (no `memcpy`).

**Why.** The gap is not specific to `Option`: any struct holding text is affected. Fixing it at the aggregate level makes user structs and generic instances correct together, inside one bounded set of functions in one file.

### 2.4 Decision A12-2.3 — `match_temp` via the reserved prefix, not a HIR field

- The monomorphizer names generated match temporaries `__ldx_match_<n>` instead of `__match<n>` (`src/hir.rs:3632`).
- `semantic_gate` recognises the `__ldx_match_` prefix as the compiler-generated temporary of A12-1.2 (one whole-value payload move allowed). No HIR structure changes.
- `src/hir.rs` extends the existing reserved-prefix rejection (`src/hir.rs:1391-1400`, currently functions only) to **local bindings, parameters and match bindings**: user-written names starting with `__ldx_` are rejected with the existing reserved-prefix diagnostic. This also removes the current risk of a user local named `__match0` colliding with a generated temporary.

Test: a user `let __ldx_match_0: I64 = 1;` is rejected; the A12-1 match tests pass using the new temporary names.

### 2.5 Decision A12-2.4 — split `>>` in type-argument position

`src/parser.rs` may change `parse_type` so that, while parsing generic type arguments, a `ShiftR` token closes two levels (treated as two `>`). No lexer change; `>>` remains a shift operator in expressions.

Tests: `Option<Option<I64>>`, `Result<Option<STR[8]>, IoError>`, and an expression `a >> 1` in the same program all parse and type-check.

### 2.6 Decision A12-2.5 — `IoError` variant matching

Within existing PR-12 scope (`src/hir.rs`, `src/semantic_gate.rs`): `IoError` is a built-in non-generic enum and must lower and match exactly like a user enum (i64 tag). Every variant is tested (A12-1 test 9). If codegen changes are needed beyond A12-2.2, stop and report.

### 2.7 Updated PR-12 file scope (A12-1 + A12-2)

| File | Allowed by |
|---|---|
| Governance/RFC docs listed in A12-1 + this document | A12-1, A12-2 |
| `src/hir.rs` | A12-1; A12-2.3; A12-2.5 |
| `src/semantic_gate.rs` | A12-1; A12-2.3 |
| `src/parser.rs` | A12-2.4 (type-argument `>>` split only) |
| `src/codegen.rs` | A12-2.2 (listed areas only) |
| `src/layout.rs` | A12-2.2, only if a test shows disagreement |
| `src/span.rs`, `dict/messages.json` | A12-1 |
| `lib/core/option.std.toml`, `lib/core/result.std.toml` | A12-1 |
| `tests/generic_option_result.rs`, `tests/f_txt_001_aggregate_text.rs` (new) | A12-1, A12-2 |
| Existing tests | SR-1 mechanical, SR-3 defect pins only |

### 2.8 Required-test changes to A12-1

- Test 12 (`Option<Option<I64>>`) stays required (enabled by A12-2.4).
- Add: F-TXT-001 tests (2.2), aggregate text tests (2.3), reserved-prefix tests (2.4), `>>` split tests (2.5).
- All other A12-1 tests unchanged. No test is downgraded to check-level only.

### 2.9 Stop conditions added

1. Inline text in aggregates needs `llvm.memcpy`, an allocator, or a change to the plain-local text model.
2. A change in `src/types.rs`, or in `src/layout.rs` without a failing agreement test.
3. Text array elements become necessary.
4. The `>>` split changes expression parsing.

---

## Part 3 — Effects on other planned PRs (order unchanged)

| PR | Change |
|---|---|
| PR-16 (`core.array` Stage 1) | Text array elements remain rejected (fail closed). PR-16 adds a test pinning that rejection |
| PR-19 (NR-2 M2) | Include any messages added in `codegen.rs`/`parser.rs` by A12-2 |
| PR-26 (P0 type-checking evidence) | Rows for nested generic types and reserved-prefix rejection |
| PR-27 (native evidence) | Measure metadata/size for structs and `Option` instances containing `STR[N]` (inline) |
| PR-29 (MEM-B closure) | Predicate 8.1.4: F-TXT-001 test must pass before use-after-free can be recorded as S |

### Future register additions

| ID | Item | Trigger | Target |
|---|---|---|---|
| FUT-29 | Arrays of `STR[N]` (inline elements) | Library or exit-proof need | C (or a later Stage B PR by amendment) |
| FUT-30 | Replace the "text value = storage address" model for plain locals with a uniform inline value model | Codegen cleanup or ABI work | C |

---

## Part 4 — Merge order between PR-12 and PR-13

Both now touch `src/codegen.rs` (PR-13 widths in `hir_type_to_llvm`; PR-12 the `OwnedText` arm and aggregate paths). The master-plan rule applies to **open** PRs; PR-12 is not open yet.

1. **PR-13 merges first** (complete; awaiting owner instruction after A13-1).
2. **PR-12 rebases onto PR-13** before continuing A12-2.2, so the `OwnedText` arm is added to the width-correct `hir_type_to_llvm`.
3. PR-12 re-runs the F-TXT-001 pin after the rebase (PR-13 changes field widths in the same structs).

---

## Part 5 — Coordinator checklist

- [ ] Commit this document (PR-13 branch first commit; PR-12 branch after rebase).
- [ ] PR-13: SR-3 inversion commit; full suite; `make quick` with PyYAML; `make integrity`; PR body with `DEFECT-PIN-INVERTED`; owner merge instruction.
- [ ] PR-12: rebase on merged PR-13; F-TXT-001 pin first; then A12-2.2 → A12-2.5; full validation; PR body lists `Entry gate: PR-11 merged; A12-1, A12-2 committed — MET`.
- [ ] Before PR-12 merges: record that the `Policy Summary` failure on `4c99c2d` is caused only by the size policy (link the check output).
