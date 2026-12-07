# Logicodex Stage B — PR-27 Owner Amendment (A27-2): complete the native evidence (PR-27b)

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed on the PR-27b branch, directly after A27-1.
**Base:** `origin/main = bc038c2` (#184 merged the harness at `research/prototypes/m13_slice_evidence/`). Static reading.

## 1. A27-1 status

A27-1 (2026-12-07) was not committed in #184. It is committed now, verbatim, as history.

- Its output location (`research/prototypes/native_evidence/`) is **superseded** by the location used in #184: `research/prototypes/m13_slice_evidence/`.
- Its measurement list and methods stay in force.

## 2. NQ-08 is not blocked

`harness.py` marks NQ-08 `BLOCKED_OWNER_DECISION (OD-RFP-1 failure policy)`, but **OD-RFP-1 is decided**. It is D1 in `docs/governance/stage-b-decisions-final.json` and in `stage-b-master-decisions-and-pr-plan.md`: freestanding `llvm.trap`; hosted Linux x86_64 blocks SIGPIPE, writes one best-effort `logicodex-rt:<id>` record and exits with the defined status. The stale reference came from the older `native_evidence_plan`.

Measure NQ-08 against D1, and remove the blocked status.

## 3. C0-B-01C classification

The C0 manifest expects `0\n257\n` for `examples/01c_boolean.ldx`. That is the **observed baseline output**, and the manifest itself says "not endorsement of semantics". `257` printed for a `BOOL` `true` is a baseline defect.

- Run HEAD and record its exact stdout.
- If HEAD prints `0\n1\n`, classify the case as **BASELINE_DEFECT_FIXED**: the baseline record stays unchanged, and the evidence notes the corrected HEAD output.
- **Any other HEAD output is a stop:** report it as a possible defect with a reproducer.

## 4. Complete the open items

Run under the current LLVM pin (A-DOC1-2), from a clean build. Record, for each item, the commands, the SHA, the target and the result:

1. **Freestanding runtime IDs 1001–1005:** execute them per A27-1 §2 (test-only `_start` stub). D1 expects a trap for each. If the host cannot run them: NOT_TESTED, with the exact reason.
2. **Baseline `f89a066` `.text` delta:** build in a separate worktree under the current pin. If it does not build: NOT_TESTED, with the exact error. Do not patch it.
3. **Isolated peak RSS** per compile (`/usr/bin/time -v`, or the harness's equivalent).
4. **Compiler provenance:** the execution SHA, `logicodex --version` and the build profile for every run.
5. **Three deterministic reruns:** identical results, or each varying field listed with its diagnosis.

**Commit:**

- `results.json`;
- a results section in `README.md`, with every status (MEASURED / PASS / NOT_TESTED with reason / BASELINE_DEFECT_FIXED);
- the exact rerun commands.

**Not allowed:** any status of `NOT_YET_VERIFIED` without a reason, and any `BLOCKED` status that cites a decision already made.

## 5. Scope and stops

- **Allowed:** `research/prototypes/m13_slice_evidence/**`, these records, and `CHANGELOG.md`.
- **Protected:** all production code, tests, CI and documentation outside that folder.
- **Stop conditions:**
  - a differential arithmetic mismatch;
  - a runtime-ID or D1 mismatch;
  - a C0-B-01C HEAD output other than `0\n1\n`.

  Report each with a reproducer; do not fix it here.
