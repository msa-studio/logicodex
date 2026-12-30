# Card 7c measurements

## Method

All figures below are explicitly marked **measured** or **inferred**.

- **Machine (measured):** WSL2, `Linux DESKTOP-VRBCCK7 6.18.58.1-microsoft-standard-WSL2`, x86_64; Intel Xeon E5-1650 @ 3.20 GHz, 12 logical CPUs.
- **Build (measured):** release `target/release/logicodex`, Rust/Cargo 1.100.0, compiler LLVM 23.1.7; optimization comparison used `/usr/lib/llvm-23/bin/opt` 23.1.6 with `-passes=default<O2>`, `/usr/lib/llvm-23/bin/llc` 23.1.6 with `-O3 -relocation-model=pic`, then `cc` normal link.
- **Runs (measured):** two wall-clock process runs per case in section 2. Sections 1 and 3 state their own method and machine.
- **Normal build command (measured):** `logicodex compile --profile std --emit-ir -o OUT FILE`, then execute `OUT`.
- **Optimized build command (measured):** normal build's `FILE.ll` → `opt -passes='default<O2>'` → `llc -O3 -relocation-model=pic` → `cc` with the emitted runtime assembly.
- Process start is included in every wall-clock number of section 2. No claim is made that two samples are a confidence interval.

## 1. Passing a buffer: by value and by `INOUT`

A single process run of a small buffer mostly measures program start (about 1 ms), so each case calls the function in a loop: 20,000,000 calls for 64 bytes, 5,000,000 for 1,024 and 400,000 for 16,384; 2,000,000 for text. The function reads one byte at a changing index. All figures in this section are **measured** by the reviewer: Linux x86_64, Intel Xeon 2.30 GHz, 2 CPUs, LLVM 23.1.7 for every step, median of five runs, 1 ms start time subtracted, loop included. Nanoseconds for each call. Outputs were identical in all columns.

```text
function pick(a: [U8; N], i: I64) -> I64 begin return a[i] as I64; end          // by value
function pick(INOUT a: [U8; N], i: I64) -> I64 begin return a[i] as I64; end    // INOUT
```

| Buffer | Mode | Today | O2 + llc | O2 + llc, `pick` not inlined |
|---:|---|---:|---:|---:|
| `[U8; 64]` | by value | 28.1 | 1.1 | 2.4 |
| `[U8; 64]` | `INOUT` | 1.2 | 0.3 | 0.6 |
| `[U8; 1024]` | by value | 220.7 | 8.3 | 13.3 |
| `[U8; 1024]` | `INOUT` | 1.1 | 0.3 | 0.6 |
| `[U8; 16384]` | by value | 3,095 | 72 | 100 |
| `[U8; 16384]` | `INOUT` | 1.3 | 0.3 | 0.6 |
| `STR[64]` | by value | 25.9 | 0.4 | 2.0 |
| `STR[64]` | `INOUT` | 1.3 | 0.3 | 0.6 |
| `STR[1024]` | by value | 272.8 | 9.0 | 13.5 |
| `STR[1024]` | `INOUT` | 1.3 | 0.3 | 0.6 |
| `STR[4096]` | by value | 1,076 | 38 | 33 |
| `STR[4096]` | `INOUT` | 2.1 | 0.3 | 0.6 |

**Stack of `pick`, from the machine code (measured):** by value 1,032 bytes for `[U8; 1024]` and 16,392 bytes for `[U8; 16384]`; `INOUT` reserves none for the buffer.

`STR[N]` has a limit of 4,096 bytes, so the size 16,384 uses an array. `bytes.feed` takes its part by `INOUT`; its own work for each byte (CRC-32, eight steps) is far larger than the cost of the call.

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

The RFC compares revisions on the same host. The reviewer built the three revisions as release compilers and ran them in random order, 15 samples each (**measured**; same machine as section 1):

| Input | `a25cafad` | `c462386` (Stage 2) | `5315ad1` (this base) | Noise of the base revision |
|---|---:|---:|---:|---:|
| `generics_sources(100)`, median | 0.1028 s | 0.1077 s (+4.8%) | 0.1088 s (**+5.8%**) | 13.2% |
| `generics_sources(400)`, median | 0.3471 s | 0.3647 s (+5.1%) | 0.3738 s (**+7.7%**) | 11.0% |
| `generics_sources(100)`, fastest | 0.0991 s | 0.1042 s | 0.1049 s (+5.9%) | |
| `generics_sources(400)`, fastest | 0.3383 s | 0.3568 s | 0.3601 s (+6.4%) | |

The noise is above 10%, so RFC section 8.4 item 3 says to report and not to gate. Medians and fastest runs agree on a slowdown of about 6 to 8% since `a25cafad`. Most of it was present at the end of Stage 2; Stage 3 adds about 1 to 3%. It is listed for the Owner under `OD-MOD-BC-PERF-PRACTICAL-01`.

On the agent's machine, ten samples of the base gave a median of 0.2933 s (**measured**). It is not compared with the committed 0.2625 s, because that number comes from another session.

**Release binary (measured):** `a25cafad` 109,896,784 bytes, `c462386` 110,218,496, `5315ad1` 110,380,896: +0.4% since `a25cafad`. The limit across LEX-BC is 5%.
