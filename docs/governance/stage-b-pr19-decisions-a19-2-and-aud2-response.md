# Logicodex Stage B — A19-2 (PR-19 owner gates) and AUD-2 Response

**Date:** 2026-12-03
**Repository:** `msa-studio/logicodex`
**Baseline verified:** `origin/main` `25b0fc7` (#168). PR-19 branch `feat/stage-b-pr19-nr2-m2-20261203` is local (6 commits, 52 files, +6,731/−573); not visible to the reviewer of this document.
**Commit as:** `docs/governance/stage-b-pr19-decisions-a19-2-and-aud2-response.md` (PR-19 branch, next commit)
**PR order:** unchanged. Scope additions go to PR-19, PR-25, PR-26a, PR-26b and PR-28.
**Status:** OWNER DECISION — effective when committed or handed to the agents by the owner.

---

## Part 1 — A19-2: PR-19 owner gates

### 1.1 Malay review (38 pending templates)

**Decision:** the gate stays. PR-19 does not merge while `dict/lang/ms.review.json` is non-empty (A19-1 §2.5). To make the review possible:

1. Push the branch now and open PR-19 as a **draft PR** (owner instruction for this push; no merge). This lets the owner and reviewers read `dict/lang/ms.json` and `dict/lang/ms.review.json`.
2. The agent attaches a review table to the PR body: `key | English template | Malay draft | placeholders`, 38 rows, sorted by key.
3. The owner approves or corrects each row (in the PR or by a returned table). The agent applies corrections exactly, empties `ms.review.json`, and records the approval in `docs/governance/reviews/pr-19-malay-review.md` (owner, date, number of rows, corrections made).
4. Terminology rule for drafts and corrections: reuse words already used in `dict/lang/ms.json` (for example *Ralat*, *fail*, *jenis*, *tidak disokong*, *dijangka*, *diterima*); placeholders and code spellings (`STR[N]`, `--grant`, key names) are never translated.

### 1.2 Pinned diagnostic exceptions (two pins)

The two pins (`HIR lowering failed …` span-recovery pin; `semantic gate rejected lowered codegen input …` assignment/return pin) break because these headers were English-only and now render Malay + English (an `OUTPUT-CHANGED` item), not because their meaning changed.

**Decision: approve updating both pins**, under these conditions:

1. The English template text is **byte-identical** to the old English text, so the English line is unchanged.
2. The only output difference is the added Malay line (and line order, if the renderer prints Malay first). The updated assertion checks both lines exactly.
3. Span recovery for these cases returns the **same line/column** as at `25b0fc7`; the pin keeps asserting the span.
4. Each update is a separate commit `test: update bilingual output pin (A19-2 §1.2)` and is listed under `OUTPUT-CHANGED` with before/after.

If condition 1 or 3 cannot hold, stop and report.

### 1.3 Classification judgement calls

| Case | Agent's proposal | Decision | Reason |
|---|---|---|---|
| Output-file write failures (cannot write `.ll`/`.o`/executable) | I | **U** | User-triggerable by environment (read-only directory, missing directory, full disk); not a compiler defect. Catalog key with fields `path` and `os_error` (OS error text passed as a field, not translated) |
| LLVM module verification failure | R | **I** | Invalid IR for a checked program is a compiler defect, not an intended unsupported construct. It is shown as ICE. Any known reproducer gets a defect ID in `stage-b-known-lowering-gaps.json`; PR-25's B-Q1 property test is the systematic guard |
| Failure action unavailable on non-Linux hosted targets (D1 compile-time rejection) | R | **R, with a fixed exit path** | It is intended Stage B behaviour (D1), but today the rejection happens in codegen, so `check` accepts what `compile` rejects (B-Q1). PR-26b moves this rejection into `semantic_gate`, using the target class that PR-17 already passes in (`IoGate.target`; may be renamed to a general `TargetClass` field). After that it becomes class U and leaves the gaps file |

Rule clarified for future classification: **R** = a known, intentional "not supported in Stage B" rejection that lives in codegen; **I** = anything that indicates a compiler defect; **U** = anything the user or environment can cause.

### 1.4 Review traceability (AUD2-02, applies from PR-19 on)

Every independent review is committed as `docs/governance/reviews/pr-<nn>-review-<k>.md` with: reviewer identity, baseline SHA, head SHA reviewed, verdict, findings with file:line, disposition of each finding (fixed in commit X / accepted with reason / deferred to FUT-n), and tests re-run with output. PR-19 commits its two reviews this way. For PRs > 1,000 lines both reviews are required (AUD-1 §3.1).

### 1.5 PR-19 merge checklist

- [ ] Draft PR opened; review table posted.
- [ ] Owner Malay approval recorded; `ms.review.json` empty.
- [ ] Two pin updates per §1.2.
- [ ] Classification file updated per §1.3 (output-write → U; verification → I).
- [ ] `stage-b-known-lowering-gaps.json` entries match the R set (LG-001..LG-00n), each owned by PR-26b.
- [ ] Two review records committed (§1.4).
- [ ] Full suite, `make quick`, `make integrity` re-run after the above; outputs pasted.
- [ ] Merge on owner instruction; `Check waivers:` for any red check; no pending checks.

---

## Part 2 — Response to AUD-2

The audit's verdicts (GO; AUD-1 response ACCEPT; hosted I/O and stdlib-in-`.ldx` approach ACCEPT; no redesign; closure not yet) are accepted. Findings checked against the repository at `25b0fc7`:

| ID | Finding | Verified | Decision | Owner PR |
|---|---|---|---|---|
| AUD2-01 | #168 shows 11/13 checks | Awang reports the later PR Size Check and Policy Summary runs passed and the red entries are earlier runs; not independently verified here | Closure evidence records, per check name, the **conclusion of the latest run on the merge SHA**, with links. PR-29/PR-30 generate this table by script from the GitHub API; superseded runs are listed as superseded, not hidden | PR-29, PR-30 |
| AUD2-02 | Independent reviews not traceable | Consistent | Committed review records (§1.4) | PR-19 onward |
| AUD2-03 | `stdin_read_line` over-long line leaves the remainder for the next read | RFC-B-IO IO-4 says `Err(TooLarge)` with `buf` empty; it does not say what happens to the rest of the line | **IO-8:** on `TooLarge`, `stdin_read_line` consumes and discards the rest of the line up to and including the newline (or EOF), so the next call starts at the next line. Deterministic and safe for interactive programs. RFC-B-IO amended | PR-28 (first commit; exit proof reads from stdin) |
| AUD2-04 | Whole-file read limited by `STR[N]` ≤ 4096 | Consistent with D8/IO-4 | **IO-9 (bounded streaming without handles or heap):** add `file_read_at(path, offset: I64, UBAH buf: STR[N]) -> Result<I64, IoError>` using `open` + `pread64` + `close`. Returns bytes read (0 at end of file). If the chunk would end inside a UTF-8 scalar, it stops at the last complete scalar and returns that count, so the caller advances `offset` by the returned value; an invalid sequence → `Err(InvalidUtf8)`. Same `storage.read` grant and target rules as IO-1. Malay alias in `dict/core_map.json`; messages under NR-3 | PR-28 (exit proof processes a file larger than one buffer) |
| AUD2-05 | `path_normalize` is lexical, not a security boundary | Consistent (PA-2) | Document in `lib/std/path.std.toml` and RFC text: lexical only; no symlink resolution; must not be used as a sandbox or access-control check | PR-26b (already edits stdlib contracts) |
| AUD2-06 | NaN comparison predicates | Applies to PR-26a (not yet implemented) | **Fixed predicates:** `==` → `fcmp oeq`; `!=` → `fcmp une`; `<` → `olt`; `<=` → `ole`; `>` → `ogt`; `>=` → `oge`. Tests assert results with NaN on either side and check the predicate in IR | PR-26a |
| AUD2-07 | Boundary matrix coverage not visible | Consistent | Commit `docs/governance/stage-b-scalar-boundary-matrix.json`: rows = scalar types (`Bool`, `I8`..`U64`, `F32`, `F64`), columns = boundaries (return, parameter, call result, local, struct field, array element, `Option` payload, `Result` payload); each cell = test name or `NOT_COVERED` with reason. PR-25's B-Q1 test fails if a cell is `NOT_COVERED` without an owner-approved reason | PR-26b (create), PR-25 (enforce) |

### Additional notes

- **Size exceptions:** the blanket record `docs/governance/stage-b-size-exceptions-owner-approval.md` stands. The AUD-1 two-review rule still applies above 1,000 lines.
- **Stdlib in `.ldx` first:** confirmed as the standing approach. New library functions are written in Logicodex unless they need a capability only the compiler can provide (syscalls, layout, intrinsics). PR cards that add compiler intrinsics must state why `.ldx` is not enough.

---

## Part 3 — Scope additions summary (order unchanged)

| PR | Additions |
|---|---|
| PR-19 | Draft push; Malay review table and record; pin updates (§1.2); classification fixes (§1.3); review records (§1.4) |
| PR-25 | Enforce the scalar boundary matrix (no unexplained `NOT_COVERED`) |
| PR-26a | Fixed `fcmp` predicates and NaN tests (AUD2-06) |
| PR-26b | Move non-Linux failure-action rejection into `semantic_gate`; boundary matrix file; `path` security note |
| PR-28 | IO-8 (discard rest of over-long stdin line); IO-9 (`file_read_at`); exit proof processes a file larger than one buffer |
| PR-29 / PR-30 | Generated per-check CI evidence table at the merge SHA (AUD2-01) |

## Part 4 — Future register

| ID | Item | Trigger | Target |
|---|---|---|---|
| FUT-37 | File handles with streaming reads/writes and seek (beyond `file_read_at`) | Stage C I/O RFC | C |
| FUT-38 | Filesystem-aware path resolution (symlinks, canonical paths) for security decisions | Capability/sandbox work | C |
