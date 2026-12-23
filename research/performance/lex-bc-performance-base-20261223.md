# LEX-BC performance base (2026-12-23)

Report only. No budget is applied, nothing is gated, and no code was optimized.

Authority: LEX-00 report section 7, `OD-LEX-00-01` section 3.8, `OD-LEX-HF7-01` section 6.

## Summary

- Performance base: `82c64bc8b900b621b12cee5b0144d3bc77f1583b`.
- Runtime noise N is at most 4.9% on the base. Compile-time N is 9.2% to 12.6% on the base, so `compile_modules` (above 10%) cannot be gated.
- HF-7 (`472125c` to `82c64bc`): the struct-copy workload takes 2.82 times as long (+182%) and its code section grows by 813 bytes. No other workload's time moves by more than its N; the `compile_generics` executable also grows (`.text` +3,200 bytes).
- HF-2 (`e7cea2f^` to `e7cea2f`): the checked division and shift workload takes 36.9% longer and its code section grows by 350 bytes.
- Compile time grows much faster than linearly with function count (see the last section).

N = (max - min) / median. Times are wall-clock seconds for one process (`time.perf_counter`).

## Host and toolchain

| Item | Value |
|---|---|
| CPU | Intel(R) Xeon(R) CPU E5-1650 0 @ 3.20GHz, 12 logical CPUs |
| Kernel | 6.18.58.1-microsoft-standard-WSL2 (WSL2) |
| rustc / cargo | rustc 1.100.0 (0ef1bc386 2026-11-09) / cargo 1.100.0 (3acc79c0c 2026-11-05) |
| LLVM | 23.1.7, pinned (`LLVM_CONFIG_PATH`) |
| Linker driver | cc (Ubuntu 13.3.0-6ubuntu2~24.04.2) 13.3.0 |
| `RUSTFLAGS` | `-L$LLVM_SYS_231_PREFIX/lib` |
| Load average before / after | 0.99, 1.05, 1.04 / 1.78, 1.95, 1.52 |

No other measurement or build ran at the same time. Background agent processes were present; `top` showed 97.7% idle before the run.
The raw file records `llvm: 18.1.3` because the runner then asked the `llvm-config` on `PATH`; the builds used the pinned 23.1.7. The runner is fixed.

## Commands

```sh
S=/home/msastudio/perf-scratch-lexbc   # outside the repository
for r in 82c64bc 472125c e7cea2f; do git worktree add --detach $S/wt-$r $r; done
git worktree add --detach $S/wt-e7cea2f-parent 'e7cea2f^'
python3 -B research/performance/lex_bc_perf_base.py $S --samples 10 --builds 5
```

The runner builds each revision with `CARGO_TARGET_DIR=$S/target-<name> cargo build --release --bin logicodex`.
It compiles each workload with `logicodex compile --profile std -o $S/bin/<name>/<workload> $S/src/<workload>/main.ldx`, then runs the executable.
One warm-up per item is discarded, and the two revisions alternate and swap order each round.
Raw results are in `$S/results.json`, not committed, SHA-256 `e1d590386610e422297310f13346ff91f1df0fbb4eb82b242d17807c07bff9b7`.

## Compiler revisions

| Name | Commit | Compiler bytes |
|---|---|---|
| 82c64bc | `82c64bc8b900b621b12cee5b0144d3bc77f1583b` | 109,679,584 |
| 472125c | `472125c72688c4ef64c2a1d78c5f753a20b6f724` | 109,675,664 |
| e7cea2f | `e7cea2f7969c915c465bc0270b660200466a20cd` | 109,654,048 |
| e7cea2f-parent | `233397a0f5e85aafb8121849986ab39c0486195b` | 109,645,920 |

## Workloads

The generators are in the runner. The hash covers each file's name, length and text, in name order.

| Workload | Content | Source bytes | SHA-256 | Program output |
|---|---|---|---|---|
| `compile_generics` | 100 functions using generic functions and a generic enum | 26,308 | `7c445bb35c0b4ed223ad733986cf1e6da445f16a6d50c85b7b0abefbe42cb0ef` | 9900 |
| `compile_modules` | 10 imported modules, 40 public functions each | 76,994 | `1ed2951d137bae407ee092142fef66ff6add6bf140406f0d284d03970e0d9ab9` | 20600 |
| `compile_matching` | 50 functions, each a 12-arm enum `match` | 32,239 | `e9e8962dcb60a483d18b6df4cbbb6e5b2cc7efbc95ff74cd8daf5ad0b3d9cc87` | 2600 |
| `rt_division` | 60M turns, two checked divisions by varying divisors | 265 | `be3baf347ef6796cf4852dea060e06f9b2d5a5d5ef1ec071a824b949668f999c` | 54014995650 |
| `rt_shift` | 120M turns, `<<` and `>>` by varying counts | 258 | `07c5b6fdef14189cd7c67f45c4edd4af10577b3da2baa4f13acbeae2eb508c5d` | 8226446137 |
| `rt_elements` | 200M turns, array element reads and writes | 554 | `8ca2daaf2b24f06bd3c53ade28c1f24b74462c6f56a5efd141398dac8f97378f` | 505943 |
| `rt_struct_copy` | 100M turns, copies of an 8-field struct (assign, array element, `let`, argument) | 752 | `09525e35292b616209d93d2b1340db8ce3d6d8de07822801284f76893d3e7f26` | 171004 |
| `rt_hf2` | 60M turns, checked `/`, `%`, `<<`, `>>` | 317 | `b16428080a6b6810c0febad84e39d70b8fc1adba47f38523d940b152d5ece17d` | 388984 |

## Base: `82c64bc`

| Item | median s | min | max | N |
|---|---|---|---|---|
| `compile_generics` (compile) | 0.8136 | 0.7667 | 0.8440 | 9.5% |
| `compile_modules` (compile) | 0.9672 | 0.8925 | 1.0140 | 12.6% |
| `compile_matching` (compile) | 0.9764 | 0.9117 | 1.0016 | 9.2% |
| `rt_division` (runtime) | 0.6076 | 0.6039 | 0.6184 | 2.4% |
| `rt_shift` (runtime) | 0.6382 | 0.6352 | 0.6436 | 1.3% |
| `rt_elements` (runtime) | 0.7740 | 0.7669 | 0.8047 | 4.9% |
| `rt_struct_copy` (runtime) | 1.3624 | 1.3549 | 1.3833 | 2.1% |
| compiler cold build | 49.7095 | 49.4067 | 52.1756 | 5.6% |
| compiler build after `touch src/lib.rs` | 39.3967 | 38.9570 | 40.2883 | 3.4% |

Release compiler: 109,679,584 bytes. `rt_hf2` is measured only for the HF-2 comparison.

## LEX-HF-7 cost: `472125c` to `82c64bc`

| Workload | `472125c` median s | N | `82c64bc` median s | N | Time delta | File bytes | `.text` bytes |
|---|---|---|---|---|---|---|---|
| `compile_generics` | 0.7982 | 11.8% | 0.8136 | 9.5% | `+1.9%` | 35,176 to 39,272 (+4,096) | 19,376 to 22,576 (+3,200) |
| `compile_modules` | 0.9662 | 10.9% | 0.9672 | 12.6% | `+0.1%` | 69,504 to 69,504 (+0) | 44,234 to 44,234 (+0) |
| `compile_matching` | 0.9469 | 13.6% | 0.9764 | 9.2% | `+3.1%` | 29,616 to 29,616 (+0) | 15,969 to 15,969 (+0) |
| `rt_division` | 0.6071 | 1.5% | 0.6076 | 2.4% | `+0.1%` | 16,000 to 16,000 (+0) | 1,863 to 1,863 (+0) |
| `rt_shift` | 0.6357 | 1.5% | 0.6382 | 1.3% | `+0.4%` | 15,992 to 15,992 (+0) | 1,759 to 1,759 (+0) |
| `rt_elements` | 0.7717 | 3.0% | 0.7740 | 4.9% | `+0.3%` | 15,984 to 15,984 (+0) | 2,449 to 2,449 (+0) |
| `rt_struct_copy` | 0.4832 | 8.2% | 1.3624 | 2.1% | `+182.0%` | 16,016 to 16,016 (+0) | 2,423 to 3,236 (+813) |

Both revisions print the same value for every workload. Executable file sizes are page-rounded, so `.text` (GNU `size`) is also given.
The compiler itself grows by 3,920 bytes.

## LEX-HF-2 result: `e7cea2f^` to `e7cea2f`

| Workload | `e7cea2f-parent` median s | N | `e7cea2f` median s | N | Time delta | File bytes | `.text` bytes |
|---|---|---|---|---|---|---|---|
| `rt_hf2` | 0.4718 | 1.8% | 0.6458 | 2.6% | `+36.9%` | 15,936 to 16,056 (+120) | 1,672 to 2,022 (+350) |

The compiler itself grows by 8,128 bytes.

## Samples (seconds)

```text
compile_generics 82c64bc: 0.7667, 0.7872, 0.8271, 0.8422, 0.7904, 0.8296, 0.8283, 0.7875, 0.8440, 0.8000
compile_generics 472125c: 0.7405, 0.8168, 0.8347, 0.8280, 0.7750, 0.8036, 0.8085, 0.7639, 0.7928, 0.7649
compile_modules 82c64bc: 0.9749, 1.0140, 0.9760, 0.9671, 0.9672, 0.8925, 0.9041, 0.9069, 0.9245, 0.9759
compile_modules 472125c: 0.9819, 0.9688, 0.9747, 0.9635, 1.0021, 0.9800, 0.8967, 0.9132, 0.9021, 0.9491
compile_matching 82c64bc: 1.0016, 0.9546, 0.9860, 0.9117, 0.9831, 0.9820, 0.9656, 0.9489, 0.9707, 0.9897
compile_matching 472125c: 0.9102, 0.9110, 0.9482, 0.9700, 0.9457, 0.9004, 0.8677, 0.9968, 0.9917, 0.9942
rt_division 82c64bc: 0.6060, 0.6123, 0.6184, 0.6045, 0.6064, 0.6082, 0.6087, 0.6039, 0.6097, 0.6069
rt_division 472125c: 0.6097, 0.6125, 0.6071, 0.6083, 0.6127, 0.6070, 0.6034, 0.6051, 0.6038, 0.6069
rt_shift 82c64bc: 0.6366, 0.6381, 0.6406, 0.6398, 0.6436, 0.6391, 0.6354, 0.6352, 0.6366, 0.6384
rt_shift 472125c: 0.6366, 0.6357, 0.6356, 0.6347, 0.6377, 0.6337, 0.6346, 0.6426, 0.6410, 0.6331
rt_elements 82c64bc: 0.7767, 0.8047, 0.7700, 0.7766, 0.7709, 0.7689, 0.7811, 0.7799, 0.7714, 0.7669
rt_elements 472125c: 0.7698, 0.7731, 0.7896, 0.7768, 0.7703, 0.7800, 0.7687, 0.7691, 0.7765, 0.7666
rt_struct_copy 82c64bc: 1.3595, 1.3549, 1.3833, 1.3569, 1.3632, 1.3583, 1.3720, 1.3616, 1.3669, 1.3663
rt_struct_copy 472125c: 0.4781, 0.4863, 0.4804, 0.4668, 0.5065, 0.4899, 0.4775, 0.4841, 0.4822, 0.4978
rt_hf2 e7cea2f: 0.6477, 0.6439, 0.6383, 0.6548, 0.6511, 0.6432, 0.6502, 0.6433, 0.6408, 0.6479
rt_hf2 e7cea2f-parent: 0.4727, 0.4722, 0.4752, 0.4710, 0.4750, 0.4714, 0.4669, 0.4713, 0.4670, 0.4740
build_cold 82c64bc: 52.1756, 49.4328, 49.4067, 49.7095, 49.8178
build_touch_lib_rs 82c64bc: 39.3987, 38.9570, 40.2883, 39.3967, 39.3612
```

## Limitations

- No optimized/unoptimized comparison: the compiler has no optimization-level option. Native code always uses LLVM codegen `Aggressive` and no IR pass pipeline is run.
- One WSL2 host, no CPU pinning or frequency control. Load average stayed near 1 before the run although `top` showed the CPU idle.
- Times include process start. Compile times include `cc` assembly and linking.
- A delta within N is noise, not a change. N from 10 samples is a range, not a confidence interval.
- Runtime workloads are small single-function loops and do not represent application programs.
- `rt_struct_copy` is copy-dominated, so it is an upper-end case for the HF-7 cost, not a typical one.

## Findings from building the workloads

- **Workload adjusted for DF-14.** A first version of `rt_struct_copy` read an older array element after its source changed. It printed 44682 on `82c64bc` and 49788 on `472125c`. An independent model of value semantics gives 44682: the difference is the address-copy defect HF-7 fixed. The final workload reads each copy before its source changes.
- **Workload adjusted for DF-13.** A first version of `rt_hf2` had two `let`s inside the loop. It exited 139 (stack overflow, 8 MiB limit) when built by `e7cea2f` or its parent, and printed 388984 on `82c64bc`. With the `let`s before the loop, all three print 388984. This is the loop-storage defect LEX-HF-6 fixed, so no new owner question is raised.
- **Compile time and function count.** Single-sample probes on `82c64bc`, taken while sizing inputs, not part of the measurements above:

| Input | Functions | Compile s |
|---|---|---|
| generics generator | 250 / 500 / 1000 | 3.97 / 13.72 / 56.70 |
| modules generator, 15 and 30 modules of 80 | 1200 / 2400 | 5.06 / 16.80 |

  Doubling the count costs about 3.3 to 4.1 times as long. The cause was not investigated.
- A function whose body is only an exhaustive enum `match` with a `return` in every arm is rejected for lack of a guaranteed return path (`TypeMismatch`). `compile_matching` adds a trailing `return`.

## Post-fix compile remeasurement: lexer linearization

The lexer fix was measured at candidate HEAD `64e00614dc4fedb18f23359eb748fc68f8f53372` before source changes were committed. Runtime results above were not remeasured or changed. Each workload has 10 post-fix samples; the input size was increased until every compile median exceeded 0.5 seconds.

| Workload | Shape | Source bytes | SHA-256 | Median s | Min | Max | N |
|---|---|---:|---|---:|---:|---:|---:|
| `compile_generics_400` | 400 generic-using functions | 105,808 | `fad318aff3f36512d294376926f86802b7188a73ea80ad8c2d3cd7f60fdc8460` | 0.6297 | 0.6232 | 0.6341 | 1.72% |
| `compile_modules_15x80` | 15 modules × 80 public functions | 232,054 | `e5dfd15b18171af0d034b3328055aa7136df153acf61da3871771396ca29985a` | 1.0547 | 1.0414 | 1.0784 | 3.51% |
| `compile_matching_250` | 250 functions × 12-arm enum match | 162,955 | `e2afa2fccd13db7bd0ea1460c9b15b205953339402bb56c54283bc0b3e9b9c22` | 0.5622 | 0.5541 | 0.5960 | 7.45% |

Exact post-fix command used the existing workload generators with parameters `(400)`, `(15, 80)` and `(250, 12)`, `cargo build --locked --release --bin logicodex`, then `logicodex compile --profile std` for each input, with the same pinned LLVM environment. Raw JSON is outside the repository at `/home/msastudio/perf-scratch-lex-linear-20261223-large/compile-results.json`, SHA-256 `418bef5d80d0b1ecf9fd6449f0b95374b29d4de4728d663c700dda4bd818b011`.
