# Owner decision — MOD-01b: fix the equivalence verify contract

**Decision ID:** `OD-MOD-BC-MOD-01B-01`
**Date:** 2026-12-16
**Owner:** GitHub account `msa-studio` (the owner's main admin account; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "OWNER-QUESTION — MOD-LV1 baseline verifier blocked after MOD-00b merge"
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-mod-01b-20261216.md`, in the MOD-01b PR.

---

## 1. Diagnosis

`scripts/dev/mod_bc_baseline.sh verify` (line 186) requires the **whole tree** outside `research/mod_bc/baseline/` to equal `harness_revision`:

```bash
git diff --quiet "$HARNESS_REVISION" -- . ":(exclude)$BASE_DIR" || die "non-baseline tree differs …"
```

That check can only pass on the exact commit the baseline was recorded on. Every MOD-BC PR changes `src/`, so `verify` would block **every** PR, not only MOD-LV1. The equivalence check itself (capture twice, compare `records.jsonl` byte for byte) is sound; the tree-identity guard in front of it is the defect. MOD-01's acceptance ran `verify` only on unchanged code, so the defect was not visible before merge.

None of the three offered resolutions fixes this:

| Option | Why it is rejected |
|---|---|
| 1. Re-anchor `harness_revision` to `cc00e4b` | `993420f` already differs from `cc00e4b` (MOD-00b docs and hygiene script), and MOD-LV1 will change `src/`. Still blocked. |
| 2. Re-record on current `main` | Same guard; blocked again by the first source edit. Also discards a reviewed baseline for no gain. |
| 3. Waive `verify` for MOD-LV1 | Removes the only equivalence evidence from the PR that changes frozen API. |

Facts checked on the remote:

- `1e84151` (recording commit, on branch `mod/mod-01-equivalence-harness-20261216`) vs `cc00e4b`, excluding `research/mod_bc/baseline/`: **no difference**.
- `017b280` vs `cc00e4b`: **no difference** (squash content equals the branch).
- `cc00e4b` vs `993420f`: only `docs/architecture/modularization-audit.md`, three `docs/governance/*` files and `scripts/dev/version_reference_hygiene_runtime.py`. No `src/`, `tests/`, corpus or harness file changed.
- `1e84151` is reachable only through that branch. If the branch is deleted, `git cat-file -e` in `verify` will eventually fail too.

## 2. Decision

Insert **MOD-01b**, a small tooling PR, before MOD-LV1. It changes what `verify` guards, from "the tree equals one commit" to "**the harness is the locked harness**". Code under test may change; the harness may not change without a recorded, owner-approved lock update.

### 2.1 Changes (scope is exactly these files)

1. **`scripts/dev/mod_bc_baseline.sh`, `cmd_verify`:**
   - Remove the whole-tree check (line 186).
   - Make the `harness_revision` presence check (line 185) non-fatal: print `note: harness_revision <sha> not in local history (provenance only)` and continue.
   - Add a **harness-lock check** before capture: compute SHA-256 of every file listed in `research/mod_bc/harness-lock.json` and compare. Any missing file, extra entry or hash difference → `die "HARNESS-DRIFT: <path>"`.
   - Keep everything else unchanged: `require_clean`, the digest check, the perf schema check, two captures, byte comparison of `corpus.json`, `env.json` and `records.jsonl`, and the state check.
2. **`research/mod_bc/harness-lock.json` (new):**
   ```json
   {
     "schema": "mod-bc-harness-lock-v1",
     "baseline_harness_revision": "1e84151c4c9471480dcd04a098cb0de6b2af7387",
     "merged_revision": "cc00e4b24e7f1db5ee3d73586b90c99d33cbd936",
     "content_identity_proof": "git diff 1e84151 cc00e4b -- . ':(exclude)research/mod_bc/baseline' is empty",
     "files": { "<path>": "<sha256>", "...": "..." },
     "updates": []
   }
   ```
   `files` lists **every file the harness executes or reads to produce or compare records**, at minimum: `scripts/dev/mod_bc_baseline.sh`, `tests/mod_bc_equivalence.rs`, `tests/support/mod_bc_capture.inc`, `research/mod_bc/corpus-spec.json`. Enumerate the rest from the code (any `include!`, helper module, normaliser or script the capture path uses) and list them. Corpus inputs are **not** listed here; `corpus.json` already pins them by manifest hash. Hashes are those of the files **after** change 1.
3. **`research/mod_bc/baseline/README.md`:** replace the description of the old guard with the new contract (section 2.2). This file is not a baseline member (`MEMBERS` = `corpus.json`, `env.json`, `records.jsonl`, `perf.json`), so `digest.json` does not change.
4. This decision file, verbatim.

**Must stay byte-identical:** `records.jsonl` (`94fa1d0e377797dd6851c40abed87c00f8036b6aef0bc761c36a71987fa8d8b9`), `corpus.json`, `env.json`, `perf.json`, `digest.json`. No re-record. No change in `src/` or any test.

### 2.2 The new verify contract

`verify` PASS means: with the locked harness, the locked corpus and the pinned toolchain, the **current tree** produces `records.jsonl` byte-identical to the baseline, twice.

### 2.3 Rule for later harness changes

A PR that must change a locked harness file (MOD-LV1 section 5.1 of the owner response; MOD-02b `gate_check`; MOD-04 fitness subset rule if it touches a locked file; MOD-LV2 help-lane row) does it in its own commit:

- commit subject `test(mod-bc): harness change — <reason>`;
- in the **same** commit, update `files` in `harness-lock.json` and append to `updates`: `{ "pr": <n>, "commit": "<sha after push>", "reason": "...", "files": [...] }` (fill `commit` in a follow-up commit if needed);
- the PR body quotes the owner approval for that harness change;
- `verify` must PASS after it with `records.jsonl` unchanged, except the intended help-lane changes of MOD-LV2.

## 3. Acceptance for MOD-01b

Run in the MOD-01b worktree (base `993420f`) and in scratch worktrees made from the MOD-01b head. Commit only the files in 2.1; scratch edits are never committed.

| # | Case | Expected |
|---|---|---|
| A1 | `verify` on the MOD-01b head | `verify PASS`, twice, records identical (this proves the baseline still reproduces on `main` after MOD-00b) |
| A2 | Scratch: add a comment line to `src/lexer.rs`, commit locally, run `verify` | PASS (source change with no output change is allowed) |
| A3 | Scratch: change one user-visible diagnostic text in `dict/messages.json` (or another change known to alter a recorded output), commit locally, run `verify` | FAIL with `records.jsonl differs` |
| A4 | Scratch: add a comment line to `tests/support/mod_bc_capture.inc` without updating the lock, commit locally, run `verify` | FAIL with `HARNESS-DRIFT` |
| A5 | Scratch: A4 plus a correct lock update | `verify` PASS |
| A6 | `make quick` and `make integrity` on the MOD-01b head | PASS |
| A7 | Baseline members | `sha256sum research/mod_bc/baseline/{records.jsonl,corpus.json,env.json,perf.json,digest.json}` identical to `993420f` |

Paste the outputs of A1–A7 in the PR body. Size should be well under 500 lines; no `size-exception`.

**Stop if:** A1 fails (the baseline does not reproduce on `main` — report the differing records; do **not** re-record), or the harness reads a file you cannot pin without listing corpus inputs.

## 4. Order after this decision

1. **MOD-01b** — this decision. Open the PR, do not merge.
2. **MOD-LV1** — rebase onto the MOD-01b merge. Run `verify` on the base (PASS) before any edit and on the PR head (PASS) after; the harness-name commit of section 5.1 of the owner response follows rule 2.3.
3. **MOD-LV2** — as planned; its help-lane re-record also follows rule 2.3.

The MOD-LV1 worktree and plan review stay valid; only the base moves.

**Owner:** msa-studio — ACCEPT — 2026-12-16.
