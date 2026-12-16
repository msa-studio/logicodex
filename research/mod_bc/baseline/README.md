# MOD-BC pre-move behavior baseline

Non-authoritative documentation. Authority: `research/mod_bc/corpus-spec.json`
(reviewed input) and the digest members listed in `digest.json`
(`corpus.json`, `env.json`, `records.jsonl`, `perf.json`).

- Capture protocol: `cargo test --test mod_bc_equivalence -- --ignored mod_bc_capture`
  with `MOD_BC_MODE=record|verify` and `MOD_BC_OUTPUT=/absolute/records.jsonl`
  (optional `MOD_BC_KEEP=/absolute/dir`). The only caller is
  `scripts/dev/mod_bc_baseline.sh` (`record`, `verify`, `perf`, `perf-accept`).
- Identity: `source_revision` (pre-move base SHA), `harness_revision` (commit
  holding harness code, excluding these artifacts; provenance only),
  `corpus_manifest_sha256`, `toolchain_identity`, normalization `N1`.
- `record` is the only writer of baseline artifacts. Verification never
  compares raw timing bytes; use `perf-accept` for performance tolerance.
- Native/IR/nm/perf lanes require the pinned LLVM 23.1.7; otherwise `BLOCKED`.

## Verify contract (MOD-01b)

`verify` PASS means: with the locked harness, the locked corpus and the pinned
toolchain, the **current tree** produces `records.jsonl` byte-identical to the
baseline, twice. The tree need not equal `harness_revision`; source under test
may change.

- `research/mod_bc/harness-lock.json` pins the SHA-256 of the six direct
  harness files: `scripts/dev/mod_bc_baseline.sh`,
  `scripts/dev/install_llvm_pinned.sh`, `tests/mod_bc_equivalence.rs`,
  `tests/support/mod_bc_capture.inc`, `research/mod_bc/corpus-spec.json`,
  `toolchain/llvm.lock.json`.
- `verify` holds the same six-path list independently of the JSON and fails
  closed with `HARNESS-DRIFT: <path>` on a missing or extra `files` key, a
  non-64-hex hash, a missing file or a hash mismatch; with
  `HARNESS-DRIFT: lock` on malformed JSON, a duplicate key, or an absent or
  mismatched `baseline_harness_revision`.
- Boundary: corpus inputs and source files under test are **not** in the lock.
  The equivalence records and `corpus.json` manifest validate them.
- A `harness_revision` absent from local history is non-fatal: `verify` prints
  `note: harness_revision <sha> not in local history (provenance only)` to
  stderr and continues.
- Changing a locked file requires its own commit
  `test(mod-bc): harness change — <reason>` that also updates `files` and
  appends to `updates` in the lock, with owner approval quoted in the PR.
