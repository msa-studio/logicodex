# Native metrics harness — baseline proxy measurements

Evidence class: `BASELINE_ONLY_METRICS`. Research artifact for the
[C1/C2 plan](../../../docs/architecture/stage-b-memory-c1-c2-native-execution-plan.md).

**Baseline proxy measurements only.** They do not prove M00, do not measure
M13, and cannot unblock C1/C2 alone. No candidate is executed, no M13 syntax
or selector exists, and no native performance claim is made. The JSON carries
`candidate_execution=false`, `native_performance_claim=false`,
`m13_implemented=false`, `m00_candidate_selected=false`; the validator rejects
any other value. The IR/object emission here is not M00/M13 candidate evidence.

## What it does

1. Validates `../c0_corpus/manifest.json` with the existing `validate_manifest.py`.
2. For each of the 12 executable baseline cases (deferred cases are never run),
   checks the source SHA-256, then 3 times: compiles to an isolated directory,
   runs the executable, and compares compile exit, run exit, stdout and stderr
   with the manifest. Any mismatch or nondeterminism fails closed (exit 1, no JSON).
3. Per repetition also runs `compile <src> --object-only -o <dir>/prog.o` and
   `compile <src> --emit-ir -o <dir>/prog`. The compiler writes the IR to
   `<-o path>.ll`, so `-o` has no extension to keep the IR, object and
   executable distinct.
4. Records executable/object/IR SHA-256, output hashes, `.text` size
   (`llvm-size -A -x`; `null` plus a `tool-unavailable` reason if the tool is
   missing), `nm -u` undefined-symbol count, and raw substring counts in the IR
   for `alloca`, `load`, `store`, `array_in_bounds`, `array_bounds_fail`,
   `llvm.trap`.

Compile stdout/stderr hashes are taken after normalizing the per-repetition
output directory and the linker's random `cc*.o` temp name. Stdout/stderr
comparison against the manifest applies to the produced program's run.

## Run

    python3 research/prototypes/native_metrics_harness/run.py \
      --repo-root "$PWD" --output-dir /abs/scratch/dir --json-out /abs/scratch/metrics.json
    python3 research/prototypes/native_metrics_harness/run.py \
      --repo-root "$PWD" --validate /abs/scratch/metrics.json

- `--repo-root` and `--output-dir` are required; the output dir must be empty
  (or absent) and outside the repository. The repository is only read.
- The compiler is `<repo-root>/target/debug/logicodex` unless `--compiler` is
  given. The harness never runs cargo; build the binary yourself first.
- `--validate` checks schema, counts, claims, source hashes, determinism,
  expected results, and that totals match the cases. Exit 0 = PASS.

Standard library only. Removal: delete this directory; nothing else references it.
