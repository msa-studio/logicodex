# Owner decision — LEX-HF-2 entry gate

**Decision ID:** `OD-LEX-HF2-ENTRY-01`
**Date drafted:** 2026-12-22
**Answers:** `OWNER-QUESTION-LEX-HF2-ENTRY-20261222.md`
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `72b8f97c3051b5bd15d35e4037a1e15949873cd0` (LEX-HF-1, PR #229)
**Extends:** `OD-LEX-BC-02` and `OD-MOD-BC-LEX-ALIGN-01` section B3
**Commit this file verbatim as:** `docs/governance/lex-hf2-owner-decision-entry-20261222.md`, first commit of the repair PR in section 1

## Owner approval

| Item | Owner entry |
|---|---|
| Sections 1 to 5 | **ACCEPT** |
| Status | **APPROVED AND SIGNED**, in force |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner) |
| Signature applied | 2026-12-22, 12:21 MYT (UTC+08:00), by the drafting assistant, on the Owner's explicit written instruction to add his signature to this file |
| Scope of signature | This decision only. It does not merge any PR, approve the LEX-BC RFC or authorize LEX-BC implementation. |

---

## 0. Answers

| Question | Choice |
|---|---|
| 1. Successor baseline | **A.** Repair PR first |
| 2. Place for S-1 and S-6 | **C.** `docs/architecture/stage-b-numeric-decisions.md`, no new language-reference file |
| 3. DF-9 documentation | **A**, in the same repair PR as question 1 |

One repair PR covers questions 1 and 3. HF-2 starts after it merges. HF-1 code is correct and is not reopened.

---

## 1. Repair PR: LEX-HF-1R

**Scope:** evidence and documentation only. No change to `src/`, `tests/`, `scripts/`, `dict/`, `lib/` or the harness lock.

Suggested branch: `chore/lex-hf1r-successor-baseline-20261222`, from the base above.

### 1.1 Why it is needed

`mod_bc_baseline.sh verify` fails on current `main` at `records.jsonl`. This was reproduced. HF-2 cannot separate its own changes from HF-1 changes until the baseline is correct.

### 1.2 Expected result

The review captured the records twice on the base above. Both runs were identical.

| Item | Expected |
|---|---|
| Records | 659 before and after; none added, none removed; same order |
| Changed records | **Exactly 1** |
| Changed record | Lane `ir`, `tests/fixtures/v2/bitwise.ldx`, variant `default`, target `native` |
| Cause | DF-1: `ashr` became `lshr` for a `U32` right shift |
| Old line SHA-256 | `eaa7d637ef699c1f4c7cd45e788f3dd76d74397795861cf6c1f85079ac8ac565` |
| New line SHA-256 | `91226519e637bb14a050dae08380e9d99633e8a0489e781cf72ddc281d84d7d9` |
| New `records.jsonl` SHA-256 | `f16624f6b0e0e57ac744f46f4b79b590a15358390870d5c165768e9ad0caae25` |
| New `baseline_record_sha256` | `57145495c507af231f2857f875a85d0a8b5dba31db45788e8ccd3616d9ac2f9e` |
| `corpus.json`, `env.json`, `perf.json` | Unchanged |

Line hashes are over the line without its newline. Use these values as a cross-check. Capture the records yourself; do not copy the numbers as evidence.

### 1.3 How to capture

**Do not run `mod_bc_baseline.sh record`.** It writes the current commit as `harness_revision`. The lock expects `eeb5b0c6195184262a2197217279b38ff9991405`, so `verify` would then fail with `HARNESS-DRIFT: lock`. It also measures performance again, which is not authorized.

Run the capture test directly, twice, into two scratch directories, with the pinned LLVM environment:

```bash
export LC_ALL=C LANG=C TZ=UTC NO_COLOR=1 MOD_BC_MODE=verify
export MOD_BC_SOURCE_REV=d5e54ddc13197899c8f5d3f59571ba29d7f8ae48
export MOD_BC_HARNESS_REV=eeb5b0c6195184262a2197217279b38ff9991405
MOD_BC_OUTPUT=<scratch>/run1/records.jsonl \
  cargo test --locked --test mod_bc_equivalence -- --ignored mod_bc_capture
```

Then follow B3 steps 4 to 7:

- Copy only `records.jsonl` into `research/mod_bc/baseline/`.
- Regenerate `digest.json` with the unchanged `digest_json` code.

### 1.4 History folder: smaller than B3 step 1

B3 step 1 copies all five members. `corpus.json` alone is 15,624 lines and did not change. For LEX-HF-1, HF-2 and HF-3, `research/mod_bc/baseline-history/<LEX-HF-n>/` contains:

- the old copy of each member that **changes** (here `records.jsonl` and `digest.json`);
- `SHA256SUMS` with the old hashes of **all five** members;
- `successor.json`, as B3 step 2 defines it, plus the commit where the unchanged members can be read.

For HF-1 the folder is `LEX-HF-1/`, that commit is `06516d0` (write the full SHA), and the hotfix merge commit is `72b8f97c3051b5bd15d35e4037a1e15949873cd0`.

### 1.5 DF-9 documentation

This was required. `OD-LEX-BC-02` section 5 says so; section 2.2 does not repeat it. In `docs/architecture/result-option-foundation.md`, under "Honest limitations of this encoding", replace the first bullet with:

> - **DF-9, known defect.** The payload is effectively 63-bit because of the shift. Values from -2^62 to 2^62 - 1 round-trip. Values outside that range, for example 2^62, `I64` `MAX` and `I64` `MIN`, come back changed, with no diagnostic. This affects `Option<I64>` and `Result<I64, I64>` only.
> - `Option<I64>` and `Result<I64, I64>` are also accepted where `I64` is expected, and the reverse, without a diagnostic.
> - The fix is planned for LEX-BC after module completeness (FUT-26 with FUT-27, `OD-LEX-BC-02` section 5). Until then, do not publish a library function that returns a full-range `I64` in these types.

The behaviour in the first two bullets was reproduced on the base commit, including both ends of the range and both conversion directions for each type.

### 1.6 Commits and acceptance

1. `docs(lex-hf1r): record owner decision OD-LEX-HF2-ENTRY-01`
2. `chore(mod-bc): successor baseline for LEX-HF-1 (OD-MOD-BC-LEX-ALIGN-01 §B3)`
3. `docs(lex-hf1r): record DF-9 limits in the result/option foundation`

Add one `CHANGELOG.md` line in commit 2: a compatibility delta for DF-1, one record.

- `mod_bc_baseline.sh verify` gives PASS on the committed branch.
- `make quick` and `make integrity` pass.
- The PR body states that PR #229 merged without the B3 record and without the section 5 documentation, and that this PR repairs both.
- Use `size-exception` if the size check asks for it.

---

## 2. S-1 and S-6

Record them in `docs/architecture/stage-b-numeric-decisions.md`, in the same amendment section as S-2 to S-4, in the HF-2 PR.

- Title the section `Amendment: expression semantics (OD-LEX-BC-02)`.
- State all six rules, S-1 to S-6, so one place is complete. Name `OD-LEX-BC-02` section 3 as the authority.
- Leave the NU-4 table row as it is, and add a pointer from it to the amendment.
- Do not create `docs/language/reference.md`, and do not change `current-authority.md`.

**Reason.** `current-authority.md` already names this file for numerics. A new canonical language reference is a new authority document. It needs its own scope and registration, which a hotfix should not decide. The LEX-BC RFC will propose whether to create one; add that item to the RFC outline.

This waives the separate language-reference requirement in `OD-LEX-BC-02` section 2.3 for HF-2 only.

---

## 3. HF-2 and HF-3 from here

- Rebase the preserved HF-2 worktree onto `main` after LEX-HF-1R merges. Nothing else in `OD-LEX-BC-02` section 2.3 or section 3 changes.
- **The successor baseline goes inside the hotfix PR**, as B3 step 6 says. A separate repair PR is not a pattern to repeat.
- `mod_bc_baseline.sh verify` must pass on the branch before "ready for owner review", with its output in the PR body. No file in `.github/workflows/` runs it, so green CI does not prove it.
- For HF-2, start from the corpus list in `OD-LEX-BC-02` section 2.1. Changes should appear in the `ir` lane, and possibly `nm`. **If a `run` record changes its output or exit code, or an existing `check` record changes its result, stop and ask.**

---

## 4. What Awang may do now

Open LEX-HF-1R now. After it merges: start HF-2 with the failing-test commit. The HF-2 worktree and probe archive stay as they are until then. The archive hash in the question is correct.

## 5. Stop conditions

- The capture shows any changed record other than the one in 1.2.
- The two capture runs differ.
- `verify` fails after the successor is written.
- A locked harness file would need a change.

---

## Evidence for this decision

Checked on 2026-12-22 on hosted Linux x86_64, LLVM 23.1.7, Rust 1.100.0:

- `verify` on `72b8f97`: FAIL, `records.jsonl differs from baseline`.
- Trial of 1.3 in a scratch clone with a full five-member history copy: `verify` PASS. The authority, version-hygiene, lifecycle, architecture-control and whitespace checks gave no error. The smaller folder in 1.4 was not tried separately.
- HF-1 behaviour: every `J*`, `G05` to `G07` and `Q_*` probe gives the intended result. Against the mathematical model, every wrong result that remains for `U64` is a shift count of 64 or more. That, the narrow-type shift results and the `I64` crash are HF-2 scope.
- Not run for this decision: `make integrity`, hosted CI.

*End of decision.*
