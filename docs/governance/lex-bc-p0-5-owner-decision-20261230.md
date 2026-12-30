# Owner decision: P0-5, views that read and write

**Decision ID:** `OD-LEX-BC-P05-01`
**Date:** 2026-12-30
**Addressed to:** the card planner and reviewer, and the implementation agent (Awang)
**Base checked:** `5315ad1` (PR #287, card 7b)
**Builds on:** `rfc-lex-bc.md`, P0-5; the card 7c packet
**Commit this file verbatim as:** `docs/governance/lex-bc-p0-5-owner-decision-20261230.md`, in the LEX-HF-10 PR

## Owner approval

| Item | Owner entry |
|---|---|
| Choice | **A: read and write.** The Owner asked for it on 2026-12-30 at 10:32 MYT (UTC+08:00), after the reviewer's summary of choices A, B and C |
| Details in sections 1 to 6 | Prepared by the drafting assistant at that request. In force when the Owner gives this file to the agent |
| Owner | Mohamad Supardi Abdul, GitHub account `msa-studio` |

This is the separate yes that `OD-LEX-BC-STAGE3-01` requires for P0-5. It does not accept Stage 3, close LEX-BC or authorize OPT-1, DGO-BC, a query card, NCL-BC, Stage C or a release.

---

## 1. Result

```text
function total(xs: []I64) -> I64 begin ... end            // reads
function clear(UBAH xs: []U8) begin ... end               // writes
function slashes(t: STR[]) -> I64 begin ... end           // reads text
function put_name(UBAH out: STR[]) -> Bool begin ... end  // writes text

total(samples);           // whole array
total(samples[2..5]);     // elements 2, 3 and 4
clear(buffer[0..n]);      // the caller's buffer changes
slashes(record.path);     // a struct field, without a copy
```

`TEKS[]` and `STR[]` are the same. A function has one form for every length. Nothing is copied or allocated for a view.

---

## 2. Before the first card

**LEX-HF-10, its own PR, now.** The rule that views need is broken today for `INOUT`:

```text
f(a, eat(a))      // f takes a by INOUT, eat takes it by SINK
```

This compiles on `5315ad1`. `f` then uses a value that is already moved. With `replace`, one owned value ends up in two places: the reviewer's program prints the same text from both. The patch `lex-hf10-inout-argument-move.patch` rejects it with the existing `LDX-0021`. No MOD-01 record changes.

Then: card 7c is merged with its repair, and the roadmap text of `OD-COMPILER-INTERFACE-01` section 8 is merged. Then V1 starts.

---

## 3. Rules

**3.1 Where.** A view is the type of a function parameter and nothing else. Reject it, each with a clear message, as: a local, struct field, element, payload, constant, return type, type argument, `extern` parameter, parameter of a function used as an `FN` value, or parameter of a function that is started with `spawn`.

**3.2 What can be passed.**

| Argument | Read view | `UBAH` view |
|---|---|---|
| whole local | yes | yes, if it can be written |
| struct field or array element, at any depth | yes | yes, if its root can be written |
| part `a[x..y]` | yes | arrays yes, text **no** (3.5) |
| read-only parameter | yes | no |
| view parameter of the caller | yes | only a `UBAH` view |
| text literal | yes | no |
| result of a call or another temporary | no: "store it in a `let` first" | no |

This is wider than `INOUT`, which still needs a whole local. `INOUT` does not change.

**3.3 Order.** All arguments are evaluated from left to right, with the bounds of a part. Then the views are formed: lengths are read and ranges are checked. Then the call starts. So a view shows the storage as it is when the call starts.

The root of every view must still be owned at that moment. `total_k(ks, eat(ks))` is an error, for read views too.

**3.4 Overlap.** When a call has a `UBAH` view, no other view or `INOUT` argument of that call may have the same root local. This holds also for two parts that do not touch, and for two fields of one struct: `LDX-0074`. Several read views of the same root are allowed. A value that is copied out first, such as `a[0]` or `text_len(s)`, is not a conflict.

**3.5 Representation.**

| View | Address of | Second word |
|---|---|---|
| `[]T`, `UBAH []T` | first element | number of elements |
| `STR[]` | first byte | number of bytes |
| `UBAH STR[]` | the caller's text storage | capacity |

The length of a text is stored in the text itself, so a writable view must reach that storage. This is why a part of a text cannot be written. A `UBAH STR[]` parameter may be passed on as `STR[]`, whole or as a part.

`LayoutEngine` gives the element size and the offset of the text bytes. Code generation computes neither.

**3.6 Inside the function.**

- `array_len(xs)` and `text_len(t)` give the run-time length.
- Every index is checked against that length.
- A Copy element is read by value. The fields of an owned element are read in place, and taking it out is an error, as today for arrays.
- `xs[i] = v`, `xs[i].f = v`, compound assignment, `replace` and `swap` need `UBAH`. Storing an owned value follows the rules of cards 2 and 3.
- Every built-in that only reads a text accepts `STR[]`. Every built-in that writes one accepts `UBAH STR[]`. List any that cannot.

**3.7 Failures.** Existing runtime IDs only: 1001 array index or range, 1002 text overflow, 1003 text range, 1004 a text bound inside a character. A range that is wrong at compile time is an error. `x..y` needs `0 <= x <= y <= length`; an empty part is valid. No arithmetic for the check may overflow.

**3.8 Generics.** `function total<T>(xs: []T)` takes `T` from the array. A type argument itself is never a view, also not in one instance.

**3.9 `STR` without a size.** It keeps its meaning and its limits. Where a fixed text is passed to a parameter of type `STR`, the message suggests `STR[]`.

**3.10 LLVM.** Add no new promise to a view parameter: no `noalias`, `readonly`, `nonnull`, `dereferenceable` or alignment above the element's. OPT-1 decides about them with its table.

---

## 4. Cards

One draft PR at a time. Each has failing tests first, English and Malay, an importing module, a generic case, and an independent model for expected values.

| Card | Result | Main tests |
|---|---|---|
| **V1** `[]T`, read, whole | 3.1, 3.2, 3.3, 3.6 to 3.8 for whole arrays, fields, elements and view parameters | lengths 0, 1 and 4,096; every element type; owned elements; every forbidden position; `f(xs, eat(xs))`; index one below, at and above the length |
| **V2** `STR[]`, read, whole | the same for text, and text literals | empty, full, several bytes for one character; every reading built-in; a struct field and an array element |
| **V3** parts | `a[x..y]` and `t[x..y]` for read views, also a part of a part | all pairs `x, y` for short lengths against a model; negative, reversed, too long, largest `I64`; a bound inside a character is 1004 |
| **V4** `UBAH []T` | writing, parts, `replace`, `swap`, overlap | the elements before and after the part do not change; every overlap pair of 3.4; moved and branch cases; two owners of one value are impossible |
| **V5** `UBAH STR[]` | writing text into the caller's capacity | exactly full, one byte above is 1002 and the text stays as it was where the built-in promises that today; passing on as a read view |
| **V6** workloads and report | the four remaining workloads of RFC section 5.5; the four tools use views where they only read; Stage 3 final report; then **STOP** | independent model; wrong input; the tools keep the same output and exit codes |

V6 may be two PRs: the workloads, then the tools and the report.

**V1 also updates `current-authority.md`:** P0-5 is active under this decision. HANDBOOK and the examples are updated in the card that makes a form available.

**The tools in V6.** Use `[]T` or `STR[]` only where a function reads. `sort` may take `UBAH xs: []T` and lose its `N`. The copy of each key in `count` stays: the key is inside `Option`, and a view does not change that.

**Reviewer checks for V3, V4 and V5:** random programs against an independent model, and the same programs after `default<O2>`. These cards stay in draft until that is done.

---

## 5. Measurements

- After V1 and V4: the cost of one call with a view, beside by value and `INOUT`, in the form of card 7c section 1. Expected: about the same as `INOUT`. If a view costs more than twice as much, report it before merge.
- `compile_generics` against `5315ad1` on the same machine, in V6. It is about 6 to 8% slower than `a25cafad` now; views should not add to it for programs that do not use them.
- MOD-01: no existing record changes. A changed record is a stop, except a declared successor for a tool or `lib` file.

---

## 6. Stop and ask

- An accepted program is rejected or changes its result.
- A view would have to be stored, or live longer than its call.
- A new runtime ID, a reference type, a lifetime or a heap would be needed.
- The frozen API needs more than additive variants (`Expr::Range`, `Type::TextView`).
- A silent wrong result or a memory error is found. It gets its own repair PR first.

Existing rules stay: `semantic_gate` decides meaning, Malay words come only from `dict/`, and each new diagnostic has both languages. New Malay texts go to the Owner as one file.

*End of decision.*
