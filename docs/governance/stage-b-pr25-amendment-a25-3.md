# Logicodex Stage B — PR-25 Owner Amendment (A25-3): B-Q1 program-unit predicate

**Date:** 2026-12-06
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-pr25-amendment-a25-3.md`.
**Responds to:** `pr25-technical-clarification-a25-1-followup.md` (the native no-`main` stop)
**Amends:** A25-1 Q25-3 / Q25-6 / Q25-7 (B-Q1 predicate only)
**Verified base:** `origin/main = 50f31f6` (static reading)

---

## 1. Finding assessment

The seven units come from the corpus sources A25-1 told the agent to walk: `tests/fixtures/**` stdlib-contract inputs such as `stdlib_contracts/negative/*.ldx` and `stdlib_contract_negatives/*.ldx`. They are **library module units**: only `public function` declarations, no top-level statements, no `main`, paired with a `.std.toml` contract. `check` accepting a library module is correct, because a library can be checked. They are not programs.

The CLI already separates "not a program" cases by design:

- `cli.compile_test_only_file` (class U, `main.rs:859`): a file with tests and no `main`;
- `cli.actor_runtime_unavailable` (class U): `compile` rejects programs that use actors or channels unless the profile is `actor`, and `check` deliberately does not, as the comment in `main.rs` says. `tests/fixtures/nr3_m2/chan_cross.ldx` is in the corpus and will hit this.

So the stop was correct, because A25-1 had no rule for these units. But the remedy is a **precise predicate**, not a compiler fix. Whether the native failure is clean is still unverified (§3).

## 2. Option 3: bounded resolution

Options 1 and 2 are not taken as worded. B-Q1 is restated:

**B-Q1 (A25-3):** for every corpus unit `u` and target `t`, if `check --target t u` accepts `u`, then **exactly one** of the following holds:

| Class | Predicate (computed by the test) | Required result |
|---|---|---|
| **PROGRAM** | After lowering, the unit defines `main` (user-written or synthesized from top-level statements); this is the CLI's own `lowered_defines_main` | `compile --target t --emit-ir u` succeeds |
| **ACTOR-PROGRAM** | PROGRAM, and `compile` fails with `cli.actor_runtime_unavailable` | `compile --target t --profile actor --emit-ir u` **succeeds**. If the actor profile is not valid for `t`, the result must be a catalogued class-U profile/target rejection, recorded per unit |
| **TEST-FILE** | Has test functions and no `main` | `compile` fails with exactly `cli.compile_test_only_file`, **and** `logicodex test --target t u` passes or reports test failures; it must not fail to compile |
| **LIBRARY-UNIT** | No `main`, no top-level statements, no tests | `compile --target t --emit-ir u` either **succeeds**, or fails with exactly one catalogued **class-U** "no entry point / not a program" key |

**Rules:**

1. The class comes from the unit's lowered content, never from its path or file name. No allowlist of files.
2. The set of permitted failure keys is a closed `const` in the test: `cli.compile_test_only_file`, `cli.actor_runtime_unavailable` (only as the trigger for the actor re-run), and the no-entry key from §3, **if** that key exists. Any other failure is a B-Q1 mismatch: an ICE, an LLVM or linker message, a class-I or class-R key, or an uncatalogued text.
3. Match keys structurally, by catalog key or `code:` line, as the existing CLI tests do. No English or Malay prose matching.
4. Print the per-class counts for each source and target, and record them in the PR body. Non-vacuity: PROGRAM must have accepted units on every target in sources 1, 4 and 5 (as in A25-1).
5. The gaps file stays empty. There is still no defect pin and no exception list; this is a classification, not an exemption.

## 3. Required check before resuming

Run `compile --target native --emit-ir` on each of the seven LIBRARY-UNIT items and record the exact failure:

- **A catalogued class-U key whose meaning is "no entry point / not a program":** add it to the §2 const set, delete `tests/fixtures/b_q1_findings/native_no_main.ldx` (it is not a finding), and continue.
- **Anything else** (ICE, LLVM, link-stage text, uncatalogued error, or a class-I/R key): this **is** a real finding. A library unit then gets an unclean native failure while freestanding and wasm succeed. Keep the reproducer, stop PR-25, and report. The fix would be a clean class-U precondition in `src/main.rs`, which needs a separate owner amendment. PR-25 does not fix it.

Either way, the inconsistency (freestanding and wasm `--emit-ir` succeed for a library unit, native does not) is recorded in the PR body as observation **OBS-ENTRY-1**, for DOC-1/PR-30 documentation. No behaviour change in PR-25.

## 4. Scope

There is **no new file scope**. The test-file changes are already inside A25-1 `tests/**`. If any `src/**` change is required, stop (§3).
