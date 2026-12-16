# MEM-B supplementary qualification harness

Bounded, candidate-bound evidence runner authorized by `OD-MEMB-FINAL-QUAL-01`.

## Contract

- Reads `manifest.json` and pins the technical candidate SHA.
- Reuses existing repository tests and the PR-27/M13 harness; it does not add a production backend or runtime.
- Records exact commands, exit statuses, stdout/stderr hashes, compiler hash, toolchain, input hashes and result artifacts.
- Preserves the C0 historical `11/12` result and `0\n257\n`; records the current semantic C0 result separately as `0\n1\n`.
- Represents unsupported or incomplete lanes as `NOT_TESTED`/`BLOCKED`, never as a waiver-based PASS.
- Records `OBS-FS-ID-1` as a non-gating observability limitation.

## Run

From the repository root:

```bash
python3 research/prototypes/mem_b_supplementary_qualification/runner.py
python3 research/prototypes/mem_b_supplementary_qualification/validate.py \
  research/prototypes/mem_b_supplementary_qualification/results/4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9/results.json
```

The runner writes results below `results/<candidate-sha>/`; the generated compiler copy goes to `--artifact-root` (default `~/.logicodex-artifacts/stage-b/<sha>/inputs/logicodex`, outside the scanned tree). A successful validator only means the evidence packet is structurally sound and internally consistent; it does not mean MEM-B or Stage B closure passed.

## Current bounded scope

The harness can execute the existing NQ tests and PR-27 evidence checks. It intentionally leaves explicit gaps for complete 32-bit execution, the full arithmetic matrix, an exhaustive supported ABI matrix, a production affine proof, and non-host native execution. These gaps remain blockers until independently evidenced.
