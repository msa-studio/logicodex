# Owner decision: freestanding repairs and passes, WebAssembly (OPT-2)

**Decision ID:** `OD-OPT2-01`
**Date:** 2027-01-02
**Addressed to:** the reviewer and the implementation agent (Awang)
**Report:** [`reviews/opt-2-report.md`](reviews/opt-2-report.md) (card `O4`)
**Concerns:** `OD-COMPILER-INTERFACE-01` section 4 and `OD-POST-LEX-PLAN-01`, card `O4`

## Owner approval

| ID | Decision | Owner entry |
|---|---|---|
| P1 | New card `FS-1`, directly after `O4`: repair the three defects of freestanding programs that the review found | **APPROVED** |
| P2 | The same card turns on `default<O2>` with `no-builtins` for freestanding objects; `--no-optimize` turns it off | **APPROVED** |
| P3 | WebAssembly stays without the passes for now | **APPROVED** |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written approval of all points on 2027-01-02, 18:13 MYT (UTC+08:00) | |
| Scope of signature | The points above. It does not merge a PR and does not authorize library code, Stage C or a release | |

**Order from now on:** `FS-1`, `DIAG-1`, `SYN-2`, `SYN-3`, `CLI-1`, `C1` and the rest as before. The PR of `FS-1` also carries the report, so it closes `O4` and `FS-1` together.

## Rules for FS-1

1. The kernel of the repository turns on SSE before it calls a program.
2. Code of a freestanding object keeps nothing below its stack pointer (`noredzone`), with and without the passes.
3. A program without `return` gives 0 to its caller, as a 64-bit value. A `main` with a result keeps its result.
4. A freestanding object calls nothing but the print function of the runtime: LLVM adds no `memcpy` or `memset`.
5. `make boot-e2e` boots a second program that fails without rules 1 and 3.
