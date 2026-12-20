# Owner decision — MOD-08b: corrected divider-prep gate and non-compiling move run

**Decision ID:** `OD-MOD-BC-08B-DIVIDERS-02`

**Amends:**

- `OD-MOD-BC-08B-DIVIDERS-01` §2 and §3
- `OD-MOD-BC-06-LEXER-01` Q3, as applied by `OD-MOD-BC-07-IMPL-SPLIT-01` §3

**Date:** 2026-12-20
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT**
**Addressed to:** implementation agent (Awang)
**Answers:** "MOD-08b Owner Question — Divider Prep Gate Conflict"
**Branch state reported:** HEAD `12576e6`, with one uncommitted, five-blank-line edit.
**Commit this file verbatim as:** `docs/governance/mod-bc-owner-decision-08b-dividers-02-20261220.md`, as the next commit on the branch, before the preparation commit. Leave the uncommitted edit uncommitted until this file is committed.

---

## 1. Findings — both conflicts are my errors

1. **Git exit code.** With git 2.43.0, `git diff --ignore-blank-lines --exit-code` returns **1** for a blank-line-only change, even though it prints nothing. I reproduced it: `rc=1`, output 0 bytes. The gate I wrote cannot pass, so it is replaced in §2.

2. **Compile gate.** `OD-MOD-BC-08B-DIVIDERS-01` required "the tree compiles" for the preparation commit. But the sequence in its own §4 (preparation, several `move:` commits, then `wire:`) cannot compile until wiring. That sequence also conflicts with the Q3 rule of `OD-MOD-BC-06-LEXER-01` ("no two consecutive non-compiling commits"). Your seven `move:` commits from `d2e315b` onward are already such a run.

   The rule should have been amended when large splits were planned. §3 does that now. Your commits are not at fault.

## 2. Corrected preparation-commit gate (replaces `OD-MOD-BC-08B-DIVIDERS-01` §2 gate and §3 gate)

Commit the five-blank-line edit as planned: `chore(mod-08b): attach Monomorphizer section dividers`.

**Gate (show each command and its output in the PR body):**

1. `git diff --numstat PREV..HEAD` prints exactly one line: `0	5	src/hir.rs`.
2. `git diff --ignore-blank-lines PREV..HEAD | wc -c` prints `0`. Do not use `--exit-code` for this check.
3. `git diff -U0 PREV..HEAD | grep -E '^[+-]' | grep -vE '^(\+\+\+|---) '` prints exactly five lines, each consisting of `-` alone.
4. `git diff -U1 PREV..HEAD | grep -B1 -E '^-$'` shows each deleted line directly preceded by one of the five ` // ----- …` divider context lines (`declarations`, `types`, `instances`, `statements`, `expressions`).
5. `cargo fmt --check` passes.

**Compiling:** this commit is not required to compile. It falls under §3.

## 3. Non-compiling move runs (replaces Q3 of `OD-MOD-BC-06-LEXER-01` for split PRs)

A split PR may contain one or more **runs** of consecutive non-compiling commits under these conditions:

1. **Who may be in a run:** only `move:` commits and divider-prep `chore:` commits. A `wire:`, `facade:`, `fmt:`, `test:` or `tool:` commit is never inside a run.
2. **Start of a run:** the commit before the run compiles.
3. **End of a run:** a `wire:` commit, or a short sequence of `wire:` then `facade:` commits, after which the tree compiles. No other commit type may end a run.
4. **Each commit passes its own mechanical gate:**
   - `move:` commits pass the default mode with zero mismatches, on a non-empty range;
   - divider-prep commits pass §2.
5. **PR body:**
   - list every run as `first..last`, and the commit at which compiling resumes;
   - show `cargo check` failing at the last commit of each run and passing at the resume commit.
6. **The PR HEAD** compiles and passes every gate.

For MOD-08b, this makes your current state valid:

- the run starts after `62efd61`;
- if `62efd61` itself does not compile, the run starts after `44b2a0e`; check which and state it.

## 4. Sequence from here (MOD-08b)

1. `docs:` — this decision file.
2. `chore:` — divider prep (§2).
3. `move:` — generics.
4. `move:` — walker.
5. `move:` — any remaining moves.
6. `wire:` — `--wiring --surface-base PR_BASE`; the run ends here and the tree compiles.
7. `facade:` — `--facade --surface-base PR_BASE`.
8. `fmt:` — only if needed.
9. `test:`.

Acceptance stays as in `OD-MOD-BC-08B-REACH-01` §3, and is checked at PR HEAD.

Options B (a mid-run `wire:` before the preparation commit) and C (redoing the seven moves) are not needed.

**Owner:** msa-studio — ACCEPT — 2026-12-20.
