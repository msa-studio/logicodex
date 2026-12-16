# MOD-BC pre-move behavior baseline

Non-authoritative documentation. Authority: `research/mod_bc/corpus-spec.json`
(reviewed input) and the digest members listed in `digest.json`
(`corpus.json`, `env.json`, `records.jsonl`, `perf.json`).

- Capture protocol: `cargo test --test mod_bc_equivalence -- --ignored mod_bc_capture`
  with `MOD_BC_MODE=record|verify` and `MOD_BC_OUTPUT=/absolute/records.jsonl`
  (optional `MOD_BC_KEEP=/absolute/dir`). The only caller is
  `scripts/dev/mod_bc_baseline.sh` (`record`, `verify`, `perf`, `perf-accept`).
- Identity: `source_revision` (pre-move base SHA), `harness_revision` (commit
  holding harness code, excluding these artifacts), `corpus_manifest_sha256`,
  `toolchain_identity`, normalization `N1`.
- `record` is the only writer of baseline artifacts. Verification never
  compares raw timing bytes; use `perf-accept` for performance tolerance.
- Native/IR/nm/perf lanes require the pinned LLVM 23.1.7; otherwise `BLOCKED`.
