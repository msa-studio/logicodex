# Owner decision — MOD-LV1: re-pin one corpus support file

**Decision ID:** `OD-MOD-BC-LV1-CORPUS-REPIN-01`
**Date:** 2026-12-17
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-LV1 corpus manifest drift from fixture README rename"
**Base checked:** `origin/main` = `ceb75f8f7b953e4c7720367370cf4c6f56cb0bc3`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-lv1-corpus-repin-20261217.md`, in the MOD-LV1 PR.

---

## 1. Decision

**Option 2, narrowest form: re-pin the manifest entry of this one file. No re-record.**

- Option 1 is rejected. After MOD-LV1, `compile_v130_pipeline` no longer exists. Keeping that name in `tests/fixtures/stage_b_integration/README.md` would leave a fixture document that points at a function that is gone — the kind of stale release name MOD-LV1 exists to remove.
- A full re-record is not needed and not authorised.

## 2. Why this is safe

Checked on `ceb75f8`:

- The README is a corpus entry with `category: "support"` (6,404 bytes, SHA-256 `6cc38faa…6077`). It is pinned by `corpus.json` but produces **no records**: no line of `records.jsonl` refers to it.
- So changing it can change `corpus.json` (and through it `env.json` → `corpus_manifest_sha256`, and `digest.json`), but cannot change `records.jsonl`. `records.jsonl` stays the proof of equivalence.

## 3. Procedure

Do this as its own commit, after the README edit commit, with a clean tree.

1. **Capture into a scratch directory** with the same harness path `verify` uses (`cargo test --test mod_bc_equivalence -- --ignored mod_bc_capture`, `MOD_BC_MODE=verify`, `MOD_BC_SOURCE_REV=d5e54ddc13197899c8f5d3f59571ba29d7f8ae48`, `MOD_BC_HARNESS_REV=1e84151c4c9471480dcd04a098cb0de6b2af7387`, `MOD_BC_OUTPUT=<scratch>/records.jsonl`), as for your direct capture. Run it **twice** into two scratch directories.
2. **Gate before touching the baseline.** Both scratch runs must give:
   - `records.jsonl` SHA-256 = `94fa1d0e377797dd6851c40abed87c00f8036b6aef0bc761c36a71987fa8d8b9` (byte-identical to the baseline);
   - identical `corpus.json` and `env.json` between the two runs.
   If not: stop.
3. **Check the manifest difference is exactly one entry.** Compare scratch `corpus.json` with `research/mod_bc/baseline/corpus.json` as JSON: the only difference allowed is the `bytes` and `sha256` of `tests/fixtures/stage_b_integration/README.md` (`6404`/`6cc38faa…6077` → the new values). Compare scratch `env.json` with the baseline: the only difference allowed is `corpus_manifest_sha256`. Anything else: stop.
4. **Write the baseline.** Copy the scratch `corpus.json` and `env.json` into `research/mod_bc/baseline/`. Regenerate `digest.json` with the `digest_json` function of `scripts/dev/mod_bc_baseline.sh`, unchanged. Do **not** touch `records.jsonl` or `perf.json`.
5. **Commit:** `chore(mod-bc): re-pin corpus support file after LV1 rename (OD-MOD-BC-LV1-CORPUS-REPIN-01)`. Only `corpus.json`, `env.json`, `digest.json` change.
6. **Verify:** `bash scripts/dev/mod_bc_baseline.sh verify` → PASS.

## 4. Evidence in the PR body

- Before/after SHA-256 of all five baseline members. Expected: `records.jsonl` and `perf.json` unchanged; `corpus.json`, `env.json`, `digest.json` changed.
- The JSON diff from step 3 (one corpus entry, one env field).
- Scratch `records.jsonl` hashes from both runs.
- `verify` PASS output.

Before this decision the baseline members were:

| File | SHA-256 |
|---|---|
| `corpus.json` | `84024fba83999e10dd13c3f71616b08a950995919d09c254d2dc1e58acb2a2c7` |
| `env.json` | `bd3c832541e5cdc6c6e71f9ae20b8ec1e79cbf468f912aabb23d76651c76b9d7` |
| `records.jsonl` | `94fa1d0e377797dd6851c40abed87c00f8036b6aef0bc761c36a71987fa8d8b9` |
| `perf.json` | `09cfbb0e6e04db22a6e531f6b7002281fd8f7c47871a556a38c921af41589b5f` |
| `digest.json` | `c504db7186af2db8fcc94a46fdd668df47345621c36bbdab697a8ff57f2ff655` |

## 5. Standing rule for the rest of MOD-BC

- A corpus file may be re-pinned this way only if it is `category: "support"`, no record refers to it, the edit is required by an owner-approved MOD-BC change, and the owner approves it in a decision like this one.
- Corpus files that produce records (`.ldx`, `.expected`, `.out`, `.toml` and other inputs the capture runs) are **never** changed in MOD-BC.
- MOD-LV2 will change `tests/fixtures/nr3_m2/render_pins.json` (retired catalog key). That re-pin belongs to the MOD-LV2 help-lane re-record already approved and is not covered by this decision.

## 6. Other corpus files with release names — leave them

These corpus files also contain release names. They are outside the hygiene scope (`examples/`) or already on the MOD-LV1 allow-list, and changing them would move the corpus:

- `examples/README.md`, `examples/poc/02-grammar/README.md`, `examples/poc/02-grammar/conformance.ldx`, `examples/poc/02-grammar/test_runner.sh`, `examples/poc/03-native/build.sh` — historical proof-of-concept material; do not edit in MOD-BC.
- `tests/fixtures/nr3_m2/render_pins.json` — allow-list row 5, removed in MOD-LV2.

## 7. Stop if

- Either scratch `records.jsonl` differs from `94fa1d0e…b9`.
- The manifest or env difference is larger than section 3 allows.
- `verify` does not PASS after step 5.

**Owner:** msa-studio — ACCEPT — 2026-12-17.
