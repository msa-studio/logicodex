# Logicodex Stage B — TC-2 Owner Amendment (A-TC2-1): immutable LLVM toolchain source

**Date:** 2026-12-08
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed as `docs/governance/stage-b-tc2-amendment-a-tc2-1.md` (first commit on the TC-2 branch).
**Responds to:** `pr-tc2-clarification-llvm-toolchain-source-20261207.md`
**Supersedes:** A-TC1-1 §1.1 and A-DOC1-2 §1.2 ("exact-patch policy") for Linux CI, release and evidence hosts.
**Base:** `origin/main = b150105`. Static reading plus public LLVM release information.

> This record names no version numbers. "Pinned release" means the exact official LLVM 23.1.x release chosen in §3.1. Version strings appear only in the toolchain manifest, configuration files and the PR body.

## 1. Finding: the current pin never pinned bytes

1. CI installs LLVM from **apt.llvm.org `llvm-toolchain-noble-23`**, signed with `llvm-snapshot.gpg`. That repository is built continuously from the head of the `release/23.x` branch.
2. The CI check is `dpkg` version `=~ ^1:23\.1\.<patch>~` plus `llvm-config --version == 23.1.<patch>`. Any **snapshot** of the branch passes it, because the `~++<date>+<hash>` suffix is accepted. Different builds therefore pass as "the same patch".
3. After a release is tagged, the branch's next snapshots carry the **next** patch number before that patch is officially released. The label currently served in CI is a branch snapshot ahead of the latest official release (llvm.org schedule: that patch is due on 2026-12-15). This is why #181 broke, and it will break again about every two weeks.
4. **Consequence:** all Stage B evidence so far was produced on snapshot builds identified only by a version label. This is recorded as **R-TC-2 (provenance residual)**. It is accepted as history and closed by §4.

The research request's framing ("the 23.1.x release as served by apt") is corrected by this record. No official archive exists for a snapshot label.

## 2. Decision: Option 2, the official LLVM release archive pinned by SHA-256

- **Option 2 is approved:** official `llvm/llvm-project` GitHub release archives, verified by SHA-256, plus a one-time provenance check through the published attestation.
- **Option 1** (a container pinned by digest) and **Option 3** (an owner mirror) are not adopted now. Either may be layered on later through its own record. Option 3 becomes the fallback if an official archive is ever withdrawn or replaced.

## 3. Rules

1. **Version choice:** the **latest official 23.1.x release** whose `LLVM-<ver>-Linux-X64` archive (and, for release, the macOS archive) is published with an attestation on the day of implementation. **Never a snapshot or pre-release.** A move to a later release is a separate owner-approved bump.
2. **Single source of truth:** a new file `toolchain/llvm.lock.json` holds the version, and for each platform the asset name, URL, SHA-256 and attestation file name. CI, release, local scripts and the hygiene scanner all read or check against this file. Values are not hard-coded in several places.
3. **Install:** a new `scripts/dev/install_llvm_pinned.sh` downloads the archive, checks `sha256sum -c` (fail closed), unpacks it to a prefix (CI: `$RUNNER_TEMP/llvm`; local: `${LOGICODEX_LLVM_PREFIX:-$HOME/.local/logicodex-llvm/<ver>}`), and exports the `llvm-sys` prefix variable for the crate's LLVM feature. CI caches the archive keyed by SHA-256.
4. **Provenance:** record the result of `gh attestation verify --repo llvm/llvm-project <archive> --bundle <archive>.jsonl` once in the PR body, for each archive. CI enforces SHA-256; the attestation is the record of first trust.
5. **Contents check (research step, before switching):** the archive must provide everything the build uses today: `llvm-config`, the static libraries `llvm-sys` links (including any Polly or zstd dependency that `llvm-config --libs` or `--system-libs` reports), and every LLVM tool the workflows call (freestanding and QEMU jobs, fuzz, release). **If anything is missing, stop and report.** Do not mix in apt packages for the missing parts.
6. **apt.llvm.org removed** from `ci.yml` and the Linux part of `release.yml`. Keep the system packages that are not LLVM (`pkg-config`, `libzstd-dev`, QEMU and so on) as they are.
7. **macOS release:** use the official macOS archive of the **same** release, pinned in the same manifest. This removes the MacPorts dependency and closes **R-TC-1** (same-release parity becomes true by construction).
8. **Hygiene scanner:** replace the workflow-line constants with checks that every LLVM version, URL and SHA in the workflows and scripts equals `toolchain/llvm.lock.json`. Update `scripts/dev/test_version_reference_hygiene.py` anchors to match, with no lost mutation case: the self-test count is unchanged or explained. Keep the historical-exception mechanism exactly as it is.
9. **Lane T (OD-1.3):** the closure audit installs LLVM **only** through `install_llvm_pinned.sh` at the audited SHA.

## 4. Evidence (TC-2 PR body)

1. The release chosen and why (the latest official release with archives); the SHA-256 values; the attestation results; the archive contents check (§3.5).
2. All CI jobs green with the new install path, cold cache and warm cache.
3. **Behaviour comparison** between `main` (snapshot build) and TC-2 (official archive):
   - B-Q1 counts per class, source and target;
   - IR golden tests;
   - P0 rows;
   - the 88-cell matrix;
   - fuzz fresh-corpus `INITED` lines (A24-2);
   - the full `make integrity`.

   **Any difference is a stop.** Report it with the diff; the owner decides. Do not adjust goldens.
4. **After merge:** re-run the PR-27 harness runner under the pinned release and update `results.json` (a small follow-up research commit). Evidence hosts switch to `install_llvm_pinned.sh`. PR-28b merges `origin/main`.

## 5. File scope

- **Allowed:**
  - `toolchain/llvm.lock.json` (new);
  - `scripts/dev/install_llvm_pinned.sh` (new);
  - `.github/workflows/ci.yml` and `.github/workflows/release.yml` (LLVM install steps, cache keys and version checks only);
  - `scripts/dev/verify_version_reference_hygiene.py`, `scripts/dev/version_reference_hygiene_runtime.py` and `scripts/dev/test_version_reference_hygiene.py`;
  - `Makefile`, `CONTRIBUTING.md` and `README.md` (toolchain setup text only);
  - `CHANGELOG.md`; this record.
- **Protected:** `src/**`, `tests/**`, `Cargo.*` (including the LLVM feature selection), `rust-toolchain.toml`, `fuzz/**`, goldens, and all Stage B amendments.

## 6. Sequencing and stops

**Sequencing:** TC-2 merges **before PR-29**. PR-28b continues in parallel and merges `origin/main` after TC-2.

**Stop conditions:**

1. No official 23.1.x release has both the Linux and macOS archives with attestations.
2. The archive lacks something the build needs (§3.5).
3. Any behaviour difference (§4.3).
4. The crate needs a `Cargo.*` change to build against the archive.
5. A needed change falls outside §5.
