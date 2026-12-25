# LEX-BC Stage 1 report

**Final code main:** `a25cafad31506e49557278e2a1b21492f06aace9` (PR #256 merge)
**Stage 1 base:** `82c64bc8b900b621b12cee5b0144d3bc77f1583b`
**PR #254:** merged into the card-2 branch and reached `main` through PR #256.
**Scope:** report and data only; no source, test or dictionary change.

## Result: what users can write now

Stage 1 completes LEX-D8, P0-2, DF-9 and constant fixed-array lengths.

```text
const N: I64 = 3;
fn total(a: [I64; N]) -> I64 begin
    return a[0] + a[1] + a[2];
end
let a: [I64; N] = [1, 2, 3];
print(total(a));
```

```text
TETAP N: I64 = 3;
FUNGSI jumlah(a: [I64; N]) -> I64 MULA
    PULANG a[0] + a[1] + a[2];
TAMAT
BINA a: [I64; N] = [1, 2, 3];
PAPAR(jumlah(a));
```

Both programs compile and print `6`.

Users can now write typed constant expressions, direct imports and qualified exported names, generic declarations and imported types, the LEX-D8 span-carrying AST forms, DF-9 `Option`/`Result` values across the full supported `I64` boundary, and `[T; N]` / `[T; module.N]` fixed-array lengths. Constant cycle, overflow, division-by-zero, invalid names and invalid array lengths fail with diagnostics rather than silently producing a wrong result.

### Changes affecting existing programs

Stage 1 is not fully source-compatible. The documented changes are:

- `Option`/`Result` no longer convert to or from `I64`, and those values cannot be printed or compared.
- Duplicate names are rejected; duplicate parameters and plain-enum variants have been rejected since #243.
- `const` is now a reserved keyword and cannot be used as a name.
- Direct imports only are supported; indirect/re-exported import assumptions do not apply.
- A private struct cannot appear in a public item.
- Literal fixed-array lengths above `4294967295` are rejected.
- The Stage 1 Rust AST/HIR API changed under LEX-D8.

Diagnostics, spans and message identities also changed where the approved cards required them.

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
| DF-7 internal names and `0:0` | DF-7 / Stage 2 | Open. The closing test still bans `__ldx_mod_`; the known array-length spelling finding (`__ldx_mod_geo__BIG` versus `geo.BIG`) is recorded beside that test and is not repaired here. The existing `o` name-loss finding also remains. |
| Printing a `STR` value/field/result prints length | Owner card | Documented finding; needs a scoped card. |
| Assignable default parameter (section 7.2) | Stage 2, before P0-3; D7 enforcement | Enforce D7 in one PR; negative cases in `tests/m13_pass_modes.rs` for whole, field, element and `INOUT` forwarding. |
| Plain function after `extern "C" fn ...;` | P0-7 | A parser lane-boundary defect: a valid plain function is rejected after an extern declaration; record and repair in P0-7. |

## Performance and Part B evidence

Raw machine-readable data is committed under `research/performance/`:

- `lex-bc-stage1-final-20261225.json` — SHA-256 `006c2ccd62a1e663c65dd0982cafa426bd502475589323c82f58214075d7c8a2`
- `lex-bc-llvm-o2-outside-compiler-20261224.json` — SHA-256 `67e281e520380fb69b0dd1c655a45e5061f9021e217aa27f1aeb6dbb2ed3a1d5`

Final measurements used ten samples per workload, identical generated inputs, isolated build/output directories and the committed `research/performance/lex_bc_perf_base.py` measurement path. Revisions: Stage 1 base `82c64bc8b900b621b12cee5b0144d3bc77f1583b`, lexer repair #240 `d49771c8d07e370924e8a1dc25898631602bc4ac`, and final #256/main `a25cafad31506e49557278e2a1b21492f06aace9`. Machine: Intel Xeon E5-1650 @ 3.20GHz, 12 CPUs, WSL2 kernel `6.18.58.1-microsoft-standard-WSL2`, Rust/Cargo `1.100.0`, LLVM `23.1.6`, GCC `13.3.0`.

| Workload | Base median | #240 median | #256/main median | Observation |
|---|---:|---:|---:|---|
| compile_generics | 10.175367 s | 0.800344 s | 0.798208 s | Lexer repair accounts for the gain; Stage 1 is neutral within noise |
| compile_modules | 5.557672 s | 1.403024 s | 1.404614 s | Lexer repair accounts for the gain; Stage 1 is neutral within noise |
| compile_matching | 19.336416 s | 0.793282 s | 0.777803 s | Lexer repair accounts for the gain; Stage 1 is neutral within noise |
| rt_division | 0.616827 s | 0.607384 s | 0.601577 s | Runtime result; not the previous 0.16 s artifact |
| rt_shift | 0.656919 s | 0.657755 s | 0.667903 s | Runtime result; slightly slower on #256/main |
| rt_elements | 0.794424 s | 0.787458 s | 0.802046 s | Runtime result; within noise |
| rt_struct_copy | 1.358629 s | 1.394011 s | 1.373217 s | Runtime result; within noise |

The earlier `0.16 s` runtime values were invalid: the ad-hoc rerun timed the compiler `compile` command for the runtime workloads and executed the produced program only once. It therefore measured compiler/driver overhead rather than the committed runner's ten runtime executions of the 200M-turn programs. The corrected run uses the committed runner's `kind == "runtime"` branch, which times the executable for every sample and checks stable output.

The compile improvement is already present at #240 (`d49771c`, merge of #240). The three-revision comparison shows that the Stage 1 code in #256 is neutral within measurement noise for the compile workloads.

Compiler binary sizes: base `117,217,752` bytes; #240 `117,220,664` bytes; #256/main `117,438,152` bytes. The historical Stage 1 base record names LLVM `23.1.7`; this final machine observed `23.1.6`, so this is a same-machine comparison with that documented toolchain difference. No source optimisation or tuning was performed in this PR. Slower runtime results are reported as observed.

The O2 JSON is a report-only experiment: emitted IR was optimized outside the compiler, then linked with the same runtime. Its measured medians are:

| Workload | O0 median | O2 median |
|---|---:|---:|
| division | 0.61 s | 0.49 s |
| shift | 0.63 s | 0.25 s |
| elements | 0.76 s | 0.22 s |
| struct copy | 1.24 s | 0.14 s |

This does not authorize enabling O2 in Logicodex. Required proofs remain runtime checks/IDs, wrapping arithmetic, threads, freestanding targets, differential output and code-size policy.

## Owner decisions needed before Stage 2

1. Accept this Stage 1 report.
2. Provide the Malay glossary for P0-8.
3. Approve a scoped card for printing a `STR` variable, field and function result as text rather than length.

D7 default-parameter enforcement, DF-7 and the P0-7 extern parser defect already have owners and cards; they are work items, not pending decisions. Duplicate parameters and plain-enum variants were rejected since #243 and are not open findings.
