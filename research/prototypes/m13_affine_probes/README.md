# M13 Affine Probes (research evidence package)

Schema `m13-affine-probes/1`. Baseline pin `02fbd7a86ed86023be825f99ae06ef6e96ddc14f`,
candidate `M13`, stage `affine-stage1`.

## Scope and claims

**This is partial C2 semantic evidence only.**

- **evaluated = 3/8, deferred = 5/8.**
- It is **not full M13**: M13 is not complete and this is not closure evidence.
- It is **not SCR, region, string or array evidence** (no regions, scoped
  references, string ownership/allocation, or array capacity coverage).
- **No native performance claim** of any kind. Only `logicodex check`
  diagnostics are observed; nothing is compiled or run.
- The frozen C0 corpus (`research/prototypes/c0_corpus`) is not modified.

## Historical status (D5)

The recorded rejection results (`UseAfterMove`, `MoveFromMaybeMovedValue`) are
**historical**: they were observed under Stage 1 semantics where every struct
and array is affine. Under owner-accepted D5 every currently representable type
is `Copy`, so these programs are expected to be accepted after PR-2. They are
**pending PR-2 re-evaluation**; no rerun has been performed and `evidence.json`
is unchanged. See `governance_status` in `manifest.json`.

## Probes

| ID | Probe | Status | Expected |
|----|-------|--------|----------|
| C0-D-01 | move | EVALUATED | `UseAfterMove` x1 |
| C0-D-02 | use-after-move | EVALUATED | `UseAfterMove` x2 |
| C0-D-03 | maybe-moved-branch-loop | EVALUATED | `MoveFromMaybeMovedValue` x1 (branch), plus a `loop` variant x1 |
| C0-D-04 | nested-region | DEFERRED_PENDING_STAGE | none recorded |
| C0-D-05 | temporary-region-escape | DEFERRED_PENDING_STAGE | none recorded |
| C0-D-06 | scoped-reference-storage-return | DEFERRED_PENDING_STAGE | none recorded |
| C0-D-07 | string-ownership-allocation | DEFERRED_PENDING_STAGE | none recorded |
| C0-D-08 | array-capacity-overflow | DEFERRED_PENDING_STAGE | none recorded |

Deferred records carry an explicit reason and no source, expected, or observed
fields; nothing is fabricated for them.

## Files

- `manifest.json`: probe definitions (source text, `source_sha256`, expected code/count).
- `run.py`: harness. Writes `evidence.json` with observed exit code and
  stdout/stderr SHA-256, diagnostic count, and rerun status.
- `validate_manifest.py`: checks schema, baseline pin, exact IDs, hashes,
  evaluated/deferred rules, 3/5 counts, and secret patterns.
- `evidence.json`: output of the last run.

## Usage

```
cargo build
python3 research/prototypes/m13_affine_probes/validate_manifest.py
python3 research/prototypes/m13_affine_probes/run.py --repo-root . [--compiler target/debug/logicodex] \
    [--output-dir research/prototypes/m13_affine_probes] [--repetitions 3]
python3 research/prototypes/m13_affine_probes/validate_manifest.py --evidence research/prototypes/m13_affine_probes/evidence.json
```

The harness never runs cargo. It writes each probe to a temp `.ldx`, runs
`logicodex check`, and requires a nonzero exit and the exact `code: X` count.
Any mismatch, or any difference in exit code or output hashes across
repetitions, fails the run and no evidence is written.
