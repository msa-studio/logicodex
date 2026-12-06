# Logicodex Stage B — PR-26b-2b Owner Decision (A26b2-3)

**Date:** 2026-12-06
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION, in force once committed. Commit it as `docs/governance/stage-b-pr26b2-amendment-a26b2-3.md`, as the first commit on `feat/stage-b-pr26b2b-verifier-20261206`.
**Responds to:** `pr26b2b-owner-clarification-20261206.md` (Q26B2B-1 … Q26B2B-6)
**Verified base:** `origin/main = 21be8319e0cb3e903404d1e77687e41cc470af51` (re-fetched).
**Verification method:** static only. This review host has an older LLVM than the crate needs (`llvm23-1`), so nothing was built or run here. Runtime facts below come from the agent's probes.

---

## Q26B2B-1 — NU-3 anomaly: **record as a DEFECT, not as a residual. Open a separate fix PR.**

**Confirmed in source.** `semantic_gate.rs:620` (`value_type_against`) raises `implicit_integer_conversion` only when `is_explicit_integer_typed(value)` holds. That predicate (`:650`) is true only for a `TypedInteger` literal or a `Cast`. `check_integer_literal_fits` (`:2386`) runs only for `TypedInteger`. As a result:

- an integer **variable** or call result of one width flows into another width without a diagnostic;
- an **unsuffixed** literal is never range-checked (`let a: I8 = 300`).

**This contradicts frozen decisions.** NU-2 says "out-of-range literal → compile error". NU-3 says "No implicit numeric conversions anywhere". No governance record narrows either rule (searched `docs/**`). The only description of the predicate is the code comment "new numeric surface". `let a: I8 = 300` is accepted and then lowered to some value that is not 300, which is a silent wrong value.

**Decision:**

1. PR-26b-2b makes **no source change**. The agent is right that a fix would newly reject programs that are accepted today.
2. P0 must **not** describe this behaviour as acceptable. The agent's proposed wording "ACCEPT today; tracked residual" is not authorized. Instead, add rows with status `DEFECT`:
   - `P0-NUM-D1`: an `I32` variable passed or assigned where `I64` is expected;
   - `P0-NUM-D2`: an `I64` variable passed or assigned where `I32` is expected;
   - `P0-NUM-D3`: an unsuffixed out-of-range literal (`I8 = 300`, `U8 = 256`).

   Each row's test is a defect pin under SR-3: it asserts today's acceptance and carries a `DEFECT-PIN` marker naming `NU-3-D1`, so that the fix PR inverts it.
3. The authorized negative NUM rows stay as proposed: `5u8` → `I64` gives `implicit_integer_conversion`, and `256u8` gives `LiteralOutOfRange`.
4. **The fix is a Stage B closure blocker.** Stage B cannot close while P0 has `DEFECT` rows. A separate amendment and PR (proposed: **PR-26b-3, "NU-2/NU-3 enforcement"**) must come before PR-25's B-Q1 corpus freeze. Its card must first settle one open interpretation: does an unsuffixed literal take its type from the context (with a range check), or is it strictly `I64`? Strict `I64` would reject `let a: U8 = 200`, which even `tests/f_bool_001_boundaries.rs` uses. A corpus impact survey of `lib/**`, `examples/**` and `tests/**` is needed before that decision. Do not start PR-26b-3 until it has its own amendment.
5. The PR-26b-2b body must list `NU-3-D1` under "workaround/defect IDs and owning PRs", with owner `PR-26b-3`.

## Q26B2B-2 — Negative-fixture location: **recommended option accepted**

Add a Rust integration test under `tests/` that runs `python3 tools/verify_stdlib_contracts.py` against new negative fixtures under `tests/fixtures/stdlib_contract_negatives/` (or the existing fixture directory, if the current runner does not glob it). Leave `tools/test_stdlib_contract_negatives.py` unchanged.

Conditions:

- Each fixture asserts the verifier's exit status **and** the exact validation-error line given in Q26B2-13.
- The test must fail, not skip, when `python3` is missing on CI Linux. A skip is allowed only on non-Linux hosts.
- Confirm that the existing runner does not pick up the new fixtures. If it does, its result must still be green.

## Q26B2B-3 — Amendment headers: **leave A26b2-1 and A26b2-2 unchanged; this record states their status**

A26b2-1 and A26b2-2 are in force. The owner supplied both, and they were committed and merged in PR #177, which is the owner's signature. The "DRAFT FOR OWNER SIGNATURE" header records how they were drafted; it does not mean they lack authority. Do not edit them. The PR body cites this paragraph.

From now on, an owner amendment is committed with the status line "OWNER DECISION — in force", as this one is.

## Q26B2B-4 — Stale path documentation: **a bounded factual correction is authorized (the recommended option is not enough)**

Adding only the security note would leave each file contradicting itself:

- `lib/std/path.ldx:3–11` says "no normalization", "no absolute/relative path semantics" and "Rich path parsing must wait", yet the same file exports `path_normalize` (`:144`), `path_is_absolute`, basename, dirname and extension;
- `docs/architecture/std-path-foundation.md` "Implemented API" lists only the four Stage 1 emptiness helpers, and its "Non-claims" list rules out normalization, basename/dirname/extension, separator inspection and absolute/relative semantics, all of which exist.

The new AUD2-05 note discusses `path_normalize`, so placing it beside "no normalization" would make the file internally false.

**Authorized, and nothing more:**

1. `lib/std/path.ldx`: replace header lines 3–11 with a factual summary of the Stage B surface. The exported functions are exactly those in `lib/std/path.std.toml`. Add the AUD2-05 note after the summary. Change no code lines.
2. `docs/architecture/std-path-foundation.md`:
   - add a "Stage B API" subsection that lists the exports and signatures in `path.std.toml` (Stage 1 helpers remain listed);
   - remove from "Non-claims" only the five items that are now implemented (normalization, separator inspection, basename/dirname/extension, absolute/relative semantics);
   - keep "filesystem access", "path existence checks", "current working directory access", "platform-specific path rules" and "security boundary checks for file IO";
   - add the AUD2-05 section;
   - leave the status line and all other prose unchanged.
3. The PR body lists each corrected line and names this paragraph as its authority.

## Q26B2B-5 — `TextCapacityInvalid` span: **accepted**

The unknown span comes from the type scan in `check_owned_text_declarations` (`semantic_gate.rs`, `Span::unknown()`). It is pre-existing, and the A26b2-1 real-span rule covers new keys only. P0-STR rows assert the code and catalog key, which matches the Q26B2-16 row contract. No span repair in PR-26b-2b.

Two disclosures are required:

- The P0 document marks those rows "span: unknown (pre-existing)".
- If `diag_span_coverage` does not already list this case as a named residual, the PR body says so. Do not add it to `BASELINE_MISSES` in this PR.

## Q26B2B-6 — U64 matrix value: **recommended option rejected; test the high bit with the existing harness**

The harness deliberately sets the high bit for every other unsigned type: `U8 = 200` and `U16 = 60000`. Those cells are how a sign- or zero-extension error at a boundary would be caught. A U64 value below `i64::MAX` leaves that bit clear, so marking it `COVERED` would claim evidence it does not give.

The cast does not need a harness redesign. NU-3 defines integer→integer casts as two's-complement wrap, so the harness's `as I64` comparison still works with an expected value of `-1`:

- U64 `Ty` entry: `lit = "18446744073709551615u64"` (suffixed, so it is valid in every position and does not depend on the NU-3 anomaly). The expected value in the comparison, after `as I64`, is `-1`.
- If a column's comparison template cannot express `-1`, add a per-type `expected_i64` field to `Ty`. That is a data-only harness change and is authorized.
- If any U64 cell then fails, it is a **real boundary defect**. Stop and report it. Do not fall back to a smaller value, and do not mark the cell `NOT_COVERED`.
- `I64`: use a value whose high bit is set, through the harness's existing negative-value support. `-7` is enough.

---

## File scope delta (PR-26b-2b)

Added to the A26b2-1 allowed list for this PR only:

- `lib/std/path.ldx` header comment lines, as in Q26B2B-4 (code lines stay unchanged);
- `docs/architecture/std-path-foundation.md` "Implemented API" and "Non-claims" sections, as in Q26B2B-4;
- `docs/governance/stage-b-pr26b2-amendment-a26b2-3.md`.

Still protected: all of `src/**`, `tools/test_stdlib_contract_negatives.py`, and the A26b2-1 and A26b2-2 files.

## Stop conditions (in addition to A26b2-1)

1. A U64 high-bit cell fails, as described in Q26B2B-6.
2. Any defect-pin row in Q26B2B-1 turns out to be rejected already. That would mean the probe was wrong, so report it.
3. The Q26B2B-4 correction would need a change to any code line or to a `path.std.toml` signature.
