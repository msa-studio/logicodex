# Card 7c — P0-5 decision packet

**Status:** facts, choices and one recommendation. P0-5 is **not authorized** here. The Owner decides.

## 1. What P0-5 is

A view is a parameter that shows a function the caller's storage: an address and a length. It copies and allocates nothing (`rfc-lex-bc.md`, P0-5).

```text
function sum(xs: []I64) -> I64            // read-only, any length
function count_slash(t: STR[]) -> I64     // read-only text, any capacity
function clear(UBAH xs: []U8) -> I64      // may write; only in choice A

sum(samples);  sum(samples[0..n]);        // whole array, checked part
```

- **Where:** parameters only. A view cannot be stored, returned, captured, sent, used as a type argument or used in `extern`.
- **How long:** for one call.
- **Checks:** `0 <= start <= end <= length` for a part, and every index. Failures keep the runtime IDs 1001, 1003 and 1004. A writable view may not overlap another argument of the same call.

## 2. Speed is not the reason

One call that reads one byte, in nanoseconds (**measured**, `lex-stage3-card7c-measurements.md` section 1):

| Parameter | Today | After O2 |
|---|---:|---:|
| 64 bytes by value | 28 | 1.1 |
| 16,384 bytes by value | 3,095 | 72 |
| 64 to 16,384 bytes by `INOUT` | 1.1 to 1.3 | 0.3 |

A copy is expensive and grows with the size. `INOUT` already avoids it, today and for every size. A view would cost about the same as `INOUT` (**inferred**). `count` gets 7.8 to 9.6 times faster from O2 alone; its remaining cost is not a parameter copy, see section 4.

## 3. The reason is what `INOUT` cannot do

`const N: I64` (card 5) already lets one function accept every capacity. These limits remain. Each was checked with a small program on `5315ad1`:

| A function that only reads | Result today |
|---|---|
| is called with a text or array that is a struct field | `LDX-0075`: must be a whole local variable |
| is called with a parameter that the caller itself only reads | `LDX-0032` |
| is called twice with the same variable, `same(s, s)` | `LDX-0074` |
| gets a part of a buffer | no form; copy the part first |
| promises not to change its argument | not possible; `INOUT` permits a write and the caller sees no difference |

The usual way around the first four is a copy.

## 4. The four tools

| Tool | What a read-only view would replace | What it would not change |
|---|---|---|
| `sort` | `number(INOUT s)`, which only reads | `sort` and `sink_down` write; that needs choice A, or `INOUT` as today |
| `count` | `wanted` in `index_of`, which only reads | the copy of each stored key for each comparison. The key is an owned record inside `Option`, which cannot be read in place. **P0-5 does not remove this**, nor the limits of 1,000 keys and 64 bytes |
| `tolerance` | `digits`, `parse` and `add`, which only read the text | the limits and the decimal rules |
| `bytes` | `feed(INOUT part)`, which only reads | the 4,096-byte parts, which come from the file API |

No tool needs P0-5 to work. The table entries follow from the source (**inferred**).

## 5. Choices

| | **A** — all of P0-5 | **B** — read-only `[]T` and `STR[]` | **C** — defer |
|---|---|---|---|
| Token classifier, path normalizer, diagnostic formatter, binary record decoder | can be proved | can be proved: they read through views and write into an `INOUT STR[N]` or a returned struct (**inferred**) | not as RFC section 5.5 defines them; the Owner must record the deferral |
| `STR` without a size | unchanged; messages can point to `STR[]` | the same | unchanged and still limited |
| In-place work on a part of an array | yes | no; whole arrays through `INOUT [T; N]` as today | no |
| New checks | read, write and overlap | read and range | none |
| Main risk | overlap of two writable parts; `replace` and `swap` through a view | a view that escapes from its call | libraries of NCL-BC are designed around `INOUT` and change later |
| Size | 4 to 6 PRs (RFC section 8.3 table) | 3 to 4 PRs (**estimate**) | none |

A can follow B later without a change to programs that use B.

**Cards for B:** (1) `[]T` for whole arrays; (2) `STR[]` for whole texts; (3) checked parts for both; (4) the four workloads. Card 1 must first settle whether a struct field or an array element may be passed as a view. Without it, the first row of section 3 stays. **A adds:** (5) writable views with the overlap check; (6) `replace`, `swap` and text writes through them.

**Frozen for every choice:** no view as a value, no reference type, no lifetime, no heap, no new runtime ID, no change to accepted programs.

## 6. Recommendation

**B.** The four remaining workloads read; none needs a writable view. B gives read-only parameters that the compiler enforces and that work on parts, fields and shared arguments, with the smaller set of new rules. NCL-BC can then use it from its first library.

Not A now: no workload needs it, and it holds the hardest checks. Not C: speed gives no reason to hurry, but the libraries of NCL-BC would be built around `INOUT` for functions that only read, and their interfaces would have to change later.

**The Owner chooses A, B or C.**
The Owner chose A on 2026-12-30 (OD-LEX-BC-P05-01).
