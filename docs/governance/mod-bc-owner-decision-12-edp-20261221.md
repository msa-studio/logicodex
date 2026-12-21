# Owner decision — MOD-12 Stage 2 EDP: approved with conditions

**Decision ID:** `OD-MOD-BC-12-EDP-01` (approves `MOD-12-EDP.md`, draft on `676be8b`, under `OD-MOD-BC-12-TARGET-01` §4)
**Date:** 2026-12-21
**Owner:** GitHub account `msa-studio` (main admin; earlier records signed `adyabd79` are the same owner) — **ACCEPT WITH CONDITIONS**
**Addressed to:** implementation agent (Awang)
**Base checked:** `origin/main` = `b02f55f`. Branch `676be8b` was reviewed from the EDP text; it is not pushed.

**Commit as:**

- this file → `docs/governance/mod-bc-owner-decision-12-edp-20261221.md`;
- the EDP verbatim → `docs/governance/mod-bc-12-edp-20261221.md`.

Both go in one `docs:` commit, the first Stage 2 commit. This answers your A6: the EDP is archived, because this approval refers to it by section.

---

## 1. Review findings (owner side)

1. **The design is sound:** enum and `match`, selection logic moved unchanged, generic code left in place, error texts byte-identical, `tests.rs` byte-identical, and every new item within `pub(in crate::codegen)`.

2. **There is a visibility widening the EDP does not list.** The Linux failure body you move (`failure.rs` lines 134–246 on `b02f55f`) calls `failure.code()` and `failure.record_global_name()`. On `main` both are **private** methods of `RuntimeFailure` (`failure.rs` lines 15 and 35), with reach `crate::codegen::failure`. Calling them from `target::linux_x86_64` needs `pub(super)` on both, which means `crate::codegen`. §2 item 2 approves exactly these two. Any **other** widening that compiling reveals is a stop.

3. **The counts are consistent.** The `counts.per_file` deltas in §4.3 balance: −14 / +14, total 508.

4. **Comments in the scan.** The scan reads raw text, so comment lines carrying tokens count. Any comment in `failure.rs`, `io.rs`, `text.rs` or the coordinator that names a token and is not part of a moved block must be listed in the PR body (old → new). Such a comment may only move with its code, or be reworded **without** touching any message string. If reaching 0 needs a change to any non-comment line outside the EDP §2 tables, stop.

5. **The test count.** `enumerated_test_entries=656` in `current-authority.md` (line 124), `master-roadmap.md` (line 64) and `master-roadmap-addendum-01.md` (line 50) is **historical closure evidence** for Stage B. No gate compares against it, so a new count is fine. **Do not edit those lines.**

## 2. Answers

1. **Q1 — delegation: approved.** The non-Linux arms delegate to the Linux emitters for syscall numbers, the syscall helper body and print write, and `emit_failure_body` sends every non-freestanding arm to Linux. This preserves today's behaviour exactly, which is the requirement; new `Err` arms would change behaviour. Each delegating arm carries a one-line comment in `target/mod.rs` saying it is unreachable behind `semantic_gate` or the `Native` check, and why. Comments inside `target/` are not scanned.

2. **Q2 — the glob: approved.** Use `#[cfg(test)] use target::linux_x86_64::*;` in the coordinator. After Stage 2, only the four syscall constants used by the cross-check test may be `pub(in crate::codegen)` in `linux_x86_64.rs`. Everything else there stays `pub(super)` or private, so the glob imports exactly those four names.

   **Additionally approved:** `pub(super)` on `RuntimeFailure::code` and `RuntimeFailure::record_global_name` (§1 item 2).

3. **Q3 — `wasm.rs`: keep it** as a doc-comment-only file, with `mod wasm;`.

4. **Q4 — deletion approved, in its own commit.** `edit(mod-12): drop stale codegen banner and empty impl` deletes exactly:
   - the stale block-2 banner comment;
   - the empty `impl<'ctx> LlvmCompiler<'ctx> {}`;
   - their blank separators (13 lines).

   Gate: `git diff --numstat` shows `0	13	src/codegen.rs`, and every deleted line is a comment line, a blank line, or the two lines of the empty impl. This closes that MOD-13 cleanup item; note it in the PR body.

5. **Q5 — metadata.**
   - (a) **§4.1 approved:** exactly these 12 `anchor.function` and file changes, with `key`, `class`, `text`, `text_anchor` and `ordinal` unchanged.
   - **§4.2 approved** under the standing rule. Stage 1 should already have refreshed it; my Stage 1 acceptance did not list `nr3_enforcement`, which was my omission. Run `nr3_enforcement` at `676be8b` and record whether it fails. Either way, the final HEAD must pass.
   - (b) `scope_files` and `counts.per_file` are in scope. Add `wasm.rs` only if the tests require it.
   - (c) The test-count shift is accepted (§1 item 5).

6. **Q6 — QEMU:** the canonical run is **`make boot-e2e`**. It builds and boots `examples/freestanding/showcase.ldx`, then checks the serial output `10 20 55 17 36`, `QEMU_EXIT_CODE=33` and the `Logicodex` marker. Also run `make boot`.
   - Run both at `676be8b` and at the Stage 2 HEAD, and record both logs.
   - If `qemu-system-x86_64` is missing in WSL, installing the distribution package (`qemu-system-x86`) is allowed: it is an environment change, not a repository change.
   - If QEMU cannot run at all, stop and say so. The card requires this evidence.

7. **Q7 — confirmed.** `IndexFailureAction`, `index_failure_action` and `runtime_failure_action` stay as the stable seam for the rest of MOD-BC. Folding them into `TargetPolicy` later needs its own owner decision, after MOD-14.

## 3. Additional condition: moved-body evidence

For each emitter body moved into `target/`:

- `freestanding::emit_failure_body`;
- `linux_x86_64::emit_failure_body`;
- `linux_x86_64::emit_syscall_helper_body`;
- `linux_x86_64::emit_print_write`;

include in the PR body a normalized diff between the old block on `676be8b` and the new body. Normalization may rename only `self` → `c` or `this` → `c`, and drop the surrounding `if`/`else` and closure wrapper. Every other token must match. Any difference beyond that list is a stop.

## 4. Commit shape (replaces EDP §10)

1. `docs:` — this file and the EDP, verbatim.
2. `edit(mod-12): add TargetPolicy and move Linux emitters into target/` — EDP §1–§3, plus §2 Q2 here.
3. `edit(mod-12): drop stale codegen banner and empty impl` — §2 Q4.
4. `docs(mod-12): refresh classification anchors for target policy` — EDP §4, under §2 Q5.
5. `test(mod-12): add codegen target policy source scan` — EDP §5.
6. No CHANGELOG entry and no `current-authority.md` edit, consistent with MOD-06 to MOD-11, none of which touched `CHANGELOG.md`.

## 5. Acceptance (final HEAD)

Everything in EDP §6, plus:

- `make boot-e2e` and `make boot` pass on both trees;
- the §3 moved-body diffs are in the PR body;
- `git diff 676be8b -- src/codegen/tests.rs` is empty;
- `tests/codegen_target_policy.rs` fails on `b02f55f` and passes on the HEAD (both recorded);
- `wc -l src/codegen.rs` is at most 300;
- `nr3_enforcement` and `nr3_language_catalog` pass;
- `make integrity` passes;
- external review, push, PR titled `MOD-12: …`. No merge.

**Stop if:**

- any visibility other than the approved ones must widen;
- any error or message text would change;
- IR, the equivalence records or `nm -u` differ;
- the scan cannot reach 0 within §1 item 4.

**Owner:** msa-studio — ACCEPT WITH CONDITIONS — 2026-12-21.
