# Owner decision: rules for hardware variables

**Decision ID:** `OD-HW-ACCESS-01`
**Date:** 2027-01-01
**Addressed to:** the reviewer and the implementation agent (Awang)
**Finding:** [`reviews/o1-mmio-outside-zone.md`](reviews/o1-mmio-outside-zone.md) (PR #309)
**Extends:** `OD-POST-LEX-PLAN-01`

## Owner approval

| Item | Owner entry |
|---|---|
| A hardware variable can be used only inside `HW_ZONE` | **APPROVED** |
| Its type is an integer type or an array of integers | **APPROVED** |
| It, or one element of it, can only be read or assigned | **APPROVED** |
| The Malay texts of `LDX-0243`, `LDX-0244` and `LDX-0245` | **APPROVED**, see [the review record](reviews/o1-ldx-0243-0245-malay-review.md) |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written approval of 2027-01-01, 15:00 MYT (UTC+08:00) |
| Scope of signature | The points above. It does not merge a PR and does not authorize Stage C or a release |

## Notes

- Not chosen: an access outside a zone that is allowed and volatile. `HW_ZONE` would then have no meaning.
- Each access in the source reaches the device once, in the width of the type. This is part of the language, not a detail of the optimizer.
- Registers of another shape, such as a struct of registers, need a new decision.

---

*End of decision.*
