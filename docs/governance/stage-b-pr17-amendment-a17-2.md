# Logicodex Stage B — Amendment A17-2: PR-17 size exception, `--grant` scope, evidence artifact

**Date:** 2026-12-03
**Repository:** `msa-studio/logicodex`
**Baseline:** `origin/main` `2ad6e41` (no merges since). PR-17 branch head after cleanup: `09b3a2a` (18 files, 3,402 changed lines).
**Commit as:** `docs/governance/stage-b-pr17-amendment-a17-2.md` on the PR-17 branch (next commit)
**PR order:** unchanged.
**Status:** OWNER DECISION — effective when committed or handed to the agent by the owner.

---

## 1. Decision A17-2.1 — Size exception approved

PR-17 is approved as one large PR (q = 3.155; 9 source-related files; ~1,893 source lines added). Reason: the gate, intrinsics, syscall lowering and their tests form one responsibility (hosted I/O with its safety gate); splitting it would land intrinsics without their gate, which A17-1 §3 rejects.

Conditions (AUD-1 §3.1):

1. Two independent reviews: done; both findings sets must be resolved before push (scope cleanup `09b3a2a` resolves finding 1; A17-2.2 resolves finding 2; A17-2.3 resolves finding 3).
2. PR body states: single responsibility; duplicated logic found/removed (or "none found"); workarounds with defect ID and owning PR (or "none").
3. `make quick` and `make integrity` re-run **after** `09b3a2a` and after the A17-2 commits, with PyYAML installed; outputs pasted.
4. Merge only with `Check waivers:` lines for any red check (A17-1 §6.2); never with a pending check.

---

## 2. Decision A17-2.2 — `--grant` applies to `check` and `compile` only; no `run` in PR-17

**Decision: do not add a `run` subcommand in PR-17.** Amend A17-1 §2.3 and §5 test 2: `--grant` is supported on `check` and `compile`. The A17-1 mention of `run` was a planning error: the CLI has `logo`, `compile`, `check`, `v130-check` and `tokens` (`src/main.rs:139-200`); there is no `run`.

**Why not add `run` now:**

- **It adds nothing to the safety model.** Grants are a **compile-time authorization** checked by `semantic_gate`. A compiled executable performs no grant check at run time; running it is ordinary process execution. A `run` command would only be "compile, then execute" convenience.
- **Scope and authority.** A new subcommand is new CLI surface that PR-22/CPB-3 would then have to freeze. It belongs with the developer-tooling work, not with I/O.
- **Nothing in Stage B needs it.** Tests and the exit proof (PR-28) compile and then execute the binary; the native test framework (PR-23) adds its own `test` subcommand that builds and runs.

**Consequences:**

- **Honest wording required** in RFC-B-IO IO-1 (PR-17 already edits it) and in the `--grant` help text: *"Grants authorize I/O at compile time. They are not a runtime sandbox: a compiled program performs the I/O its source contains."*
- **PR-23 (native test framework)** must accept `--grant` and read the manifest `[capabilities]` for the tests it builds, with the same defaults (scope addition to PR-23).
- A `run` subcommand is recorded as **FUT-36** (Stage C developer tooling). If the owner later wants it in Stage B, it goes into PR-23 by amendment, not PR-17.

---

## 3. Decision A17-2.3 — Committed evidence artifact

Durable evidence is needed for the closure records (PR-29/PR-30), which must link to repository artifacts rather than only PR text.

- Add `research/prototypes/std_io_evidence/` with:
  - `run_evidence.sh` (or `.py`): builds the fixtures, runs each I/O scenario natively, records command, exit code, stdout/stderr hash, and `nm -u` results; deterministic (no timestamps, sorted keys).
  - `evidence.json`: output of one run at the PR-17 head.
  - `README.md`: what each scenario proves, how to re-run.
- Scenarios: every IO-4 intrinsic success path; each `IoError` produced; target rejection (freestanding); capability denied and granted (flag and manifest); EINTR retry unit result; short-write loop; invalid UTF-8; capacity N and N+1; FD cleanup; freestanding `nm -u` empty; hosted undefined symbols unchanged.
- This directory is a scope addition to PR-17 (research files only; not counted in source size).

---

## 4. Updated PR-17 file scope (A17-1 + A17-2)

A17-1 §4 list, minus `CHANGELOG.md` and `docs/architecture/current-authority.md` (removed in `09b3a2a`), plus:

| File | Allowed by |
|---|---|
| `docs/governance/stage-b-pr17-amendment-a17-2.md` | A17-2 |
| `research/prototypes/std_io_evidence/*` | A17-2.3 |
| `docs/architecture/rfc-stage-b-io.md` (IO-1 wording: `check`/`compile`; compile-time authorization note) | A17-1 §2.5 + A17-2.2 |

`CHANGELOG.md` and `current-authority.md` updates for PR-17 are deferred to the next docs-bearing PR (PR-22 or PR-30), which must mention PR-17.

---

## 5. Push checklist

- [ ] Commit this amendment.
- [ ] Update IO-1 wording and `--grant` help text (A17-2.2).
- [ ] Add evidence directory and run it (A17-2.3).
- [ ] Re-run full suite, I/O suite, `make quick`, `make integrity` (PyYAML installed); paste outputs.
- [ ] Ask both reviewers to confirm their blocking findings are resolved (short re-review of `09b3a2a..HEAD`).
- [ ] Push and open PR-17 with: entry gate line, size-exception reference (A17-2.1), `MECHANICAL` list, evidence summary, `Not claimed: MEM-B closed, Stage B closed`.
- [ ] Merge only on owner instruction, with `Check waivers:` for any red check.

---

## 6. Future register addition

| ID | Item | Trigger | Target |
|---|---|---|---|
| FUT-36 | `logicodex run` (compile-and-execute convenience), honouring `--grant` and manifest grants | Developer tooling needs | C (or PR-23 by amendment) |
