# Card 7c — P0-5 decision packet

**Decision status:** facts and options only. P0-5 is **not authorized** here. The Owner chooses; this packet does not choose for the Owner.

## Contract from RFC `rfc-lex-bc.md` §P0-5

A view is a parameter convention over caller storage: address plus length, with no copy or allocation. `[]T` is read-only; `UBAH []T` is exclusive write access for the call. `STR[]` is the text twin. A view may be passed to another view parameter, but cannot be stored, returned, captured, sent, used as a generic argument or declared by `extern`. Copy elements are read by value; Affine elements are read in place and cannot be taken by value. `replace` and `swap` require a writable view. Every range/index is checked; aliasing writable views is rejected. Text overflow keeps runtime ID 1002; array/text range failures keep the existing IDs.

## Choices

- **A — all P0-5.** Add read-only and writable parameter-only views for arrays and text, including checked sub-ranges, alias checks, and the RFC restrictions. This gives the broadest API and removes fixed-capacity interfaces where a view is sufficient, but has the largest ownership, ABI and bounds-check surface.
- **B — read-only views only.** Add `[]T` and `STR[]` without `UBAH`. This removes copies for inspection/scanning APIs and avoids mutation aliasing, but does not solve in-place sort, replace, swap or writable output APIs.
- **C — defer.** Keep fixed-size values and `INOUT` as they are. No new language or ABI risk now; callers retain copies and fixed limits.

## What P0-5 would remove from the four tools

| Tool | A would remove | B would remove | What remains |
|---|---|---|---|
| `sort` | a fixed-capacity mutable-array parameter and any caller-side staging copy when sorting caller storage; writable view still needs `UBAH` | read-only view could remove a copy for search/comparison, but not for the in-place sort | numeric limit and comparator work; B cannot make sort writable |
| `count` | line/key staging copies where a view can be consumed directly; a fixed line-capacity interface | read-only line/key copies for lookup and comparison | 1,000-key limit and 64-byte key policy unless separately changed |
| `tolerance` | fixed-capacity input/line copies for read-only parsing | same read-only parsing copies, with lower risk | decimal grammar, output buffers and declared line/argument limits |
| `bytes` | the `INOUT` on `part` that only reads, plus a copy when a caller has a larger buffer; writable views are not needed by `feed` | exactly the read-only `part` improvement | 4,096-byte implementation chunks and file-I/O limits; no logical file-size limit |

The “remove” statements are design consequences of the RFC and are therefore **inferred**, not claims that P0-5 has already changed the compiler.

## Cost evidence remaining after O2

The direct `bytes` probes remained within approximately 0.0011–0.0013 seconds per process run, with identical output in all normal/O2 pairs; the two-run values are in the measurement report. The fixed `count` workload changed from **measured** about 6.96 s to **measured** about 0.72 s after O2 + llc, with identical output. This is the strongest measured reason to avoid deciding P0-5 from unoptimized timings alone.

The current `compile_generics` median is **measured** `0.2933 s`, versus the committed `a25cafad` median `0.2625 s`; the `+11.75%` comparison is **inferred** and exceeds the RFC's 2% reference. It is evidence for the Owner and is not an OPT-1 implementation.

## Risks and frozen items

- **A:** ownership and aliasing checks, range semantics, text overflow, ABI lowering and view lifetime rules are all required; no view values may leak into locals, fields, returns, captures, channels or generics.
- **B:** lower risk than A, but writable tools remain fixed-capacity and `INOUT`-based; it may need a later A decision for sort and mutation APIs.
- **C:** no new compiler risk, but copies, `INOUT`-only-read parameters and current fixed limits remain.
- Frozen for all choices: no heap, no reference type, no lifetime syntax, no new runtime ID and no source change in Card 7c.

**Recommendation:** none. The Owner decides A, B or C after reviewing the measured O2 costs and the unresolved findings.
