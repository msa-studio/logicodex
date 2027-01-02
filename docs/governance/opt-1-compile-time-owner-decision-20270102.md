# Owner decision: compile time of one program in card O3

**Decision ID:** `OD-OPT-O3-LIMIT-01`
**Date:** 2027-01-02
**Addressed to:** the reviewer and the implementation agent (Awang)
**Report:** [`reviews/opt-1-report.md`](reviews/opt-1-report.md) (PR #317)
**Concerns:** the limit of 100 ms in `OD-COMPILER-INTERFACE-01` section 3 and `OD-POST-LEX-PLAN-01`, card `O3`

## Owner approval

| Item | Owner entry |
|---|---|
| `workload-diagnostic` may take 113.5 ms more to compile with the passes, as measured for this card | **ACCEPTED** as an exception |
| The limit of 100 ms more for each program stays for all later work | **APPROVED** |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written approval of 2027-01-02, 14:05 MYT (UTC+08:00) |
| Scope of signature | This program and this measurement. It does not merge a PR |

## Reason

- The number is the median of 15 turns on an Intel Xeon E5-1650 under WSL. The same program took 62 ms more on the machine of the reviewer.
- The time is spread over many LLVM passes. The largest one took about 13 ms on the machine of the reviewer, so no single repair exists.
- `--no-optimize` gives the shorter compile time to those who need it.

## Notes

- Not chosen: a lower optimization level. It needs a new decision.
- A later card that changes generated code measures this program again with `scripts/dev/opt_measure.py`, on the same machine, and compares it with this report.
