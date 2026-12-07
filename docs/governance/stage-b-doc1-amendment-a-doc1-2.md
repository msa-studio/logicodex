# Logicodex Stage B — DOC-1 Owner Amendment (A-DOC1-2): LLVM patch-pin refresh inside DOC-1

**Date:** 2026-12-07
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-doc1-amendment-a-doc1-2.md` on the DOC-1 branch.
**Amends:** A-DOC1-1 file scope. Supersedes the separate TC-1 PR plan; the TC-1 technical rules are kept and applied here.
**Trigger:** PR #181 (DOC-1, head `6d10a10`). Every CI job fails at LLVM setup, because apt.llvm.org no longer serves the pinned 23.1 patch. No test code failed.

> This record names no patch numbers. "Old pin" is the exact patch the workflows pin at the branch base; "new pin" is the exact patch apt.llvm.org serves for `llvm-toolchain-noble-23` on the day of the fix. Both numbers appear only in the changed configuration files and the PR body.

## 1. Decision

1. **Fix inside #181.** Add the pin refresh as **new commits on top of `6d10a10`**. There is no new PR, no rebase, no force-push, and no rewrite of the existing DOC-1 commits. CI does not pass without the fix, so bundling it is the shortest path. This is a non-technical governance choice with no soundness effect.
2. **Keep the exact-patch policy** and the Linux/macOS same-patch release parity. Do **not** relax to a major or minor match.
3. **Refresh old pin → new pin** in:
   - `.github/workflows/ci.yml`: the `dpkg` version regex, the `llvm-config` assertions and the cache keys;
   - `.github/workflows/release.yml`: the Linux checks, the MacPorts `port_version`/`llvm_version` checks and the header comments;
   - `scripts/dev/verify_version_reference_hygiene.py`: the expected workflow lines;
   - `scripts/dev/version_reference_hygiene_runtime.py`: the comment;
   - `Makefile` and `CONTRIBUTING.md` (current-toolchain text);
   - a **new** `CHANGELOG.md` line.

   Earlier CHANGELOG entries stay as history, through the scanner's existing historical-exception mechanism, which is **not widened**.
4. **MacPorts:** if the `llvm-23` port lacks the new pin, keep the parity check unchanged and record **R-TC-1 (accepted residual)**. The release workflow then waits for MacPorts. No release is planned during Stage B.
5. **After #181 merges:** PR-26b-4 and PR-27 pick up the fix by **merging `origin/main` into their branches**, not by rebasing. Evidence hosts move to the new pin, and unmerged evidence is regenerated under it: all of PR-27's measurements and PR-26b-4's test runs.

## 2. Evidence (added to #181 PR body)

1. The served version for `llvm-23-dev`, `libclang-23-dev` and `libpolly-23-dev` (all three the same patch), and the failing log line from before the fix.
2. All CI jobs green.
3. **No behaviour drift:** full `cargo test` passes; B-Q1 counts per class, source and target identical to the PR-25 record; IR goldens unchanged; fuzz `INITED` lines match (A24-2). **Any difference is a stop.**
4. `make quick` (including `version_reference_hygiene`) and `make integrity` pass.

## 3. Scope added to DOC-1

Only the files in §1.3, plus this record. No `src/**`, `tests/**`, `Cargo.*`, `rust-toolchain.toml` or `fuzz/**` change.

## 4. Recurrence

TC-2 (an immutable toolchain source, before PR-30) is still recommended, as a research-only clarification after #181 merges. It is not authorized here.
