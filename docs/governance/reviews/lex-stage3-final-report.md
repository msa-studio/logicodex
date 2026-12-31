# LEX-BC Stage 3 final report

**Owner decision:** accepted on 2026-12-31 by `OD-LEX-BC-CLOSE-01`, which also closes LEX-BC. The text below is the report as it was submitted, with section 3.1 added at closure.

This is a report and a recommendation. It does **not** accept Stage 3 and does **not** close LEX-BC. Stage 3 remains ACTIVE until the Owner decides otherwise.

## 1. Identity

| Item | Value |
|---|---|
| Base (`main`) | `1e18f9fe418660acff3fe77846493614d0ed0704` (PR #298) |
| V6b source candidate | `632a534baaaf63e2f9c7358259d3076369edbefd` (`refactor(tools)`), after `b49d947` (tests) |
| Report | written on top of the source candidate, in a documentation-only change |
| V6b PR | #299 |

## 2. Cards and PRs

PR state and merge commits were read from GitHub (`gh pr view`); all listed PRs except #299 (V6b, this PR) are merged.

| Card | PR | Merge | Result |
|---|---|---|---|
| 1 | #278 | `02d16dc` | Stage 3 activation, `None?`, build paths |
| 1b | #282 | `073ed35` | calls through fields, `FN` self-reference, messages |
| 2 | #279 | `b9cc587` | writing through a chain |
| 3 | #280 | `11e6dac` | `replace` and `swap` |
| 4 | #281 | `d1e8809` | generic structs |
| 5 | #283 | `a58d851` | integer parameters |
| 6 | #284 | `6af3529` | array fill `[v; N]` |
| 7a | #286 | `2c6a5d8` | four Logicodex tools |
| 7b | #287 | `5315ad1` | `logicodex tool` command |
| 7c | #289 | `46fcbdc` | interim report, measurements, P0-5 packet |
| V1 | #292 | `17d9e63` | read-only array views `[]T` |
| V2 | #293 | `f6d6f36` | read-only text views `STR[]` |
| V3 | #294 | `6cbdd29` | checked read-view parts |
| V4 | #295 | `2e48e5c` | writable array views `UBAH []T` |
| V5 | #296 | `9313173` | writable text views `UBAH STR[]` |
| V6a | #297 | `5d42828` | RFC 5.5 exit workloads |
| V6b | #299 | this PR | tools use views; this report |

Repairs found during the sequence:

| Repair | PR | Merge | Status |
|---|---|---|---|
| LEX-HF-8, a function value hides a same-named function | #285 | `bd0e5c7` | repaired, merged |
| LEX-HF-9, user functions named like C-library functions | #288 | `5bb8780c8083ecd038f54d89dad2c11762a11b1f` | repaired, merged |
| LEX-HF-10, moved later `INOUT` argument | #290 | `1274d8caa29c46010a983c1cfa1a31dc5a17fc2f` | repaired, merged |
| LEX-HF-11, executable stack | #298 | `1e18f9fe418660acff3fe77846493614d0ed0704` | repaired, merged |

The `_start` linker failure (section 5) is a different finding and is **still open**.

## 3. RFC 5.5 workload proof

| Workload | Proving tests | Extent |
|---|---|---|
| Token classifier | `token_classifier_matches_model` | proven |
| Module path normalizer | `path_normalizer_matches_model` | proven |
| Diagnostic formatter | `diagnostic_formatter_matches_model` | proven |
| Binary record decoder | `binary_decoder_matches_model` | proven |
| Generic sort and search | `sort_module_orders_and_finds_values_above_two_to_the_63`, `sort_module_handles_empty_one_and_a_partly_filled_array`, `sort_module_orders_a_user_struct_with_equal_keys` | proven |
| Fixed-capacity vector with owned text | `fixed_vector_of_owned_text_matches_model` | proven, in the form that RFC 5.5 sets |
| Fixed-capacity map with owned text | `count_module_insert_find_and_capacity`, `count_module_replace_remove_and_swap`, `count_module_rejects_use_after_move` | proven, in the form that RFC 5.5 sets |

The first four tests and the vector test are in `tests/lex_bc_workloads/`; the sort and count tests are in `tests/lex_stage3_card7a_tools.rs`.

RFC 5.5 sets the limit of the last two rows: the text is held in a struct, the container is filled with `[None; N]`, and an element is taken out with `replace`. `Vector<T, N>` in `tests/lex_bc_workloads/` is generic over the element and the capacity and follows that form. The direct form `FixedVec<STR[8], 4>` stays rejected with `LDX-0097` (`a_fixed_vector_of_owned_text_stays_rejected`, `tests/lex_stage3_card6_array_fill.rs`), as RFC 5.5 states. Reading an owned element in place is still not possible (section 5.1).

### 3.1 Added at closure

RFC section 9 also asks for a Malay twin with the same canonical HIR, and for no new undefined symbol in freestanding and WebAssembly builds. `tests/lex_bc_closure.rs` proves both: `malay_twin_has_the_same_canonical_hir`, `malay_twin_has_the_same_ir_and_output` and `freestanding_and_wasm_get_no_new_undefined_symbol`.

## 4. V6b tool changes

Only signatures changed, in six files under `tools/ldx/`, plus new tests. No compiler (`src/`), dictionary (`dict/`) or MOD-01 file changed.

| Function | Change |
|---|---|
| `sort.number`, `tolerance.digits`, `tolerance.parse`, `lines.put` | text argument is now `STR[]` |
| `tolerance.add`, `bytes.feed` | text argument is now `STR[]`; the report or sums argument stays `INOUT` |
| `tolerance_main.check`, `lines.next` | `path` is now `STR[]`; other arguments stay `INOUT` |
| `count.index_of` | `wanted` is now `STR[]`; the table stays `INOUT` |
| `sort.sort`, `sort.sink_down` | `UBAH a: []T`; the `const N` parameter is gone |
| `sort.position` | `a: []T`; the array is no longer passed by value |

Functions that write keep `UBAH`/`INOUT`. `SINK` stays for consumed values.

New tests: `tool_modules_read_literals_and_parts` and `sort_module_sorts_a_part_of_a_struct_field`. The reviewer added the vector workload (section 3) in English and Malay.

## 5. Open findings

### 5.1 Carried from the Card 7c interim report, section 4

Re-checked with a release compiler built from `632a534`.

| Finding | Current probe |
|---|---|
| Array literal or fill only in a `let` | reproduced, `LDX-0026` |
| `[Some(250); 2]` does not infer `Option<U8>` from the annotation | reproduced, `LDX-0030` |
| Owned record inside `Option` cannot be read in place | reproduced, `LDX-0085` |
| `a[1].f(5)` needs a local first | reproduced, `LDX-0156` |
| Wrong missing-field text for `s.zz(1)` | reproduced, `LDX-0125` says function `s.zz` was not found |
| A message exposes `logicodex_sleep` | reproduced, `LDX-0069` |
| Second diagnostic for `Ph<4294967300>` | checked, **not reproduced**: two simple forms gave only `LDX-0129`. The historical finding is kept |
| Files that are not UTF-8 cannot be read | reproduced with the `bytes` tool, exit 4 |
| No real program arguments | carried over; not probed |
| `count` is slow without optimization passes | about 7.3 s for 100,000 lines and 1,000 keys (section 6.1); with LLVM `default<O2>` the same tool runs about 11 times faster (section 6.5). OPT-1 covers this |
| A user function named `_start` fails only in the linker | reproduced, `multiple definition of '_start'`; **open** |

### 5.2 V6a findings

| Finding | Current probe |
|---|---|
| No way to query the capacity of a `UBAH STR[]` parameter; the caller passes it separately and a too-large value is not detected by the module | carried over from V6a |
| Matching an enum with a text payload consumes the value | reproduced, `LDX-0031` |
| `text_eq` does not accept a literal | reproduced, `LDX-0101` |
| `text_append_i64` is signed only; `U64` above 2^63 needs a helper | carried over from V6a |

## 6. Measurements

All figures in this section are **measured**, from one session, unless marked otherwise.

- **Artifact:** scratch file `v6b-measurements.json`, SHA-256 `211d49d95dfc87b40159b67e5eff531ed2ae556cfcd456882c076f77182ccbb2`; procedure script `v6b_measure.py`. Neither is committed to the repository.
- **Host:** WSL2, `Linux-6.18.58.1-microsoft-standard-WSL2-x86_64`, glibc 2.39.
- **Pinning:** `taskset -c 2` (the session saw 1 CPU). The `cargo`/`rustc` process gate was empty at the start.
- **Load:** before `18:33:29 up 6:38, load average 0.78, 0.88, 0.98`; after `18:36:32 up 6:41, load average 1.22, 1.03, 1.02`. Duration 183.4 s.
- **Toolchain (checked after the session, not recorded in the JSON):** rustc and cargo 1.100.0 (`rust-toolchain.toml`), pinned LLVM 23.1.7.
- **Revisions:** `a25cafad31506e49557278e2a1b21492f06aace`, `5315ad187ce1d424ba2a29e0ca7d5446be82c7d9`, `632a534baaaf63e2f9c7358259d3076369edbefd` (V6b). Each built with `cargo build --locked --release --bin logicodex` in its own worktree and target directory.
- **Sampling:** 11 wall-clock runs per case, the first discarded; median of 10. Revisions ran one after the other, not alternated. Noise = `(max-min)/median`.

### 6.1 Tool run time

"Before" is `5315ad1`, **not** the V6b base `1e18f9f`. The difference therefore includes every compiler and tool change between `5315ad1` and V6b, and does not isolate V6b.

Each tool was compiled with its own revision's compiler (`compile --profile std --grant storage.read`); only the executable was timed, with arguments on standard input. "Minus start" subtracts the empty-program median: 1.186 ms before (noise 16.2%), 1.164 ms after (noise 18.9%).

| Case | Before raw ms (noise) | After raw ms (noise) | Raw delta | Before minus start | After minus start |
|---|---:|---:|---:|---:|---:|
| `sort`, 10,000 numbers | 20.013 (2.3%) | 20.275 (18.3%) | increase 1.3% | 18.827 | 19.111 |
| `sort` with find | 3.394 (8.2%) | 3.493 (5.4%) | +2.9% | 2.208 | 2.329 |
| `count`, 100,000 lines, 1,000 keys | 7001.203 (1.3%) | 7333.668 (1.5%) | **+4.7%** | 7000.017 | 7332.504 |
| `tolerance`, 100,000 lines | 12.479 (3.2%) | 12.537 (4.9%) | +0.5% | 11.293 | 11.373 |
| `bytes`, 16 KiB | 1.166 (13.3%) | 1.147 (14.9%) | -1.6% | -0.020 | -0.017 |
| `bytes`, 4 MiB | 1.145 (14.0%) | 1.131 (14.1%) | -1.3% | -0.040 | -0.033 |

- **`count` is slower by 332 ms.** This is above the noise of both sides (fastest runs: 6.984 s and 7.324 s). Section 6.5 isolates the cause.
- **The `bytes` rows are not a throughput measurement.** Both inputs are deliberately not UTF-8; both revisions reject them with exit 4, so only start and rejection are timed. Section 6.5 has the throughput on valid text.
- Exit codes match between revisions, and the standard output hash of the first timed run matches for every case. Standard error was not compared in this session.

Input SHA-256:

| Input | Bytes | SHA-256 |
|---|---:|---|
| `numbers.txt` | 68,875 | `cbb74f597e911135e605388b4fbd3d653501996b393a392a90757876c163477d` |
| `count.txt` | 689,000 | `feced2e6e9e3b20e34c2e2e19940f92b18453ab9ec7112946340a3de08214410` |
| `tolerance.txt` | 600,000 | `0186d65a2706035c4944590157ba0d95521ad9e293717a083b21d859cb79698d` |
| `bytes16k.bin` | 16,384 | `a4d80cd14fd693919ee998c73c81d6e2b81f2b6247ab1e2a5a22453f3aab2a24` |
| `bytes4m.bin` | 4,194,304 | `3c90342d1a9c045cd4e11be55810873ab919de4afe181255fb85263edcb7bbf5` |

### 6.2 View call cost against `INOUT`

V6b compiler, normal build, 2,000,000 calls of a function that reads one byte of a `[U8; N]`. Times are whole-process milliseconds.

| N | `INOUT` ms (noise) | `[]U8` view ms (noise) | Raw ratio | Ratio minus start |
|---:|---:|---:|---:|---:|
| 64 | 6.896 (5.1%) | 7.160 (6.3%) | 1.04 | 1.05 |
| 1,024 | 6.872 (2.7%) | 7.028 (5.8%) | 1.02 | 1.03 |
| 4,096 | 6.990 (3.3%) | 7.142 (4.8%) | 1.02 | 1.03 |

No case is above 2x. Not measured here: optimized builds, `UBAH` views and text views.

### 6.3 `compile_generics`

Generator from `research/performance/lex_bc_perf_base.py`; `compile --profile std`, including link.

| Size | `5315ad1` ms (noise) | V6b ms (noise) | Delta |
|---:|---:|---:|---:|
| 100 | 250.269 (3.4%) | 251.346 (3.1%) | increase 1.077 ms, increase 0.43% |
| 400 | 647.855 (6.6%) | 647.755 (2.0%) | -0.099 ms, -0.02% |

`a25cafad` was not timed in this session. The Card 7c report recorded about 6 to 8% slower than `a25cafad` (noise above 10%), against the RFC 8.4 limit of 2%; that item is still with the Owner.

### 6.4 Release binary size

The RFC 8.4 reference is 109,647,776 bytes (MOD-BC record); growth above 5% across LEX-BC goes to the Owner (limit about 115,130,165 bytes).

| Revision | Bytes | Against the RFC reference |
|---|---:|---:|
| `a25cafad` | 109,900,048 | +0.23% |
| `5315ad1` | 110,384,464 | +0.67% |
| V6b `632a534` | 110,435,232 | +0.72% |

V6b is +0.49% over `a25cafad` and +0.05% over `5315ad1`.

### 6.5 Reviewer measurements: `count` and `bytes`

Measured by the reviewer on another host (Linux x86_64, 2 CPUs, `taskset -c 1`), alternating the variants. The tool sources at `5315ad1` and `1e18f9f` are identical. Inputs: `count`, 30,000 lines and 1,000 keys; `bytes`, 500,000 lines of 7 letters.

| Compiler | Tool source | `count`, user time | `count`, user time after `default<O2>` | `bytes`, wall time |
|---|---|---:|---:|---:|
| `5315ad1` | before V6b | 1,244 ms (wall) | — | 64.0 ms |
| V6b | before V6b | 1,240 ms | 114.6 ms | 63.8 ms |
| V6b | V6b | 1,340 ms (+8.1%) | 117.4 ms (+2.4%) | 65.6 ms (+2.4%) |
| V6b | V6b, `index_of` with `INOUT STR[64]` | 1,275 ms (+2.8%) | 116.1 ms (+1.3%) | — |

- The compiler did not become slower. The difference comes from the V6b signatures, mainly `count.index_of`.
- It is not more work. For 4,000 lines the program executes 2,465.7 million instructions with V6b and 2,467.7 million before (cachegrind), 0.08% fewer. With O2 it is 276.2 against 278.2 million.
- The same number of instructions taking longer points to the placement of code or data on the processor. That is an inference; it was not measured directly.
- The signature is kept. After O2 the difference is 2.4%, close to the noise.
- Output, exit code and standard error of the tools before and after V6b were equal in 1,800 random runs (`count`, `bytes`, `sort`, `tolerance`), errors included.

## 7. Validation facts

- `main` at `1e18f9f`: 2,440 tests, 0 failures, and MOD-01 verify PASS (Owner-supplied; PR #298 records the same).
- V6b at `632a534`, focused: `lex_stage3_card7a_tools` 38 passed, `lex_stage3_card7b_tool` 32 passed, `driver::tool` 2 passed; 0 failed.
- V6b candidate, full suite (`cargo test --no-fail-fast`, log named for `e171d86`): exit 0; 2,442 passed, 0 failed, 5 ignored across 152 result lines.
- V6b candidate, MOD-01 (`bash scripts/dev/mod_bc_baseline.sh verify`, log named for `e171d86`): PASS; records identical to the baseline twice, state unchanged.
- V6b candidate, quick gate (`make quick`): exit 0; every listed gate passed, `quick_integrity=PASS`. A full `make integrity` result is not claimed.
- `b79eeb4`, after `e171d86`, changes only this report.
- With the vector workload of the reviewer: full suite 2,443 passed, 0 failed; MOD-01 verify PASS.
- These are facts about the V6b candidate before PR creation. They do not constitute Owner acceptance or LEX-BC closure.

## Recommendation

A recommendation only; the decision is the Owner's.

1. Review V6b as a tool-signature change. The focused tests pass and no measured view call is near the 2x limit. Require the full gates on the final candidate before merge.
2. The `count` slowdown is explained in section 6.5 and does not need a repair before the Stage 3 decision. OPT-1 is the measure that changes the speed of this tool.
3. If Stage 3 is accepted, record what happens to the open findings in section 5 and to the `compile_generics` item in section 6.3.
