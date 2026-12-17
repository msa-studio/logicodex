# Owner decision — LEX-R1 corrections, MOD-14 alignment, and LEX hotfix successor baseline

**Decision ID:** `OD-MOD-BC-LEX-ALIGN-01`
**Date:** 2026-12-18
**Owner:** GitHub account `msa-studio` (main admin; `adyabd79`, who signed `OD-LEX-BC-01` and earlier records, is the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Relates to:** `OD-MOD-BC-A-MOD-1` (MOD-BC work order), `OD-LEX-BC-01` (LEX-BC placement, PR #204)

## How to use this file

| Part | Applies to | What to do with it |
|---|---|---|
| **A** | PR #204 (LEX-R1), branch `docs/lex-r1-roadmap-20261217`, head `8ebe24d` | Apply the corrections in one commit. **Do not add this file to PR #204** (its file list, `OD-LEX-BC-01` 2.1, does not allow it). Quote Part A in the PR #204 body as the reason for the correction commit. |
| **B** | MOD-BC: MOD-14 card, and any future `LEX-HF-<n>` | **Commit this whole file verbatim** as `docs/governance/mod-bc-owner-decision-lex-align-20261218.md` in the next MOD-BC PR (MOD-03), as its own commit. The work order file itself is not edited. |

---

# Part A — LEX-R1 (PR #204) corrections before merge

## A1. Review result

PR #204 meets `OD-LEX-BC-01` section 2: six files, all on the 2.1 list; directive hash `94f43b110721470a71415c67ab92d2b0925845fa866436104dbee2e80d3343c2` matches Addendum 02; all eight roadmap changes of 2.2 are present; section 6.1 matches 2.3; `current-authority.md` has one note and the owner-locked sequence is untouched. Three small corrections remain.

## A2. Corrections (one commit)

Commit subject: `docs(lex-r1): apply owner corrections (link, reflow, addendum header)`. Files: `docs/architecture/master-roadmap.md`, `docs/architecture/master-roadmap-addendum-02.md` only.

### C1 — link Addendum 02 in the roadmap header

In `docs/architecture/master-roadmap.md`, line 7:

```text
Amended: 2026-12-17 (Addendum 02, LEX-BC placement)
```

becomes

```text
Amended: 2026-12-17 (Addendum 02, LEX-BC placement, [`master-roadmap-addendum-02.md`](master-roadmap-addendum-02.md))
```

### C2 — revert the unrequested reflow

In `docs/architecture/master-roadmap.md`, section 3, the Stage B bullet was rewrapped although 2.2 did not ask for it. Restore the two original lines exactly as on `58b4f64` (lines 70–71):

```text
  (`docs/governance/stage-b-transition-authorization.json`). Overall CPB-2
  remains open until CPB-2L closes.
```

After this, `git diff 58b4f64 -- docs/architecture/master-roadmap.md` must show no change to any pre-existing line other than the Stage C entry gate line (2.2 item 4).

### C3 — Addendum 02 header follows the Addendum 01 pattern

`OD-LEX-BC-01` 2.1 asks for "the same pattern as Addendum 01". Addendum 01 has `Status`, `Amends`, `Baseline`, `Recorded`. In `docs/architecture/master-roadmap-addendum-02.md`, make the header:

```text
Status: Approved amendment — folded into `master-roadmap.md`
Amends: [`master-roadmap.md`](master-roadmap.md)
Baseline: `origin/main` at `58b4f6411dbb936f0cfd3ce46b4962e82053d432` (merge of PR #203, MOD-02b)
Owner: `adyabd79`
Decision: `OD-LEX-BC-01`
Recorded: 2026-12-17
```

If LEX-R1 is rebased before merge (for example because a MOD PR merges first and touches `CHANGELOG.md`), update the `Baseline` line and the base commit named in Addendum 02 section 3 to the new base, in the same commit as the rebase fix.

## A3. Validation

Same targeted set as `OD-LEX-BC-01` 2.4: documentation, governance and authority-document checks; version-reference hygiene; `make quick`; `cpb3_api_freeze` and the identity freeze tests. Report the commands and results, and `git diff --stat origin/main...HEAD` (expect the same six files). Do not merge.

## A4. Not part of this PR

- The status notes placed above the `# Logicodex Current Authority` heading (this one and the earlier Stage B closure block) are a pre-existing layout issue. Leave them; a later docs housekeeping PR can move them under the heading.
- The MOD-14 card update caused by this amendment is Part B of this file, committed with MOD-BC, not in LEX-R1 (LEX-R1 may not touch the MOD-BC work order).

---

# Part B — MOD-14 card after LEX-R1, and the successor-baseline procedure for LEX hotfixes

## B1. Why

LEX-R1 amends the master roadmap: the Stage C entry gate now reads "Stage B closed; MOD-BC, LEX-BC and NCL-BC closed (section 6.1); FFI RFC approved", and section 6.1 lists MOD-BC, LEX-BC and NCL-BC with a status column. Two lines of the MOD-14 card in the work order no longer fit:

- "update the Stage C entry gate in `docs/architecture/master-roadmap.md`" — already done by LEX-R1;
- "Stage C feature work starts only after this merge" — Stage C now starts only after NCL-BC.

`OD-LEX-BC-01` section 3.4 also asks any LEX hotfix to keep the historical MOD-01 baseline and issue a successor baseline for the affected rows only. The MOD-01 harness has no such mechanism yet. Section B3 defines it now, so a hotfix decision can refer to it.

## B2. MOD-14 card — amended text

**Replace** in the MOD-14 card (work order Part II section 6):

> update the Stage C entry gate in `docs/architecture/master-roadmap.md` (protected change, owner approval in the PR)

**with:**

> in `docs/architecture/master-roadmap.md` section 6.1, change the MOD-BC row status from `Active (OD-MOD-BC-A-MOD-1)` to `Closed (<closure record path>)`; in `docs/architecture/current-authority.md`, record MOD-BC closed and state that LEX-BC starts only when `current-authority.md` names it and its RFC is approved (do not name LEX-BC as active); leave the Stage C entry gate unchanged (protected change, owner approval in the PR)

**Replace:**

> Stage C feature work starts only after this merge.

**with:**

> After this merge, LEX-00 is finalized on the post-MOD-14 tree under `OD-LEX-BC-01`. LEX-BC work starts only after its RFC is approved; Stage C work starts only after NCL-BC closes.

**Also in MOD-14:** add one row to the closure record listing every LEX hotfix (`LEX-HF-<n>`) merged during MOD-BC, its successor-baseline record (section B3), and the affected rows. If none, record "none".

Everything else in the MOD-14 card and the closure targets stays as written.

## B3. Successor-baseline procedure (applies only if a LEX hotfix is authorized)

Nothing in this section runs unless the owner authorizes a specific `LEX-HF-<n>` under `OD-LEX-BC-01` section 3.4. That authorization will name section B3.

1. **Keep the history.** Before changing the baseline, copy the five members (`corpus.json`, `env.json`, `records.jsonl`, `perf.json`, `digest.json`) to `research/mod_bc/baseline-history/<LEX-HF-n>/`, unchanged, with a `SHA256SUMS` file. Never edit them after.
2. **Declare the rows.** Write `research/mod_bc/baseline-history/<LEX-HF-n>/successor.json`: for each affected record, its lane and identifying key (corpus path and capture kind), the SHA-256 of the old line and of the new line, and a one-line reason tied to the defect ID (for example DF-1). Declare added records (new fixtures) and removed records separately.
3. **Capture twice** into scratch directories with the post-fix tree.
4. **Check before writing.** A short script compares scratch and current baseline:
   - every changed, added or removed record is declared in `successor.json`, and every declared one actually changed;
   - every other record is byte-identical;
   - `corpus.json` differs only by declared fixture additions or support-file re-pins;
   - the two scratch runs are identical.
   Anything else: stop.
5. **Write the successor** into `research/mod_bc/baseline/` (records, corpus, env as captured; `digest.json` regenerated with the unchanged `digest_json` function; `perf.json` re-measured only if the authorization asks for it).
6. **Commit** in the hotfix PR, separately: `chore(mod-bc): successor baseline for LEX-HF-<n> (OD-MOD-BC-LEX-ALIGN-01 §B3)`.
7. **Verify** with `mod_bc_baseline.sh verify` → PASS against the successor. Record the change as a compatibility delta in the hotfix PR and in `CHANGELOG.md`, never as equivalence.
8. **Lock and allow-lists:** `research/mod_bc/baseline-history/**` is data, not harness; if `verify_move_only.py` or `move-allowlist.json` needs to know the new path, register it in the same commit and explain it.

Later MOD PRs verify against the successor baseline; the history copy is provenance only.

## B4. Stop if

- A MOD PR would need to change `master-roadmap.md` before MOD-14.
- A hotfix would need a record change that cannot be declared row by row in `successor.json`.

**Owner:** msa-studio — ACCEPT — 2026-12-18.
