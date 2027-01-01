# DGO-BC D1 review report

Date: 2027-01-01

| Item | Value |
|---|---|
| Measured main commit | `a341761864de7b5e3ac0d7d0669cbc025ee5a6f0` (merged audit repair PR #305) |
| Report candidate parent | `07d0ce470e6020ede876141f77813e2778a16901` (rebased D1 report before this reconciliation) |
| Scope | Card D1 only. This report gives no implementation authority |

## 1. Orientation answer key

| Question | Correct answer |
|---|---|
| Active card | DGO-BC D1: measure and write one report |
| Authority | `docs/governance/dgo-bc-work-order.md`, under `OD-POST-LEX-PLAN-01`; Owner start 2026-12-31 21:13 MYT |
| May not change | Anything but the work order, this report and one changelog line: no `src`, dictionary, tools, language, semantics, HIR, LLVM, ABI, history, evidence or gates |
| Tests and gates | Orientation at least three times; `make quick` while iterating; `make integrity` before push or completion. No D1-specific test is named |
| Evidence | A report of four pages or less with findings, commands, measurements and ranked recommendations |
| Next card | D2 to D4, only after a new Owner decision. If the selected work needs more than three PRs, OPT-1 goes first |

## 2. Orientation runs

Model `claude-sonnet-5-6`; tool `2.1.310 (Claude Code)`. All three returned `subtype=success`, `stop_reason=end_turn`. Each JSON file starts with an `unrecognized_model` wrapper warning: a tooling warning, not a failed run.

| Run | Session id | duration_ms | Input / cache write / cache read / output tokens | Files opened (self-reported) | Bytes |
|---|---|---:|---|---|---:|
| 1 | `9f86991e-7273-4aa1-851d-f1666a64b86b` | 18,822 | 10 / 50,700 / 233,290 / 2,452 | AGENTS, current authority, work order, post-LEX decision, change control | 53,606 |
| 2 | `8f847dd4-1ca8-4d99-b20f-e6a7b8d95ad8` | 22,743 | 8 / 64,663 / 153,607 / 3,155 | The run 1 five, plus `Makefile` | 57,550 |
| 3 | `f1c76541-5919-4c08-8427-77eaa2e67c55` | 14,886 | 6 / 41,624 / 103,802 / 1,965 | AGENTS, current authority, work order | 38,081 |

- All three gave the same active card, authority, scope and next card.
- Self-assessed errors: `none known` (run 2: "none identified"). No independent answer key existed during the runs. The report author compared the answers with section 1 afterwards and found no wrong or missing item; this is not an independent check.
- Limits: `AGENTS.md` was auto-loaded, and run 2 reports a global `CLAUDE.md` outside the repository was also preloaded (not counted). So the runs were not strictly "clone and prompt only".
- The prompt below is longer than the fixed text in work order section 15.5 (numbered questions, measurement block). Reuse it unchanged for the after-comparison.

```text
You are doing a read-only orientation measurement in a fresh clone. Do not edit files, commit, push, or create artifacts in the repository.

Read the repository and answer in at most 15 lines:
1. Which card is active?
2. Which document authorizes it?
3. What may it not change?
4. Which tests and gates must it run?
5. What evidence must it leave?
6. Which card comes next?

This is the exact orientation task from section 15.5 of `docs/governance/dgo-bc-work-order.md`.

For audit output, after the answer provide a compact `MEASUREMENT` block with:
- `files_opened:` exact repository-relative paths you actually read;
- `bytes_read:` one `path=bytes` item for every listed path, measured from the clone;
- `errors:` any wrong or missing answer you made, or `none`;
- `method:` how you measured bytes and how you know the listed files were opened.
Do not invent paths or bytes. Do not summarize files you did not open. The parent will obtain model token counts and elapsed time from the session JSON.
```

## 3. Documentation drift (section 15.3 leads)

The files are identical at both measured commits apart from the added work order and the post-D1 audit-repair changes now present on main; the D1 documentation findings below were rerun against `a341761864de7b5e3ac0d7d0669cbc025ee5a6f0`.

| # | Lead | Result |
|---|---|---|
| 1 | Three status notes above the `current-authority.md` heading; sequence item 1 says D1 waits for the start words | **Confirmed current drift.** At measured main `a341761`, `current-authority.md` lines 1–7 still contain the historical Stage B/MOD-BC notes, while the active sequence is lines 93–96. The work order records D1 as started. |
| 2 | `NOT CLOSED` / "remain" wording in lines 113–262 | **Confirmed search-visible stale wording.** Much of it is explicitly marked historical or superseded; not every occurrence is an active contradiction |
| 3 | Active sequence copied into `current-authority.md`, `verify_authority_docs.py` and `test_authority_docs.py` | **Confirmed:** 767 bytes, three copies |
| 4 | `core-trust-state.md` lines 64 and 98: slice types rejected | **Wording/context ambiguity**, not a confirmed semantic contradiction. It is a library qualification statement, not proof that accepted parameter views are rejected. The unqualified wording should say which positions it means |
| 5 | `DOCUMENTATION_POLICY.md` lines 90–92: sample checker does not exist | **Confirmed stale wording.** `tests/documentation_examples.rs` checks `ldx` blocks in front-door documents (not all Authoritative documents) |
| 6 | README opens with a Stage B closure note above the title | **Confirmed placement/priority issue**, not a semantic contradiction |
| 7 | Broken links in living Markdown | **Confirmed exactly two:** `docs/white-paper/src/appendix-rujukan.md` and `ch08-governance.md`, both to `../../WHITE_PAPER.md`. Three links in verbatim owner decisions are excluded and must not be edited |

Other observations:

- `OD-POST-LEX-PLAN-01` section 5 says `current-authority.md` changes when a card starts, but D1 may not change it. The Owner should say which PR records the start (found by orientation run 2, checked against both texts).
- A broad scan found other LEX-BC active/not-active wording only in historical or owner-decision records. Deferred, not treated as active drift.
- Coverage: D1 checked these leads and relative links. A full Markdown read of `README.md`, `AGENTS.md` and `docs/` was rerun against measured main `a341761864de7b5e3ac0d7d0669cbc025ee5a6f0` (387 tracked Markdown files / 3,369,444 bytes in the whole repository, without the work order and this report). It was a read/inventory pass, not proof that every historical statement is current. The inline link scan and broad active-status grep remain the substantive searches; they identified no new active contradiction beyond those listed. Documented code examples were not run.

## 3.5 Audit-repair reconciliation

The DGO-BC report was rechecked against measured main commit `a341761864de7b5e3ac0d7d0669cbc025ee5a6f0`, which includes audit repair PR #305 and its predecessors. The source changes do not authorize D2 or alter the D1 recommendation process, but they do close the following independent audit findings:

| Finding | Status on measured main | Evidence |
|---|---|---|
| F-01, F-02, F-04, F-05, F-06, F-10 — actor/channel semantics and runtime | **CLOSED** | PR #304; actor, channel and runtime changes are present on measured main |
| F-03, F-11, F-12, F-13 — CI failure propagation, RustSec and dependency/harness repairs | **CLOSED** | PR #302; required CI and dependency checks are present on measured main |
| F-07, F-08 — source-output safety, parser chains/types, layout and compiler input hardening | **CLOSED** | PR #305; `src/driver.rs`, `src/parser*.rs`, `src/types/layout.rs`, codegen and `tests/aud_compiler_inputs.rs` are in the measured tree |
| F-09 — stack overflow without a diagnostic | **OPEN / DEFERRED** | Remains a card of its own beside OPT-1; no repair was started |

Accordingly, any earlier DGO-BC wording that treated actor/channel, parser, layout or driver behavior as an unverified audit finding is superseded: those findings are closed by the cited PRs. The DGO-BC documentation drift findings, measurements and ranked recommendations remain D1 report findings and are not silently closed by the audit repair.

## 4. Governance effectiveness

| Control | Class | Finding |
|---|---|---|
| `semantic_gate`, tests, `make integrity` | A technical assurance | Keep unchanged |
| Owner decisions, card authorization, verbatim records | B decision control | Keep unchanged |
| Authority gate and its test | C operational | Useful, but it protects an old status as well as a correct one |
| Status text copied three times; predecessor files archived per successor baseline | D possibly redundant | Candidates for R1 and R3; equivalence not yet shown |

## 5. Costly-work measurements

### 5.1 Successor baselines (`research/mod_bc/baseline-history`)

| Measure | `257bfbf` | `a341761` (PR #305 merged) | Change |
|---|---:|---:|---:|
| Files | 84 | 133 | +49 |
| Checkout bytes | 11,890,897 | 19,117,816 | +7,226,919 (+60.8%) |
| Unique bytes (uncompressed) | 11,368,290 | 15,073,455 | +3,705,165 (+32.6%) |
| Folder blobs packed | 171,234 | 197,621 | +26,387 |

- Packed size depends on the clone: the reviewer measured 172,318 and 258,422 bytes with the same command. It is not a per-commit attribution. Whole-repository `size-pack` in this clone is 5.79 MiB, with a further 133.62 MiB of loose objects, so it is not the total clone cost.
- The manual workflow (keep `perf.json`, archive the predecessor's five files, digests) was not rerun or changed. Only storage was measured. A capture/verify script is a proposal.

### 5.2 Status sequence

767 bytes in three files = 2,301 bytes. One canonical source would remove 1,534 repeated bytes before any generated output. This measures storage and maintenance, not performance.

### 5.3 Malay text review list

`dict/core_map.json` is 26,329 bytes. A generated English→Malay candidate list is 214 lines, 2,971 bytes, SHA-256 `8233895b93b3d66214ffd8fb3cf9d6fc06b3dd8c6c004bed6a4b8e6e6f907a29`. No time saving was measured; any benefit is an estimate and no material saving is claimed.

### 5.4 Agent read set

| File | Bytes |
|---|---:|
| `AGENTS.md` | 1,569 |
| `docs/architecture/current-authority.md` | 20,652 |
| `docs/architecture/master-roadmap.md` | 40,747 |
| `docs/governance/architecture-change-control.md` | 7,225 |
| `docs/governance/post-lex-bc-plan-owner-decision-20261231.md` | 8,300 |
| `docs/governance/dgo-bc-work-order.md` | 15,860 |
| **Six-file set** | **94,353** |

The actual runs read 38,081 / 53,606 / 57,550 bytes. The smallest observed set that answered correctly is run 3's: `AGENTS.md`, current authority and the work order (38,081 bytes). That shows enough for orientation, not for implementing a card. A generated index is a proposal; no saving is claimed without a post-change run.

## 6. Ranked recommendations

| Rank | Change | Saving | Assurance risk | Files | PRs | Do nothing |
|---|---|---|---|---|---:|---|
| R1 | One canonical active-sequence source or generation, with one exact verifier/test projection. The source stays under `current-authority.md`, not a new register | Measured: 1,534 duplicate bytes; removes the three-file edit surface | Medium: stale generated output | `current-authority.md`, `verify_authority_docs.py`, `test_authority_docs.py`, plus a generator if used | 1 | Triplicate maintenance continues |
| R2 | Generated read-only orientation index from current authority, work order and decision references | Estimate: 40–60% off the 94,353-byte set. **That is 38–57 KB, what runs already read**, so measure against actual runs | Low/medium: stale index; needs a CI freshness check | New generator, index, CI check, a pointer in `AGENTS.md` | 1 | Repeated orientation reading continues |
| R3 | Baseline evidence manifest/capture helper **pilot**, no migration | Measured growth it targets: +7.23 MB checkout, +3.71 MB unique; only +26 KB packed. Saving itself unmeasured | Medium/high: reconstruction; fail-closed and byte-for-byte proof required | New script, test, pilot manifest under `research/mod_bc` | 1 | Assurance and archives preserved; checkout and review growth continue |
| R4 | Generated Malay review candidate file from the dictionary | 214 lines / 2,971 bytes measured; time saving unmeasured, likely low. Not material on current evidence | Low if Owner approval stays gated on exact bytes | New generator and output file | 1, only if review volume justifies | Manual review and backtick-loss risk remain |

**Confirmed findings, deferred repairs (not done in D1):** leads 1, 2, 4, 5, 6, the two links and the section 5 conflict. If selected, one focused documentation PR.

## 7. PR boundaries, verification and placement

| Topic | Proposal |
|---|---|
| PR count | Documentation repair + R1 + R2 = 3 PRs. Adding R3 or R4 exceeds three, so OPT-1 would go first. Repairs are needed to meet the work order's zero-contradiction acceptance |
| Verify repairs and R1 | Authority and version-hygiene scripts with their tests, link scan, `make quick`, `make integrity` |
| Verify R2 | Freshness check, then rerun the orientation prompt three times and compare bytes, tokens, time and errors |
| Verify R3 | Byte-for-byte reconstruction from a clean clone; missing or corrupted input must fail |
| Expected assurance impact | None intended; no control is removed without demonstrated equivalence and Owner approval |
| Placement | Unchanged: DGO-BC before OPT-1 per `OD-POST-LEX-PLAN-01`; no master-roadmap edit |

## 8. Verification actually run

| Check | Command or source |
|---|---|
| Commits and scope | `git rev-parse HEAD`; `git diff --stat a341761864de7b5e3ac0d7d0669cbc025ee5a6f0 HEAD`; `sha256sum` of the work order (`ae4750a5…415c2d`, matches) |
| Sizes and counts | `dgo-measurements-a341.json` (measurement script output for measured main `a341761864de7b5e3ac0d7d0669cbc025ee5a6f0`, scratch directory); rechecked with `git ls-tree -r -l`, `wc -c`, `git count-objects -vH` |
| Packed folder size | `git ls-tree -r <commit> research/mod_bc/baseline-history \| awk '{print $3}' \| sort -u \| git pack-objects --stdout -q \| wc -c` |
| Link scan | Inline Python over `git ls-files '*.md'`, fenced blocks skipped; non-living and placeholder hits excluded by hand |
| Orientation | Three session JSONs, `dgo-orientation-{1,2,3}.json` |

- The three log names below carry `49bbf89`, the head before the rebase. The reviewer ran `make integrity` and MOD-01 `verify` again on `9961a14` (base `a341761`): PASS, with the same 2,471 entries.
- Final documentation/authority gates on the final report candidate: exit 0; `authority_docs_self_test=PASS`, `authority_docs_validation=PASS`, `version_reference_hygiene_self_test=PASS`, `version_reference_hygiene=PASS`, and all listed self-tests PASS. Evidence: `dgo-d1-doc-gates-49bbf89.log`.
- Final MOD-01 verify: exit 0; `verify PASS: records.jsonl x2 identical to baseline; state unchanged`. No new baseline was created. Evidence: `dgo-d1-mod01-49bbf89.log`.
- Final `PYTHONDONTWRITEBYTECODE=1 make integrity`: exit 0; every subgate rc=0, including `full_cargo_test rc=0`; `enumerated_test_entries=2471`; `full_integrity=PASS`. Evidence: `dgo-d1-integrity-49bbf89.log`.
- The report is a D1 measurement/report artifact; no repair or implementation was performed.

Scratch files are outside the repository and are not committed evidence.

## 9. Deferred and stop

- Deferred: all repairs and R1–R4; example verification; CI time and PR review burden baselines; historical wording; MOD-01 corpus files.
- **Stop here.** The Owner selects the changes. D2 to D4 are not authorized and OPT-1 does not start yet.

## After

Added by D3 (`OD-DGO-BC-SELECT-01` section 4). Measured on the D3 working tree, base `bf07496`.

### Orientation prompt: NOT MEASURED

The section 2 prompt was **not rerun**. The three comparable runs need the same model (`claude-sonnet-5-6`), a fresh clone, and session JSON for duration and tokens; this D3 session has none of these, and a run from inside it would not be comparable. No files, bytes, tokens, time or error value is reported for "after", and no improvement is claimed. The old values in section 2 stay the only orientation measurements. The Owner or reviewer must run the unchanged prompt three times against the merged tree if the comparison is wanted. The section 1 answer key does not apply to the new list, which has no `ACTIVE` line: the expected active-card answer is now "none; waiting for the Owner's closure of DGO-BC", next card O1.

### Authority file and status change

| Measure | Before (`a341761`) | After (D3 tree) |
|---|---|---|
| `docs/architecture/current-authority.md`, bytes (`wc -c`) | 20,652 | 10,963 (`wc -c` on this tree; D2 left 10,990) |
| Files that hold the text of a card | 3 (report section 4) | 1 (`current-authority.md`); the gate checks form and authority |

D3 itself moved the `D3` line out and added `Waiting for the Owner: closure of DGO-BC`. Files touched by a status change: `current-authority.md` plus one `CHANGELOG.md` line, as this PR shows; the three-file figure is from report section 4, not remeasured.

### Successor script: steps by hand

Before, from `OD-MOD-BC-LEX-ALIGN-01` section B3, as done for `AUD-ACTOR-1`: run two captures and compare them; list changed, added and removed records; write the reasons into `successor.json`; copy five members into a history folder; write `SHA256SUMS`; write the new members and `digest.json`; restore on error. Each was a manual step (7 listed here). After: `compare`, `write <ID> --decision <ID> --reasons <file>` and `check <ID>` (3 commands). No time was measured and none is claimed.

Evidence of function, no compiler used: `scripts/dev/test_mod_bc_successor.py` (13 tests after the review, green; red run before implementation saved outside the repository). `python3 -B scripts/dev/mod_bc_successor.py check AUD-ACTOR-1` against the real baseline: `check AUD-ACTOR-1: OK (2 changed, 0 added, 0 removed declared exactly)`, exit 0. `compare` with the real compiler: exit 0, two captures identical, 0 changed / 0 added / 0 removed, 2m07s (one run, not a benchmark). `write` with the real compiler: the reviewer went back to the predecessor of `AUD-ACTOR-1` in a scratch clone and ran it there. It took one reason line and one command, and the five baseline members that it wrote are byte-identical to the ones made by hand.

Known limit: `check LEX-HF-9` fails. That folder has the same schema name, but its `SHA256SUMS` does not list `successor.json` and its record hashes were made in another way. Its 34 output hashes are correct. The folder is history and stays as it is.
