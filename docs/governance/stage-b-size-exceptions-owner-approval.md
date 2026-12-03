# Logicodex Stage B — Owner Approval for Cohesive PR Size Exceptions

**Date:** 2026-12-03
**Owner:** Ady (`adyabd79`)
**Status:** OWNER DECISION — in force for Stage B

## Decision

The owner approves a `size-exception` for **all Stage B PRs** whose changed-line count exceeds the repository's normal size threshold, provided that the PR remains cohesive, bounded to its approved card/amendments, and passes the required review and validation gates.

This is a size-policy approval only. It does not authorize:

- scope expansion beyond the PR card or a committed owner amendment;
- architecture redesign;
- merge, release, publication, or destructive operations;
- waiving failed functional, security, architecture, documentation, or required hosted checks;
- replacing the two-review requirement for PRs above 1,000 changed lines.

## Required PR-body disclosure

Every oversized Stage B PR must state:

1. this record as the size-exception authority;
2. why the files form one cohesive responsibility;
3. the measured changed-line count and q value where applicable;
4. duplicated-logic findings;
5. workaround/defect IDs and owning PRs, or `none`;
6. local and hosted validation status;
7. `Check waivers:` for any red check, with an explicit reason and owner approval.

## Current application

- **PR-17:** separately recorded by A17-2.1 and merged as PR #167.
- **PR-18:** approved under this blanket Stage B decision; current measured diff is 1,157 changed lines and q = 1.753. The PR must still carry the `size-exception` label and the disclosures above.

## Boundaries

The blanket approval applies only to Stage B work under the master decision record and its owner amendments. It does not close Stage B, waive closure predicates, or authorize any PR to merge automatically. Owner merge authority remains separate.
