# Owner decision — MOD-02b: meaning of "the library gains no clap dependency"

**Decision ID:** `OD-MOD-BC-02B-CLAP-01`
**Date:** 2026-12-17
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-02b owner question — meaning of 'library gains no clap dependency'"
**Base checked:** `origin/main` = `32eae370e4f06d2c075a11eebcc19345e0fd7d4a` (MOD-02a, PR #202)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-02b-clap-20261217.md`, in the MOD-02b PR.

---

## 1. Decision

**"Option A accepted — source/module isolation only."**

The work order sentence means: `src/cli/` is declared only from `src/main.rs`, so no library module uses clap. It does not ask for a Cargo restructure. Option B is out of MOD-BC scope: it would need a second package or a feature split, and work order rule 5 forbids new crates and feature flags for modularity.

`Cargo.toml` does not change in MOD-BC. Checked on `32eae37`: the only source file that uses clap is `src/main.rs`; the package has one `[lib]` and one `[[bin]]` target.

## 2. What MOD-02b must prove

1. No file reachable from `src/lib.rs` contains `clap` (imports, paths, derives or attributes). Only `src/main.rs` and `src/cli/**` may.
2. `src/cli/` is declared by `mod cli;` in `src/main.rs` and nowhere else; `src/lib.rs` does not declare it.
3. No public item of `driver` (function signature, struct field, enum variant, trait) names a clap type.
4. `Cargo.toml` and `Cargo.lock` are unchanged.

## 3. Keep it enforced

Add one test to `tests/architecture_fitness.rs`, in its own commit, so this stays true through MOD-03 to MOD-14:

- `library_sources_do_not_use_clap`: walk `src/` for `*.rs`, skip `src/main.rs` and `src/cli/`, and fail if any file contains the token `clap`. Also fail if `src/lib.rs` declares a module named `cli`.

This adds a test; it does not change an existing assertion. `tests/architecture_fitness.rs` is not in `research/mod_bc/harness-lock.json`, so no lock update is needed. If adding it changes any `verify` record, stop.

## 4. Evidence in the PR body

- `grep -rn clap src/ --include=*.rs` output, showing only `src/main.rs` and `src/cli/**`.
- `git diff origin/main -- Cargo.toml Cargo.lock` is empty.
- The new test passing, and a scratch check that it fails when `use clap::Parser;` is added to `src/driver.rs` (scratch only, not committed).

Everything else in the MOD-02b card stands: move commits first, one edit commit for the `driver` API and the `SemanticContext` constructor, `main.rs` 50 lines or fewer, `verify` PASS with all help outputs byte-identical, classification metadata under `OD-MOD-BC-CLASSIFICATION-METADATA-01`, and the `gate_check` forward note of the owner response (make the harness call the `driver` check function under rule 2.3 of `OD-MOD-BC-MOD-01B-01`, `records.jsonl` byte-identical). If the `gate_proof` field must change to describe the new call path (for example `check-arm>driver::…`), that is the only record change allowed, checked exactly as in `OD-MOD-BC-LV1-FINAL-GATES-01` section 2.1: the same 92 `gate_check` records, only `gate_proof`, one new value, every other lane and field byte-identical; then re-pin `records.jsonl` and `digest.json` in their own commit.

**Owner:** msa-studio — ACCEPT — 2026-12-17.
