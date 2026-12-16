# Stage B Evidence Retention Guidance

Status: guidance (post-Stage-B housekeeping, 2026-12-16). Does not alter any closure record or owner decision.

## Placement

- **Repository:** small, reviewable records only: governance JSON/Markdown, manifests, SHA-256 digests, and short summaries needed to verify a decision.
- **External archive:** bulky or regenerable evidence (tarballs of supporting artifacts, full command logs, build outputs). Store it outside the repository and reference it from a tracked manifest by archive name, location and SHA-256.

## Manifest and retrieval verification

- Every externally archived item has a manifest entry with file name, size and SHA-256.
- After retrieval, verify before relying on it: `sha256sum -c <manifest>` (or compare `sha256sum <file>` to the recorded digest). A mismatch means the evidence is unverified and must not be cited.
- Changing archived content requires a new manifest entry and digest; do not rewrite historical entries.

## Keep out of tracked source and results

- Do not commit generated binaries, object files, or routine run logs under source or `results/` directories unless a governance record explicitly requires them.
- If a log is required, commit the minimal excerpt plus its digest, and archive the full log externally.
