# Card 7c measurements

## Method

All figures below are explicitly marked **measured** or **inferred**.

- **Machine (measured):** WSL2, `Linux DESKTOP-VRBCCK7 6.18.58.1-microsoft-standard-WSL2`, x86_64; Intel Xeon E5-1650 @ 3.20 GHz, 12 logical CPUs.
- **Build (measured):** release `target/release/logicodex`, Rust/Cargo 1.100.0, compiler LLVM 23.1.7; optimization comparison used `/usr/lib/llvm-23/bin/opt` 23.1.6 with `-passes=default<O2>`, `/usr/lib/llvm-23/bin/llc` 23.1.6 with `-O3 -relocation-model=pic`, then `cc` normal link.
- **Runs (measured):** two wall-clock process runs per case. Compiler `compile_generics` was run ten times because its RFC comparison uses the committed ten-sample method.
- **Normal build command (measured):** `logicodex compile --profile std --emit-ir -o OUT FILE`, then execute `OUT`.
- **Optimized build command (measured):** normal build's `FILE.ll` → `opt -passes='default<O2>'` → `llc -O3 -relocation-model=pic` → `cc` with the emitted runtime assembly.
- Process start is included in every wall-clock number. No claim is made that two samples are a confidence interval.

## 1. `bytes` module: value and `INOUT`

For 16,384 bytes, the language's `STR[N]` limit requires four 4,096-byte `bytes.feed` calls. The output was identical between normal and optimized executables in every case.

| Buffer | Mode | Normal run 1 / 2 (s) | O2+llc run 1 / 2 (s) | Output |
|---:|---|---:|---:|---|
| 64 | by value | **measured** 0.001307 / 0.001246 | **measured** 0.001207 / 0.001197 | identical, `64` |
| 64 | `INOUT` | **measured** 0.001525 / 0.001104 | **measured** 0.001201 / 0.001157 | identical, `64` |
| 1,024 | by value | **measured** 0.001416 / 0.001204 | **measured** 0.001119 / 0.001254 | identical, `1024` |
| 1,024 | `INOUT` | **measured** 0.001347 / 0.001176 | **measured** 0.001203 / 0.001064 | identical, `1024` |
| 16,384 | by value | **measured** 0.001303 / 0.001137 | **measured** 0.001222 / 0.001151 | identical, `16384` |
| 16,384 | `INOUT` | **measured** 0.001257 / 0.001221 | **measured** 0.001194 / 0.001131 | identical, `16384` |

The by-value probe uses a local copy passed to `bytes.feed`; the `INOUT` probe passes the local buffer directly. This is a direct `bytes`-module probe, not a claim about a future view ABI.

**Stack storage:** the IR records a text aggregate `{ i32, [N x i8] }`. The buffer payload plus length field is therefore **inferred** as `N+4` bytes before alignment: 68 bytes for 64, 1,028 for 1,024 and 4,100 for 4,096. The 16,384 case uses four 4,096-byte buffers/calls, so the payload lower bound is **inferred** as 16,400 bytes across those buffers. `Sums` is a separate five-field aggregate; its exact frame total is not claimed from this probe.

## 2. Tool workloads

### `count`, 100,000 lines and 1,000 keys

The input was generated as `key0` through `key999`, repeated 100 times, with one newline per line. A fixed-path copy of the committed `count` module was compiled so the same program could be run through both pipelines; output hashes were identical (`5d3f04a4f3d25e7e0c60c420a871f0acd54b333f4f892545d4881bed92c02782`).

- Normal: **measured** 6.961203 s / 6.957240 s.
- O2 + llc + normal link: **measured** 0.717713 s / 0.729194 s.
- Compile of this fixed workload: **measured** 0.220809 s.
- Output identical across both builds: **measured YES**.

The public `logicodex tool count FILE` wrapper was also run twice as a separate end-to-end observation: **measured** 7.243108 s / 7.220498 s. It was not relinked separately because the wrapper is part of the compiler binary; the fixed-path module measurement is the valid normal-vs-O2 comparison.

### `bytes` public tool at 64, 1,024 and 16,384 bytes

The public wrapper was run twice per file: **measured** 0.207224 / 0.209017 s, 0.212326 / 0.208895 s and 0.208387 / 0.207485 s respectively. Each pair produced identical output. These wrapper figures include temporary-folder creation, compilation and link, so they are not substituted for the module figures above.

## 3. `compile_generics` against the 2% RFC limit

The committed generator `generics_sources(100)` was used: 26,308 source bytes, SHA-256 `4166097fad7597999aa48c2fe123efc1900031564dd2be11e30aa5f0744ea385`, output `9900` in all ten runs.

- Current main, ten **measured** compile samples: `0.2950, 0.2934, 0.2871, 0.2892, 0.2925, 0.2967, 0.3107, 0.2902, 0.2953, 0.2933` seconds.
- Median: **measured** `0.2933 s`; min `0.2871 s`; max `0.3107 s`.
- Against the committed `a25cafad` median `0.2625 s`, the current median is **inferred comparison** `+11.75%`, above the RFC's 2% reference limit.
- The comparison is a report to the Owner, not a repair or authorization for OPT-1.
