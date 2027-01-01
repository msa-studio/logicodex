# Owner decision: no enum as the result of an extern function

**Decision ID:** `OD-FFI-ENUM-01`
**Date:** 2027-01-01
**Addressed to:** the reviewer and the implementation agent (Awang)
**Finding:** card O1, row A10 of the LLVM promises table (PR #310)
**Extends:** `OD-POST-LEX-PLAN-01`

## Owner approval

| Item | Owner entry |
|---|---|
| An `extern` function cannot have an enum as its result type | **APPROVED** |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written approval of 2027-01-01, 18:05 MYT (UTC+08:00) |
| Scope of signature | The point above. It does not merge a PR and does not authorize Stage C or a release |

## Reason

With an enum of three variants, a C function that returned 9 gave the last arm of the
`match`, without a message. An enum value must always be one of its variants, because
the compiler, and later the optimizer, depend on it.

## Notes

- The diagnostic is the existing `LDX-0063`. There is no new text in either language.
- An enum as an argument stays allowed. C receives its tag as a 64-bit integer.
- The program takes an integer from C and chooses the variant with a `match`. Its arm
  for every other number decides what happens with an unknown one.

---

*End of decision.*
