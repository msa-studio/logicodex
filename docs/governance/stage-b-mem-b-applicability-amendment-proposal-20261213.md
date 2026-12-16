# MEM-B applicability amendment proposal — interim qualification

**Decision ID:** OD-MEMB-FINAL-QUAL-01
**Technical candidate:** `4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9`
**Governance head:** `c376d7b1a5dc615ddd30e32383e66eb92d8c627d`
**Status:** `SUPERSEDED_BY_OWNER_DECISION` — Option 3 was selected by `OD-STAGE-B-FINAL-CLOSURE-01` on 2026-12-14. The owner decision is now the controlling applicability record.

## Reason for proposal

The current candidate has no executable 32-bit target environment, no installed `qemu-i386`/equivalent, and no non-host native execution path. The opt-in runtime profile is also intentionally unimplemented under the Stage B architecture constraints. The evidence pack therefore records static or profile-normalized evidence where available and leaves runtime-/target-dependent predicates `NOT_TESTED`.

Observed capability inventory:

- Installed Rust target: `x86_64-unknown-linux-gnu`, `x86_64-unknown-none`.
- No installed 32-bit execution target was observed.
- `qemu-i386` and `qemu-x86_64` were not found on the host.
- No opt-in runtime implementation is authorized in Stage B.
- LLVM 23.1.5 and the candidate's x86_64/wasm32 static target contracts are available.

## Affected mandatory predicates

1. **NQ-03 / real 32-bit execution or object qualification**
   - Static 32-bit oracle evidence exists.
   - Real 32-bit LLVM/object/runtime qualification is unavailable in the current environment.
   - Proposed classification: retain `PASS_WITH_SCOPE_GAP`; do not relabel as executed 32-bit evidence.

2. **NQ-10 / non-host native execution**
   - Hosted/freestanding normalized comparison is candidate-bound and measured on Linux x86_64.
   - A second native OS/architecture execution path is unavailable.
   - Proposed classification: retain `NOT_TESTED` for the non-host predicate; accept hosted/freestanding comparison as bounded partial evidence only.

3. **HG-3 / opt-in runtime cells**
   - Static guarantees that are profile-independent remain evidenced where applicable.
   - Runtime-dependent cells remain `NOT_TESTED` unless the governing floor explicitly authorizes `U` or `X`.
   - No runtime feature should be implemented solely to populate the matrix.

## Requested owner disposition

Choose one bounded disposition for the unavailable capabilities:

- **Option A — Applicability deferral:** authorize the current `NOT_TESTED` classifications for unavailable 32-bit/non-host execution, preserve the evidence and limitations, and require hosted CI or a later target-qualification stage before closure.
- **Option B — Environment expansion:** provide an approved 32-bit/non-host execution environment and require candidate-bound reruns without changing production architecture.
- **Option C — Predicate amendment:** narrow the mandatory Stage B predicates to the supported execution profiles, explicitly preserving NQ-03/NQ-10 as deferred evidence rather than claiming they passed.

No option is selected by this proposal. Until an owner disposition is recorded, the consolidated candidate remains blocked and closure signatures remain `PENDING`.

## Evidence references

- `docs/governance/stage-b-mem-b-guarantee-floor-matrix-20261213.json` — 30 cells, blocked only where evidence/applicability remains unresolved.
- `docs/governance/stage-b-mem-b-nq-qualification-20261213.json` — lane matrix and supplementary-harness binding.
- `research/prototypes/mem_b_supplementary_qualification/results/4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9/results.json` — candidate-bound result, validator PASS, six `NOT_TESTED` lane rollups.
- `research/prototypes/mem_b_supplementary_qualification/results/4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9/qualification-evidence.json` — hashes, toolchain and conservative lane verdicts.
