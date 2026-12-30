# LEX-BC Stage 3 interim report — Card 7c

**Base:** `main` at `5315ad187ce1d424ba2a29e0ca7d5446be82c7d9` (PR #287, Card 7b merged)
**Scope:** report and measurements only. No source, dictionary, test or MOD-01 baseline change.
**Authority:** `OD-LEX-BC-STAGE3-01` card 7 and `OD-LEX-BC-STAGE3-02` §4.

## 1. Cards, PRs, results and evidence

| Card | PR / merge | Result | Tests and gates observed | MOD-01 successor |
|---|---|---|---|---|
| 1 | #278 / `02d16dc` | Stage 3 activation, `None?`, build paths | full integrity PASS; `2,103` test entries | none |
| 1b | #282 / `073ed35` | function-field calls, `FN` self-reference and messages | focused 19 passed; full integrity PASS; `2,186` entries | none |
| 2 | #279 / `b9cc587` | writes through chains | focused 9 passed; full integrity PASS; `2,127` entries | none |
| 3 | #280 / `11e6dacc` | ownership-safe `replace`/`swap` | focused 15 passed; `2,137` passed, 0 failed, 5 ignored; full integrity PASS; `2,142` entries | none |
| 4 | #281 / `d1e8809` | generic structs | `2,160` passed, 0 failed, 5 ignored; full integrity PASS; `2,168` entries | `research/mod_bc/baseline-history/LEX-STAGE3-CARD4/`, four declared `ring_buffer.ldx` records |
| 5 | #283 / `a58d851` | integer parameters `const N: I64` / `TETAP` | focused 30 passed; `2,212` passed, 0 failed, 5 ignored; full integrity PASS; `2,217` entries | none; existing records byte-identical |
| 6 | #284 / `6af3529` | array fill `[v; N]` | focused 31 passed; `2,245` passed, 0 failed, 5 ignored; full integrity PASS; `2,250` entries | none; existing records unchanged |
| 7a | #286 / `2c6a5d8` | four permanent Logicodex tools | focused 36 passed; `2,283` passed, 0 failed, 5 ignored; full integrity PASS; `2,288` entries | none |
| 7b | #287 / `5315ad1` | `logicodex tool` command surface | full integrity PASS; `2,323` enumerated entries; post-repair MOD-01 verify PASS | `research/mod_bc/baseline-history/LEX-STAGE3-CARD7B/`; exactly one help record changed |

The PR and merge data above were read from the live GitHub PR records. Card 7c does not claim that Stage 3 or LEX-BC is accepted or closed.

## 2. Repairs found during the sequence

- **LEX-HF-8, PR #285, merge `bd0e5c7`:** callee resolution now lets a local or parameter holding a function hide a same-named function, including imported generic bodies. Full suite: `2,247` passed, 0 failed, 5 ignored; MOD-01 verify PASS.
- **LEX-HF-9, PR #288, merge `5bb8780`:** user functions named like C-library functions receive `nobuiltin`; this prevents LLVM from replacing user code with builtins. Full suite: `2,284` passed, 0 failed (reviewer run on the PR head); `make integrity` PASS; `make boot-e2e` passed with serial `10 20 55 17 36`. Its successor baseline has 34 `ir/stdout` records, and is separate from Card 7b.
- **LEX-HF-10, PR #290, merge `1274d8c`:** an `INOUT` argument is checked for affine ownership after all arguments are evaluated, so `f(a, eat(a))` is rejected with `LDX-0021` instead of using a moved value. Full suite: `2,320` passed, 0 failed, 5 ignored (reviewer run on the PR head); quick integrity PASS; MOD-01 verify PASS; boot evidence and boot-e2e PASS.

## 3. Malay texts with recorded Owner approval

All Malay texts added or changed in Stage 3 up to and including Card 7b have recorded Owner approval. The approvals are the following verbatim records:

- `docs/governance/reviews/lex-stage3-card1b-malay-review.md` — Card 1b, two texts, approved 2026-12-30 10:56 MYT.
- `docs/governance/reviews/lex-stage3-card7b-malay-review.md` — Card 7b, thirteen texts, approved 2026-12-30 09:58 MYT.

No other Malay catalog texts were added or changed by Cards 2, 3, 4, 5, 6 or 7a.

## 4. Open findings

From `OD-LEX-BC-STAGE3-02` §4:

- array literal or fill is currently allowed only in a `let`;
- `[Some(250); 2]` does not infer `Option<U8>` from the annotation;
- an owned record inside `Option` cannot be read in place;
- `a[1].f(5)` still needs a local first;
- missing-field text for `s.zz(1)` is wrong;
- a message exposes `logicodex_sleep`;
- `Ph<4294967300>` produces a second diagnostic;
- files that are not UTF-8 cannot be read;
- programs have no real program arguments today.

Additional findings requested for this report:

- `count` is slow without optimization passes;
- a user function named `_start` fails only in the linker, without a clear compiler message.

These findings remain facts, not repairs or Owner decisions.

## 5. Performance reference

The measurements and reproducibility details are in `lex-stage3-card7c-measurements.md`. `compile_generics` is about 6 to 8% slower than `a25cafad`, with noise above 10%; most of it dates from Stage 2. The P0-5 choices and one recommendation are in `lex-stage3-card7c-p0-5-packet.md`.

**Status:** Card 7c report only. Stop here for the Owner's decision; no P0-5, DGO-BC or OPT-1 work is started.
