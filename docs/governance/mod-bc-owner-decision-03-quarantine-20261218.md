# Owner decision — MOD-03 quarantine scope and evidence boundaries

**Decision ID:** `OD-MOD-BC-03-QUARANTINE-01`
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "Owner question — MOD-03 quarantine scope and evidence boundaries"
**Base checked:** `origin/main` = `0b80e47ec9b320683efbea443683790dfb4840e0` (PR #204)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-03-quarantine-20261218.md`, in the MOD-03 PR.

---

## 0. Facts checked on `0b80e47`

- 12 files, 2,952 lines: `src/net/*.rs` (10) and `src/os/{interrupts,source_provider}.rs`. None contains a lint-suppression attribute, so the lifecycle suppression counts are unaffected.
- `nr2-message-classification.json`: 67 `m3.sites` are in `src/net/`, all class `I`; **no** top-level `sites`; no catalog key is used only by `src/net/`. So removing them touches no catalog key, text or user-facing class.
- References to the moved paths that a gate reads: `tests/freestanding_gaps.rs`, `scripts/validators/tier_c_stress/validate_freestanding.py`, `tests/nr3_enforcement.rs` (`M3_DIRS`, the reachability test at line ~2431), `tests/fixtures/nr3_allowlist.txt` (2 lines), `.github/CODEOWNERS`, and — **not in the owner question** — `scripts/dev/version_reference_hygiene_runtime.py` `ACTIVE_RUNTIME_SURFACES` (4 `src/net/` files) with its fixture list in `scripts/dev/test_version_reference_hygiene.py`. `read_text` fails on a missing file, so the hygiene gate breaks unless these are updated.
- `verify_code_lifecycle.py` allows only `Active, FutureReserved, Experimental, LegacyReferenceOnly, Deprecated, OrphanCandidate, OrphanBug`, and requires the inventory row count to equal the suppression baseline. A `Quarantined` status or new rows would break it.

## 1. Answers

| Q | Answer |
|---|---|
| Q1 | **Q1-A ACCEPT**, bounds in section 2 |
| Q2 | **Q2-C OWNER-SPECIFIC**, rules in section 3 |
| Q3 | **Q3-A ACCEPT**, exact rule in section 4 |
| Q4 | **Q4-B OWNER-SPECIFIC**, rules in section 5 (no new status, no new rows, no validator change) |
| Extra | Hygiene runtime surfaces, section 6 |

## 2. Q1 — freestanding evidence re-points

- `tests/freestanding_gaps.rs`: change the two `include_str!` paths, the two path strings in the existence table (lines ~466–467) and the header comments for G7 and G11 to `research/quarantine/os/source_provider.rs` and `research/quarantine/os/interrupts.rs`. G-labels, predicates, expected text and messages unchanged. Do not touch the `logicodex-os/src/interrupts.rs` reference; it is a different file.
- `scripts/validators/tier_c_stress/validate_freestanding.py`: the same path change, nothing else.

## 3. Q2 — NR-3 scope after quarantine

Quarantined files are not production code. They leave the production scan; their records are kept as provenance outside the active classification.

1. `tests/nr3_enforcement.rs`: `M3_DIRS` becomes `&["src/tier2"]`. In the reachability test, remove `"src/net/mod.rs"` from the list `["src/tier2/pass.rs", "src/tier2/mod.rs", "src/net/mod.rs"]` (the file no longer exists, so its record is gone). Synthetic path strings that are not read from disk (for example `"src/net/x.rs"` and `run_check("no_such_check", "src/net/mod.rs")`) stay as they are. No other assertion changes.
2. `docs/governance/nr2-message-classification.json`: remove every `m3` entry whose file is under `src/net/` — the 67 `m3.sites`, the `src/net/*` entries of `m3.scope_files`, and the `src/net/*` entries of any other `m3` per-file list (for example reachability `files`). Update `m3.counts`: `total` 203 → 136, `I` 203 → 136. Top-level `sites`, `scope_files` and `counts` stay unchanged.
3. Save the removed entries verbatim, with their original paths, in `research/quarantine/net/nr2-m3-sites.json`, with a header field naming this decision and the source commit `0b80e47`.
4. `tests/fixtures/nr3_allowlist.txt`: delete the two `src/net/policy.rs:` lines (the stale-entry rule requires it).
5. Add one test to `tests/nr3_enforcement.rs`: `quarantine_is_never_production_scope` — fails if any classification `file`, `scope_files` or `m3.scope_files` entry starts with `research/`, or if `M3_DIRS` contains a path outside `src/`.
6. This is an owner-approved exception to the standing rule of `OD-MOD-BC-CLASSIFICATION-METADATA-01` ("no site removed, totals unchanged"), for `src/net/` only.

## 4. Q3 — CODEOWNERS

In `.github/CODEOWNERS`, replace

```text
# Network
/src/net/ @mymsa
```

with

```text
# Quarantine (not compiled; see research/quarantine/README.md)
/research/quarantine/ @mymsa
```

## 5. Q4 — lifecycle record

- No new status, no new inventory rows, no change to `verify_code_lifecycle.py` or to the audit counts.
- `src/semantic.rs::Analyzer::analyze` stays `LegacyReferenceOnly`, unchanged.
- `src/tier2/gate.rs` stays active and in place.
- Non-gate `src/tier2/{capability_ir,ctl_mapper,metadata,pass,shard,topology}.rs` stay in place.
- Add one prose paragraph to `docs/architecture/code-lifecycle-inventory.md`, after the MOD-02a paragraph:

  > MOD-03 (`OD-MOD-BC-03-QUARANTINE-01`, 2026-12-18): `src/net/` (10 files) and `src/os/{interrupts,source_provider}.rs` were never compiled and moved to `research/quarantine/`. They carried no suppression attributes, so the counts above are unchanged. `src/semantic.rs` stays in place; `Analyzer::analyze` remains `LegacyReferenceOnly`. `src/tier2/` stays in place: `gate.rs` is reached by the driver; the other tier2 files are compiled library surfaces used mainly by tests, kept until a separate owner decision.

- `research/quarantine/README.md` (new) lists every moved file: original path, new path, lines, SHA-256, origin commit `0b80e47`, reason "never compiled", and the restoration condition: an approved RFC, a lifecycle classification, compilation under a declared profile, and passing gates. Deletion needs a separate owner decision.

## 6. Hygiene runtime surfaces (not in the owner question)

- `scripts/dev/version_reference_hygiene_runtime.py`: remove `src/net/affinity.rs`, `src/net/connection.rs`, `src/net/reactor.rs`, `src/net/sharded_reactor.rs` from `ACTIVE_RUNTIME_SURFACES`. They were never compiled runtime surfaces. Check `GENERATED_AUTHORITY_COUNTS` and remove any `src/net/` entry if present.
- `scripts/dev/test_version_reference_hygiene.py`: remove the same four paths from the `standard_surfaces` fixture list.
- No other change to the hygiene gate.

## 7. Documents

- `README.md` lines 63 and 93: "`src/net` is not compiled" → "quarantined in `research/quarantine/net/`, not compiled".
- Leave unchanged as historical records: `DEFERRED.md`, `docs/diagnostics/fail-fast-inventory.md`, `docs/architecture/module-inventory.json`, `docs/architecture/modularization-audit.md`, the white paper, guide, archive and governance files.
- `CHANGELOG.md`: one entry for the quarantine.

## 8. Commit sequence and acceptance

1. `move(mod-03): quarantine uncompiled net and os sources` — `git mv` only; `verify_move_only.py` PASS.
2. `test(mod-03): repoint freestanding evidence to quarantine` (section 2).
3. `test(mod-03): remove quarantined net from NR-3 production scope` (section 3, including the new test and the allowlist).
4. `chore(mod-03): drop quarantined files from hygiene runtime surfaces` (section 6).
5. `docs(mod-03): record quarantine lifecycle, ownership and README` (sections 4, 5, 7).
6. This decision file, verbatim, and the earlier `OD-MOD-BC-LEX-ALIGN-01` commit (`6c72043`) stay as they are.

Acceptance: `verify` PASS with `records.jsonl` byte-identical (none of these files is a corpus input; if one is, stop); `make quick`; `freestanding_gaps`, `nr3_enforcement`, `nr3_language_catalog`, hygiene self-tests, `code_lifecycle`; `make integrity`; fresh external review; push; PR; no merge. `size-exception` under D-MOD-2 if needed.

## 9. Stop if

- Removing `src/net/` from the classification would change any catalog key, text, class or the top-level counts.
- Any other gate reads a moved path.
- Any lifecycle count changes.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
