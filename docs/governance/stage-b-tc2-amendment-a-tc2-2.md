# Logicodex Stage B — TC-2 Owner Addendum (A-TC2-2): Linux pinned now, macOS residual

**Date:** 2026-12-08
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force once committed on the TC-2 branch, directly after A-TC2-1.
**Responds to:** `tc2-stop-report-20261208.md` (A-TC2-1 §6 stop condition 1)
**Amends:** A-TC2-1 §3.1 (macOS part), §3.6 (Linux part of `release.yml`), §3.7 and §6 stop condition 1

> No version numbers in this record. "Pinned Linux release" means the latest formal stable 23.1.x release with an official Linux X64 archive and attestation, as reported in the stop report and recorded in `toolchain/llvm.lock.json`.

## 1. Facts accepted from the stop report

- The latest formal stable 23.1.x release has an official Linux X64 archive with a `.sig` and an attestation bundle.
- `llvm-project` has **never** published a macOS-Intel archive for 23.1.x, and the two most recent releases have **no** macOS archive for either architecture.
- One release covering Linux and every macOS target that `release.yml` builds **does not exist**.

## 2. Decision: option 1, split scope

1. **Linux (in scope now):** A-TC2-1 Option 2 is adopted for **Linux CI** (all jobs) **and the Linux jobs of `release.yml`**, pinned to the **pinned Linux release** by SHA-256 through `toolchain/llvm.lock.json` and `install_llvm_pinned.sh`. A-TC2-1 §3.2–§3.6, §3.8 and §3.9 apply unchanged to Linux.
2. **macOS (deferred):** the `release.yml` macOS jobs keep their current MacPorts path **unchanged**. The manifest records macOS as `"status": "deferred"` with the reason (no official archive) and a pointer to this record. Make **no** change to the macOS job steps.
3. **Release parity check:** the existing Linux/macOS same-patch check in `release.yml` stays **as it is**. Linux moves to the pinned Linux release while MacPorts stays where it is, so **the release workflow will fail by design** until macOS is resolved. That is correct, because a release must not ship mismatched toolchains.
   - Record **R-TC-1 (updated):** the release workflow is blocked on the macOS toolchain source; it is not a Stage B closure gate.
   - If the owner later wants a Stage B release artifact, resolving macOS becomes a precondition (options: an official archive appears; an owner mirror (Option 3); or a pinned source build). That is decided separately.
4. **A-TC2-1 §6 stop condition 1** now reads: "No formal stable 23.1.x release has an official **Linux X64** archive with attestation."
5. **Re-check at PR-30:** when the PR-30 candidate is prepared, check the upstream assets again. If an official macOS archive exists for the pinned release by then, a follow-up may close R-TC-1 (separate record).

## 3. Steps still required (unchanged from A-TC2-1)

- **§3.4:** run `gh attestation verify --repo llvm/llvm-project <archive> --bundle <archive>.jsonl` for the Linux archive and record the result. Cross-check the manifest SHA-256 against both the GitHub asset digest and a local `sha256sum`.
- **§3.5:** the archive contents check (`llvm-config`, the static libraries `llvm-sys` links including any Polly or zstd dependency, and every LLVM tool the Linux jobs use). **If anything is missing, stop.** Do not mix in apt packages.
- **§4.3:** the behaviour comparison against `main`. The move from a branch snapshot to a formal release is a real toolchain change, so **any difference is a stop.**

## 4. Scope

As A-TC2-1 §5, except that the macOS parts of `release.yml` must not be edited. The manifest's macOS entry is data only.
