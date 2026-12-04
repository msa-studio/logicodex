# Logicodex Stage B — PR-24 Decision A24-2 (owner)

**Date:** 2026-12-04
**Answers:** `pr24-clarification-request-v3.md`
**Candidate HEAD:** `1cc325479a090b84eccd32265324463e7dcba02f`
**Base check:** `origin/main` is still `0cc01c5` (verified at the time of this decision). No rebase is needed.
**Decision:** **Option A** (draft push authorized) **plus Option C** (coverage rule amended as below). Option B is rejected.

---

## 1. Push authorization (Option A)

- **D24-2.1. What is authorized.**
  - Push exactly `1cc3254…` to `feat/stage-b-pr24-fuzz-ci-20261204`.
  - Open **one draft PR** to `main`, titled `feat: add V1 fuzz crate and gatekeeper policy fix (PR-24)`.
  - Do **not** merge, tag, release, delete the branch, or force-push over a hosted-evidence run.
  - New commits are allowed only for a fix that §3 or A24-1 rev2 §6 authorizes. Each new commit restarts the evidence that its change affects.
- **D24-2.2. Exact evidence sequence (A24-1 rev2 D24-8.1).**
  1. Open the draft PR **without** the `size-exception` label. Expected: **PR Size Check = FAIL** and **Policy Summary = FAIL**. This is intended evidence, not a defect; do not add a waiver. Record the run URL as `R1`.
  2. Add `size-exception`. The `labeled` event starts a new run. Expected: Size Check and Policy Summary pass. Record it as `R2`.
  3. On `R1`, use **"Re-run all jobs"**. Expected: Size Check and Policy Summary pass. This is the proof that live labels replaced the stale event payload. Record it as `R1-rerun`.
  4. Record the counted total that the fixed counter printed in the Size Check log. Check it against your local `evaluate_size_gate.py` result; they must be equal.
- **D24-2.3. Other hosted checks.**
  - `ci.yml`, including `fuzz-smoke`, and all Gatekeeper jobs must be green at the final head.
  - `fuzz-smoke` on hosted runners is the real first CI run. If it finds anything, A24-1 rev2 §6 applies unchanged.
  - Paste the hosted final-stats lines into the PR body next to the local ones.
- **D24-2.4. After evidence.**
  - Re-read the remote head SHA and every check conclusion.
  - Update the PR body with `R1`, `R2` and `R1-rerun`, and get a fresh review if the review rules require one (the PR is over 1,000 lines → two reviews).
  - Then mark the PR ready and report to the owner. **Merge stays owner-only.**

## 2. Coverage-count rule (Option C, amends A24-1 rev2 D24-4.2)

Replace D24-4.2 with:

> **D24-4.2 (rev).** Two consecutive runs at the same head, each starting from a freshly recreated corpus, must satisfy:
> (a) every target executes exactly 20000 units with return code 0 and no artifact files;
> (b) the libFuzzer `INITED` line of each target is identical in both runs (same number of loaded inputs and the same corpus byte total);
> (c) the final `cov:` / `ft:` counts are **reported, not required to be equal**.
> If (b) fails, that is a defect in the seed procedure. Fix it in PR-24.

**Why:**
- libFuzzer only replays the same sequence when the target itself is deterministic.
- The compiler uses `std::collections::HashMap`/`HashSet`, which are seeded randomly per process. Iteration order, and so the code paths covered, can differ from run to run even with `-seed=1`. Equal final coverage is therefore not a sound pass condition.
- Executed units, no crash, and identical starting state are sound conditions.
- Whether the compiler's own **output** is deterministic is a separate question. It is not in PR-24 scope; record it as MOD-BC/Stage C input if the diagnosis below points there.

## 3. Mandatory diagnosis before accepting (b)

Your numbers show run 2 higher than run 1 for **all four** targets (lexer 764→786, parser 1669→1745, HIR 3974→4072, gate 4759→4953). A one-directional rise across every target is the pattern you would see if **run 2 started from run 1's grown corpus**: libFuzzer writes new interesting inputs into the first corpus directory. Hash randomness would more likely move the counts in both directions. So, before claiming (b):

1. Confirm that `fuzz/seed-corpus.sh` **deletes** `fuzz/corpus/<target>/` before copying the seeds, and that the CI job and the documented local command both call it before every run.
2. Re-run twice from a fresh corpus. Compare the `INITED` lines and the number of files in each corpus directory right before each run.
3. Classify and record the outcome in the PR body:
   - **Corpus carry-over:** `INITED` differs, or the file counts differ. Fix the seed script, which is in scope under D24-5.4, then redo the two runs and the hosted evidence.
   - **Hash nondeterminism:** `INITED` is equal and the final coverage still differs. Acceptable under the revised rule. Record both counts plus one line: `coverage variance: HashMap RandomState (diagnosed)`.
- Do not set `RUSTFLAGS`, environment hooks or code changes to force hash determinism. That would test a configuration that production never runs.

## 4. Doc and record

- Apply D24-4.2 (rev) in `docs/architecture/stage-b-fuzzing.md`, in the "CI bounds / determinism" section.
- Commit this decision as `docs/governance/stage-b-pr24-decision-a24-2.md` in the PR. A24-1 rev2 stays unchanged.
- Follow the hygiene rule from A24-1 rev2 §13.4: refer to the nightly only by its dated channel.

## 5. Unchanged

- Gatekeeper rules, fuzz bounds (`-runs=20000 -seed=1 -max_len=4096 -timeout=10 -rss_limit_mb=2048`), the allowlist, the protected files and the entry gate are all unchanged.
- Merge happens only on owner instruction.
