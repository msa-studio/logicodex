# OPT-1 O3 measurement report

- Faster with the passes: `tool-sort` (1.1 times faster), `tool-count` (12.2 times faster), `tool-tolerance` (2.3 times faster), `tool-bytes` (3.5 times faster), `loop-array_loop` (5.8 times faster), `loop-match_loop` (2.0 times faster), `loop-recursion` (1.7 times faster), `loop-struct_copies` (8.1 times faster), `loop-text_building` (1.4 times faster).
- Slower with the passes: none.
- No difference that is larger than the spread: 5 of 14 timed programs.
- Compile time: at most 113 ms more, in `workload-diagnostic`; the limit is 100 ms.
- Executables that became larger: loop-array_loop. Output, error text and exit code were equal everywhere.

## Machine and method

- Commit: `7140ea0601db8056c509f50d75ef4c260b82f6ab`
- Processor: Intel(R) Xeon(R) CPU E5-1650 0 @ 3.20GHz
- Cores: 12
- System: Linux 6.18.58.1-microsoft-standard-WSL2 x86_64
- Compiler: `target/release/logicodex`; LLVM 23.1.7
- Method: one warm-up, then 15 turns (plain, O2, plain, O2), for each compilation and for each run; release compiler; no process pinning. Times are wall clock and contain the start of the process.
- Repeat command: `python3 scripts/dev/opt_measure.py`

## Measurements

Milliseconds: median [smallest, largest]. Sizes in bytes.

| Group | Program | Compile plain | Compile O2 | Added | Size plain | Size O2 | Run plain | Run O2 | Change |
|---|---|---|---|---:|---:|---:|---|---|---|
| tools | `tool-sort` | 184.9 [183.5, 237.7] | 266.2 [263.6, 285.5] | 81.4 | 25640 | 24800 | 10.8 [10.5, 11.0] | 9.5 [9.0, 9.9] | 1.1 times faster |
| tools | `tool-count` | 187.2 [184.9, 189.4] | 261.5 [258.2, 265.3] | 74.3 | 25616 | 24752 | 6939.8 [6778.7, 7353.1] | 567.5 [551.3, 602.0] | 12.2 times faster |
| tools | `tool-tolerance` | 198.2 [196.7, 203.7] | 279.3 [276.1, 283.6] | 81.1 | 25808 | 24832 | 11.4 [11.1, 11.7] | 5.1 [4.9, 5.2] | 2.3 times faster |
| tools | `tool-bytes` | 182.8 [181.0, 190.1] | 241.4 [236.7, 263.2] | 58.5 | 25544 | 20400 | 110.3 [108.7, 119.3] | 31.1 [30.3, 32.6] | 3.5 times faster |
| workloads | `workload-diagnostic` | 196.9 [182.9, 201.8] | 310.4 [287.6, 325.2] | 113.5 | 25096 | 20336 | 1.0 [1.0, 1.2] | 1.0 [1.0, 1.1] | no difference |
| workloads | `workload-modpath` | 155.9 [146.5, 156.9] | 209.7 [207.5, 211.8] | 53.8 | 20856 | 20512 | 1.0 [1.0, 1.1] | 1.0 [1.0, 1.1] | no difference |
| workloads | `workload-records` | 193.9 [192.3, 198.0] | 270.6 [267.6, 272.0] | 76.7 | 25192 | 20496 | 1.0 [1.0, 1.1] | 1.0 [1.0, 1.1] | no difference |
| workloads | `workload-tokens` | 150.4 [144.8, 156.9] | 190.1 [183.0, 195.7] | 39.7 | 16568 | 16272 | 1.0 [1.0, 1.2] | 1.0 [1.0, 1.1] | no difference |
| workloads | `workload-vector` | 158.0 [156.1, 166.2] | 200.8 [197.1, 212.7] | 42.8 | 20856 | 16368 | 1.1 [1.0, 1.2] | 1.1 [1.0, 1.1] | no difference |
| examples | `example-00_sanity.ldx` | 125.5 [113.8, 128.6] | 124.7 [116.4, 131.5] | -0.8 | 15984 | 15944 | not timed | not timed | - |
| examples | `example-01a_variables.ldx` | 121.8 [116.3, 126.4] | 122.0 [116.4, 131.7] | 0.3 | 15984 | 15952 | not timed | not timed | - |
| examples | `example-01b_arithmetic.ldx` | 123.8 [116.8, 148.6] | 122.0 [113.9, 139.9] | -1.8 | 16048 | 15952 | not timed | not timed | - |
| examples | `example-01c_boolean.ldx` | 121.7 [114.5, 128.6] | 121.2 [111.8, 125.7] | -0.5 | 15984 | 15952 | not timed | not timed | - |
| examples | `example-02a_if_then_else.ldx` | 121.0 [111.1, 122.8] | 121.6 [115.6, 123.4] | 0.6 | 15992 | 15952 | not timed | not timed | - |
| examples | `example-02b_while_loop.ldx` | 121.0 [119.2, 124.9] | 121.7 [114.5, 123.6] | 0.8 | 15984 | 15952 | not timed | not timed | - |
| examples | `example-02c_loop_break_continue.ldx` | 121.5 [119.5, 131.1] | 123.4 [122.4, 131.2] | 1.9 | 16000 | 15960 | not timed | not timed | - |
| examples | `example-03a_functions.ldx` | 120.8 [120.2, 125.0] | 122.1 [119.7, 123.5] | 1.3 | 16016 | 15952 | not timed | not timed | - |
| examples | `example-03b_recursion.ldx` | 121.2 [112.4, 124.4] | 123.3 [114.1, 127.5] | 2.1 | 16024 | 15952 | not timed | not timed | - |
| examples | `example-04a_struct.ldx` | 120.5 [112.2, 122.7] | 121.4 [111.7, 122.9] | 0.8 | 15984 | 15952 | not timed | not timed | - |
| examples | `example-04b_bitwise.ldx` | 119.2 [112.3, 127.2] | 118.6 [112.2, 122.6] | -0.5 | 15984 | 15952 | not timed | not timed | - |
| examples | `example-04c_enum.ldx` | 118.8 [117.1, 123.9] | 119.1 [109.1, 127.3] | 0.3 | 15984 | 15944 | not timed | not timed | - |
| examples | `example-05_comprehensive.ldx` | 119.1 [112.9, 121.2] | 120.0 [118.5, 121.3] | 0.9 | 16024 | 15952 | not timed | not timed | - |
| examples | `example-stage_b_exit_proof.ldx` | 170.9 [168.5, 174.1] | 245.5 [242.0, 255.3] | 74.5 | 20752 | 20376 | not timed | not timed | - |
| examples | `example-stage_b_exit_proof_ms.ldx` | 173.4 [171.9, 178.5] | 250.7 [248.5, 258.6] | 77.3 | 20752 | 20384 | not timed | not timed | - |
| small loops | `loop-array_loop` | 125.2 [124.7, 128.5] | 129.5 [127.7, 131.2] | 4.2 | 15992 | 16064 | 163.4 [157.1, 167.8] | 28.0 [26.7, 28.5] | 5.8 times faster |
| small loops | `loop-match_loop` | 120.0 [118.5, 121.4] | 122.2 [120.8, 123.3] | 2.2 | 15976 | 15952 | 244.2 [241.4, 249.0] | 122.9 [121.6, 125.7] | 2.0 times faster |
| small loops | `loop-recursion` | 119.7 [117.4, 125.7] | 121.8 [120.9, 132.6] | 2.1 | 15984 | 15984 | 79.2 [77.2, 83.0] | 47.2 [46.8, 48.6] | 1.7 times faster |
| small loops | `loop-struct_copies` | 130.2 [128.8, 132.2] | 134.1 [132.2, 135.8] | 4.0 | 16024 | 15952 | 172.1 [169.9, 182.8] | 21.4 [21.2, 22.3] | 8.1 times faster |
| small loops | `loop-text_building` | 133.5 [124.1, 135.2] | 135.8 [125.7, 137.3] | 2.3 | 16160 | 16120 | 163.8 [153.2, 167.2] | 118.8 [111.4, 133.8] | 1.4 times faster |

## Deep recursion

- Stack soft limit during measurement: 8192 KiB.
- Frame-after-call recursion: plain `87262`, O2 `87267` maximum observed working depth.
- Loop-convertible recursion: plain `523497`, O2 `at least 1024000` maximum observed working depth.
- These are facts for F-09 only; O3 does not repair deep recursion.

## OD-COMPILER-INTERFACE-01 section 3 fixed points

| Point | Shown by |
|---|---|
| One switch, no levels, no fast-math | `tests/opt_o1_llvm_promises.rs` (`zero_sites`); help record of MOD-01 |
| Passes in process, module verified again after them | `src/codegen.rs`, `compile_validated` |
| `--emit-ir` is the same with and without the passes | `tests/opt_o2_native.rs::repository_programs_keep_their_result_and_their_ir`; MOD-01 lane `ir` |
| Freestanding and WebAssembly objects do not change | `freestanding_and_wasm_objects_do_not_change` |
| Same output and exit code for all programs | the first test above; every row of this report |
| Every runtime stop, both ways | `runtime_failures_are_the_same` (1001 to 1008) |
| Volatile access stays in number and order | `tests/o1_hardware_access.rs` |
| Actors, channels, `sleep`, files | `actors_and_files_are_the_same` |
| Own functions with names of C functions | `a_call_that_llvm_adds_reaches_the_c_function`, `tests/o1_symbol_names.rs` |
| Endless loops and deep recursion | `an_endless_loop_without_an_effect_stays`; section above |
| Two builds in different folders are identical | `two_builds_in_different_folders_are_identical` |

## Open points and residuals

- Above the limit of 100 ms: `workload-diagnostic` +113.5 ms.
- Deep recursion remains open for F-09 and is not repaired here.
- The report includes compile and size for examples because they terminate immediately; runtime timing is not useful for those programs.
