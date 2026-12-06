# Logicodex Stage B — PR-25 Owner Amendment (A25-4): native library units use `--object-only`

**Date:** 2026-12-06
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-pr25-amendment-a25-4.md`.
**Responds to:** `pr25-technical-stop-a25-3-native-linker.md`
**Amends:** A25-3 §2 (LIBRARY-UNIT row) and §3
**Verified base:** `origin/main = 50f31f6` (static reading)

---

## 1. Corrections to the stop report

1. **The failure is catalogued.** `Error: penaut \`cc\` gagal … / linker \`cc\` failed …` is the bilingual rendering of `cli.linker_failed` (class U, `main.rs` `link_executable`). The `undefined reference to 'main'` lines are linker stderr passed through. The report's "no catalog key" comes from searching for the raw `ld` text.
2. **It is still not permitted.** `cli.linker_failed` is generic. Accepting it would hide real link failures, so the A25-3 stop was correct.
3. **Root cause.** Native `compile` **always links** unless `--object-only` is given, including with `--emit-ir` (`main.rs` ≈ 510–540). Freestanding returns after writing the object, and wasm emits a module, so neither links. "Freestanding and wasm succeed" is **not** a native-only defect: those targets never perform the step that fails. OBS-ENTRY-1 is restated accordingly.

## 2. Classification of the eight units: all are LIBRARY-UNIT

No unit lowers to a `main`:

| Unit | Reason |
|---|---|
| `fuzz/regressions/parser/f-fuzz-001.ldx` | 0-byte file (empty unit) |
| `examples/poc/03-native/hello_native.ldx` | defines `FUNGSI utama()` only; nothing maps `utama` to the entry point (see F-ENTRY-002) |
| 5 × `tests/fixtures/stdlib_contract*/**.ldx` | `public function` declarations only (verifier module inputs) |
| `tests/fixtures/b_q1_findings/native_no_main.ldx` | the reproducer itself |

## 3. Decision: no `src/**` change in PR-25

The A25-3 LIBRARY-UNIT row is replaced by:

| Class | Required result |
|---|---|
| **LIBRARY-UNIT** | **native:** `compile --target native --emit-ir --object-only u` **succeeds**. **freestanding / wasm:** `compile --target t --emit-ir u` succeeds (unchanged; these targets already produce objects) |

An object is the correct artifact for a library unit. Linking an executable needs an entry point, and a library unit has none by definition. This is the operation a user performs on a library, not an exemption.

The A25-3 permitted-failure const now contains **only** `cli.compile_test_only_file` and `cli.actor_runtime_unavailable` (as the trigger for the actor re-run). `cli.linker_failed` is **never** permitted. The "no-entry key" slot from A25-3 §3 is removed.

PROGRAM units still use the full native `compile --emit-ir`, which links. Native B-Q1 therefore still exercises linking for every program.

Delete `tests/fixtures/b_q1_findings/native_no_main.ldx` from PR-25; F-ENTRY-001 is tracked below.

## 4. Findings recorded, not fixed in PR-25

**F-ENTRY-001 — native executable compile of a unit without `main` fails at the linker, with raw `ld` text.**

- Owner: **PR-28** (card addition). Add a class-U precondition **before** `link_executable`: when the native target is not `--object-only` and `lowered_defines_main` is false, emit a new key `cli.compile_no_entry_point` (English and Malay templates settled in PR-28's clarification). `--object-only` is unaffected.
- Test: the 8 units above compile natively without `--object-only` and get the new key; the linker is not invoked.

**F-ENTRY-002 — Malay entry point `utama`.**

- `hello_native.ldx` and its README say `FUNGSI utama()` is the program entry. The compiler has no such mapping, so the example produces no executable, and its documented `ld` instructions fail.
- **Owner decision needed (before PR-28):**
  - **(a) recommended:** Stage B keeps `main` as the only entry name. Rewrite the example and README in PR-28 to use Malay top-level statements, which synthesize the entry. Record a bilingual entry alias (`utama`) as FUT for Stage C as a language decision.
  - **(b)** add `utama` as an entry alias in Stage B. That is a new language feature, which needs its own amendment (dictionary, HIR, `lowered_defines_main`, `test` rules, duplicate `main`/`utama` rule).

**OBS-ENTRY-1 (restated).** Native `compile` links unless `--object-only`; freestanding and wasm emit objects or modules and never link. Document this in DOC-1.

## 5. Scope

No change to A25-1/A25-2 file scope. The only `src/**` change in PR-25 is still the A25-2 `Unknown` arm in `codegen.rs`.
