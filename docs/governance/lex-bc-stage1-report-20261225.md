# LEX-BC Stage 1 report

**Final code main:** `a25cafad31506e49557278e2a1b21492f06aace` (PR #256 merge)
**Stage 1 base:** `82c64bc8b900b621b12cee5b0144d3bc77f1583b`
**Scope:** report and data only; no source, test or dictionary change.

## Result: what users can write now

Stage 1 completes LEX-D8, P0-2, DF-9 and constant fixed-array lengths.

```text
TETAP N: I64 = 3
function total(a: [I64; N]) -> I64 begin return a[0] + a[1] + a[2]; end
```

```text
TETAP N: I64 = 3
fungsi jumlah(a: [I64; N]) -> I64 mula pulangkan a[0] + a[1] + a[2]; tamat
```

Users can now write typed constant expressions, direct imports and qualified exported names, generic declarations and imported types, the LEX-D8 span-carrying AST forms, DF-9 `Option`/`Result` values across the full supported `I64` boundary, and `[T; N]` / `[T; module.N]` fixed-array lengths. Constant cycle, overflow, division-by-zero, invalid names and invalid array lengths fail with diagnostics rather than silently producing a wrong result.

Existing valid programs retain their normal output and runtime identity. Existing rejected programs remain rejected except for the approved Stage 1 capabilities. Diagnostic spans and message identities were improved where the cards required them. The Stage 1 Rust AST/HIR API changed under LEX-D8; this is an internal API migration, not a new `.ldx` syntax break outside the approved cards.

## Planned versus actual PRs

| Plan | Actual merged PRs | Reason for difference |
|---|---|---|
| LEX-D8, then P0-2, then DF-9, then card 4 report | #240 LEX/P03 prerequisite, #241 authority, #242 LEX-D8, #243–#250 P0-2 split, #251 DF-9, #252 card 1, #253–#254 card 2/extra item, #255 query placement, #256 card 3 | P0-2 required graph, exports, imports, generics and constants to be independently reviewable; cards 1–3 then separated upkeep, evaluator centralisation and array lengths. #254 was stacked on card 2 by owner direction. #255 was opened beside the implementation sequence without changing it. |
| Stage 1 report after all code | This report starts from merged #256 | Final measurements are taken on `main` after the #256 merge, not on the pre-merge feature branch. |

## RFC §8.6 defect table

| Open defect/finding | Owner/card | Stage 1 disposition |
|---|---|---|
| DF-4 generic enums over user/imported types | P0-3 | Open; Stage 2/next card |
| DF-6 non-exhaustive `match` | P0-3 | Open; existing closure tests remain the owner of it |
| Undefined wildcard match value | P0-3 | Open; not changed here |
| HIR pre-pass field sizes | P0-3 | Open; not changed here |
| DF-7 internal names and `0:0` | DF-7 / Stage 2 | Open. Array-length diagnostics can still show `__ldx_mod_geo__BIG` instead of `geo.BIG`; explicitly retained and not repaired in this report. The existing `o` name-loss finding also remains. |
| Printing a `STR` value/field/result prints length | Owner card | Open; needs a scoped card and decision |
| Assignable default parameter | Owner decision | Open; D7 decision needed before Stage 2 implementation |
| Duplicate parameter names/plain-enum variants | Owner decision | Open; scoped decision/negative tests needed |
| Plain function after `extern "C" fn ...;` | P0-7 | Open; parser lane-boundary defect recorded for P0-7, not repaired in Stage 1. |

## Performance and Part B evidence

Raw machine-readable data is committed under `research/performance/`:

- `lex-bc-stage1-final-20261225.json` — SHA-256 `07ce986a19d501b9d07ea7738bd535517b33e9da0a825a900d52ff843084afbf`
- `lex-bc-llvm-o2-outside-compiler-20261224.json` — SHA-256 `67e281e520380fb69b0dd1c655a45e5061f9021e217aa27f1aeb6dbb2ed3a1d5`

Final measurements used ten samples per workload, the same generated inputs for both revisions, separate build/output directories and LLVM `23.1.6` observed at `/usr/lib/llvm-23/bin/llvm-config`. Machine: Intel Xeon E5-1650 @ 3.20GHz, 12 CPUs, WSL2 kernel `6.18.58.1-microsoft-standard-WSL2`, Rust/Cargo `1.100.0`, GCC `13.3.0`.

| Workload | Stage 1 base median | #256-main median | Delta | Observation |
|---|---:|---:|---:|---|
| compile_generics | 9.609675 s | 0.783727 s | -91.84% | faster |
| compile_modules | 5.487979 s | 1.340067 s | -75.58% | faster |
| compile_matching | 18.756625 s | 0.746031 s | -96.02% | faster, but head noise was 301.65%; report only |
| rt_division | 0.157805 s | 0.158080 s | +0.17% | slower, within noise |
| rt_shift | 0.155968 s | 0.155477 s | -0.31% | within noise |
| rt_elements | 0.159126 s | 0.157721 s | -0.88% | within noise |
| rt_struct_copy | 0.165767 s | 0.162783 s | -1.80% | within noise |

Compiler binary size was `117,217,752` bytes on the base and `117,438,152` bytes on #256-main. The historical Stage 1 base record names LLVM `23.1.7`; this final machine observed `23.1.6`, so the comparison is valid as a same-machine two-revision measurement but is not a claim of a cross-machine LLVM-controlled baseline. No tuning or source optimisation was performed in this PR. A slower runtime result is reported as observed.

The O2 JSON is a report-only experiment: emitted IR was optimized outside the compiler, then linked with the same runtime. It is not an authorization to enable O2 in Logicodex. Its required proofs remain runtime checks/IDs, wrapping arithmetic, threads, freestanding targets, differential output and code-size policy.

## Owner decisions needed before Stage 2

1. Accept this Stage 1 report and provide the Malay glossary for P0-8.
2. Approve a scoped card for printing a `STR` variable, field and function result as text rather than length.
3. Decide the D7 card for assigning/passing default parameters.
4. Decide the duplicate-parameter and plain-enum-variant rejection card.
5. Open the DF-7 card, including source-spelling preservation for qualified names and the remaining `o` name-loss case.
6. Confirm the P0-7 card owns the plain-function-after-`extern "C"` parser defect.

Stage 2 does not start until the owner accepts this report and the glossary. No Stage 2 source work is included here.
