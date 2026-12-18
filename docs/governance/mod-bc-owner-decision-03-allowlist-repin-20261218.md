# Owner decision — MOD-03: re-pin the NR-3 allowlist corpus entry

**Decision ID:** `OD-MOD-BC-03-ALLOWLIST-REPIN-01`
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "Owner clarification — MOD-03 baseline corpus conflict"
**Base checked:** `origin/main` = `0b80e47ec9b320683efbea443683790dfb4840e0`
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-03-allowlist-repin-20261218.md`, in the MOD-03 PR.

---

## 1. Cause

`OD-MOD-BC-03-QUARANTINE-01` section 8 said none of the MOD-03 files is a corpus input. That was checked for the moved `src/net/` and `src/os/` files only. `tests/fixtures/nr3_allowlist.txt`, which section 3 step 4 told you to edit, **is** a corpus input. The stop was correct; the owner decision was wrong on that point.

Checked on `0b80e47`: of every file MOD-03 changes, only `tests/fixtures/nr3_allowlist.txt` is in `corpus.json`. It is `category: "support"` (1,215 bytes, SHA-256 `5198dcd0…3e1d`), and **no line of `records.jsonl` refers to it**. So the edit can change the manifest but not the records.

## 2. Decision — Option C

The re-pin is approved, but **not** through `mod_bc_baseline.sh record`. `cmd_record` re-measures performance and rewrites `perf.json`, and writes `harness_revision = HEAD` into `env.json`. Both would change more than the manifest, so Option A as written cannot keep `perf.json` byte-identical.

Use the existing bounded procedure of `OD-MOD-BC-LV1-CORPUS-REPIN-01` section 3, unchanged except for the file name:

1. Clean tree at the MOD-03 candidate. Capture **twice** into two scratch directories with the same harness path `verify` uses (as in your clean reproduction).
2. **Gate before touching the baseline:**
   - both scratch `records.jsonl` byte-identical to the committed baseline `records.jsonl` (on `0b80e47`: SHA-256 `bac710e613afabc793bdf39bc4926b9b5f2907511bc226e2f31c4b72cd332e78`);
   - the two scratch runs identical to each other;
   - scratch `corpus.json` vs baseline, compared as JSON: the **only** difference is the `tests/fixtures/nr3_allowlist.txt` entry, `1215` / `5198dcd0003b8916895a2febb6d427b57206bc802e2ed39b7f4a04cd5c6b3e1d` → `1168` / `642aa43e52c00612c8f11f067a2288dbc9d391744bfbc77ff5dcf0085c2fc261`;
   - scratch `env.json` vs baseline: the **only** difference is `corpus_manifest_sha256`.
   Anything else: stop.
3. Copy the scratch `corpus.json` and `env.json` into `research/mod_bc/baseline/`. Regenerate `digest.json` with the unchanged `digest_json` function from `scripts/dev/mod_bc_baseline.sh`. Do not touch `records.jsonl` or `perf.json`.
4. Commit on its own: `chore(mod-03): re-pin NR-3 allowlist corpus entry (OD-MOD-BC-03-ALLOWLIST-REPIN-01)`. Only `corpus.json`, `env.json` and `digest.json` change.
5. `bash scripts/dev/mod_bc_baseline.sh verify` → PASS, records byte-identical, twice.

## 3. Evidence in the PR body

- Before and after SHA-256 of the five members. Base values on `0b80e47`: `corpus.json` `9ac97ace…dc77`, `env.json` `e235466e…b271`, `records.jsonl` `bac710e6…2e78`, `perf.json` `09cfbb0e…589b5f`, `digest.json` `836c62ee…5670`. Expected after: `records.jsonl` and `perf.json` unchanged.
- The JSON diff of step 2 (one corpus entry, one env field).
- Both scratch `records.jsonl` hashes and the `verify` PASS output.

## 4. Then

Re-run `make quick` and `make integrity` on the new HEAD, and a fresh external review that includes this re-pin commit. Push and open the PR; do not merge.

## 5. Standing check for later MOD PRs

Before an owner decision says "none of these files is a corpus input", and before you start edits, list every path the PR will change and check it against `research/mod_bc/baseline/corpus.json`. A support file with no referring record may be re-pinned by this procedure when an owner decision names it; any other corpus input stays a stop.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
