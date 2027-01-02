# Owner decision: a full stack ends with error 1009 (F-09)

**Decision ID:** `OD-F09-01`
**Date:** 2027-01-02
**Addressed to:** the reviewer and the implementation agent (Awang)
**Concerns:** finding F-09 of the audit of 2026-12-31, left open by `OD-AUDIT-20261231-01` until its cost was measured
**Base checked:** compiler of PR #319 (`8169c26`), Linux x86_64, LLVM 23.1.7

## Owner approval

| ID | Decision | Owner entry |
|---|---|---|
| F1 | Both parts are made: the report of a full stack, and a check of each stack page in functions with a large frame | **APPROVED** |
| F2 | New runtime error number **1009** with exit code 70, as for the other runtime failures | **APPROVED** |
| F3 | The limits of section 3 are accepted and stated in the handbook | **APPROVED** |
| Signed for | Mohamad Supardi Abdul, GitHub account `msa-studio` (Owner), by the drafting assistant on the Owner's written approval of all points on 2027-01-02, 16:33 MYT (UTC+08:00) | |
| Scope of signature | The points above. It does not merge a PR and does not authorize library code, Stage C or a release | |

## 1. Result

| Case | Before | After |
|---|---|---|
| Recursion that is too deep, in the main program or an actor | signal 11, no text | `logicodex-rt:1009`, exit code 70 |
| The same with a large frame, such as an array of 3.2 MB | signal 11, no text | `logicodex-rt:1009`, exit code 70 |
| Any other memory fault | signal 11 | signal 11 |

## 2. Cost

Measured by the reviewer on a prototype, release build of the compiler, 15 turns, medians in milliseconds:

| Program | Run before | Run after | Compile before | Compile after |
|---|---:|---:|---:|---:|
| `count`, 100,000 lines | 343.1 | 326.8 | 130.6 | 127.6 |
| `array_loop` | 17.9 | 18.4 | 34.6 | 32.7 |
| `match_loop` | 107.0 | 106.9 | 36.5 | 32.5 |
| `recursion` | 34.3 | 34.3 | 30.6 | 29.4 |
| `struct_copies` | 19.7 | 19.8 | 36.2 | 34.0 |
| `text_building` | 94.8 | 94.7 | 35.6 | 34.7 |

No difference is larger than the spread. The files kept their size, because about 0.4 KB more code fits in the space that was there. Each program reserves 64 KB of memory for the report, and each actor uses 32 KB of its own stack.

`--emit-ir` and every MOD-01 record stay the same. The page check is set on the module that becomes the object, after the passes, so the printed IR does not show it.

On a Xeon E5-1650 under WSL, measured side by side in two runs,
text_building was 3.2% slower and count 15.6% faster; the other
programs that run for 3 ms or longer stayed within 1.1 points of the
control. text_building executes 61 instructions more, of 1,348 million.
Its loop did not change, but moved by 16 bytes, so this is an effect of
code placement. The Owner accepts it.

## 3. Limits

1. Linux x86_64 with a hosted build only. Freestanding and WebAssembly do not change.
2. An object from `--object-only` checks the pages, but it has no report of its own: without the runtime of Logicodex, a full stack ends with signal 11.
3. When the stack becomes full inside a C library, the program can still end with signal 11.
4. With the passes, some endless recursion becomes an endless loop. It uses no stack, so there is no error.
5. The report is a number and not a place in the source, as for the other runtime failures.
