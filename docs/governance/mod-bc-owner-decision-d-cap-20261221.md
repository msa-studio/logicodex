# Owner decision — MOD-D1 to MOD-D3: scope of the 150-line cap

**Decision ID:** `OD-MOD-BC-D-CAP-01` (interprets the MOD-D1 to MOD-D3 card under D-MOD-6)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-D2 function-size boundary"
**Base checked:** `origin/main` = `534c91da99fc7737b6054a043ed5e5fe146d0c1e` (MOD-D1, PR #223)
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-d-cap-20261221.md`, the next commit on the MOD-D2 branch, before the implementation packet.

---

## 1. Decision: Choice A

**D-MOD-6 governs.** The work order (`mod-bc-work-order-a-mod-1.md`, line 165) says: *"Function decomposition is in scope for three functions only … No other function is restructured in MOD-BC."* The card's acceptance line, "no function over 150 lines left in the touched submodule" (line 413), applies inside that boundary. It covers:

- the decomposed function (`hir::lower_expr`);
- every private helper created from it.

It does not cover pre-existing functions that happen to share the file. Choice B would break D-MOD-6, and Choice C is not needed as a separate card (§2).

So for MOD-D2:

- `lower_expr` is 71 lines and all 17 new helpers are at most 71 lines. The cap is met.
- `lower_expr_ast` (159 lines) stays unchanged.

The same reading applies to MOD-D1 and MOD-D3.

## 2. `lower_expr_ast` recorded, not restructured

The MOD-13 card already adds a non-blocking CI report of functions over 150 lines. `lower_expr_ast` will appear in it. Note it in the MOD-D2 PR body under "post-MOD-BC candidates". Any restructuring needs its own owner decision after MOD-14.

## 3. A card gate missing from your evidence

The card also requires **"corpus compile time within 2%"**. Your validation list does not show it. Before the implementation packet:

1. On a clean tree, run the harness's read-only performance mode, `scripts/dev/mod_bc_baseline.sh perf`. Run it on `origin/main` (`534c91d`) and on `7b26e8c`, on the same machine, with the same build profile and an idle system. Collect at least 5 samples per tree (the harness `min_samples`).
2. Report the corpus compile-time median for each tree and the relative change. It must be at most **+2%**. This is the card's limit, which is stricter than the harness's `perf-accept` tolerance of 10%.
3. Do not touch the committed baseline `perf.json`. Do not run `record` or `perf-accept`. This is evidence only.
4. **MOD-D1 (#223, already merged).** In your packet, state whether the #223 PR body recorded this 2% check. I could not read the PR from here. If it did not, run the same comparison for `b7fdac4` against `534c91d` and attach it to the MOD-D2 PR body as retroactive MOD-D1 evidence.

**Stop if** the change exceeds 2%. Send the numbers.

## 4. Then

Continue as you proposed:

1. Keep `7b26e8c`.
2. Build the MOD-D2 implementation packet, including the §3 compile-time result and the §2 note.
3. Fresh external review.
4. Push and open the PR titled `MOD-D2: …`. No merge.

**Owner:** msa-studio — ACCEPT — 2026-12-21.
