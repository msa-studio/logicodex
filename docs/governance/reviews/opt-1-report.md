# OPT-1 O3 measurement report

O3 measures the native `default<O2>` pipeline against `--no-optimize`; it does not change compiler source.
The measured programs produced equal stdout, stderr and exit codes in both builds.
Runtime results below are medians with the observed minimum and maximum; no factor is stated when the difference is smaller than the two spreads.
Compile-time differences are measurements, not a repair authorization.

## Machine and method

- Commit: `1dd8257f9a5e31e83f521c8022f6686384165394`
- Processor: Intel(R) Xeon(R) CPU E5-1650 0 @ 3.20GHz
- Cores: 12
- System: Linux 6.18.58.1-microsoft-standard-WSL2 x86_64
- Compiler: `target/release/logicodex`; LLVM 23.1.7
- Method: one warm-up, then 15 A/B turns; release compiler; isolated temporary outputs; no process pinning.
- Repeat command: `python3 scripts/dev/opt_measure.py`

## Measurements

| Group | Program | compile plain / O2 (ms) | size plain / O2 (bytes) | run plain / O2 | result |
|---|---|---:|---:|---|---|
| tools | `tool-sort` | 189.937 / 273.577 | 25640 / 24800 | 20.766 ms [20.102, 21.456] / 19.146 ms [18.926, 19.745] | exit 0, sha `b060500be109` | 
| tools | `tool-count` | 193.795 / 271.233 | 25616 / 24752 | 7075.021 ms [6800.711, 7155.732] / 592.695 ms [567.336, 597.985] | exit 0, sha `822e20872e37` | 
| tools | `tool-tolerance` | 195.026 / 284.015 | 25808 / 24832 | 20.869 ms [20.650, 21.497] / 14.434 ms [14.210, 15.001] | exit 0, sha `66fecbbf3756` | 
| tools | `tool-bytes` | 180.751 / 239.868 | 25544 / 20400 | 123.241 ms [120.954, 125.435] / 42.718 ms [40.264, 43.269] | exit 0, sha `b3a55c120446` | 
| workloads | `workload-diagnostic` | 188.279 / 321.393 | 25096 / 20336 | 10.437 ms [9.950, 11.890] / 10.459 ms [9.997, 12.414] | exit 0, sha `40d8a033d650` | 
| workloads | `workload-modpath` | 167.789 / 217.821 | 20856 / 20512 | 10.709 ms [10.124, 12.610] / 10.568 ms [9.020, 12.633] | exit 0, sha `662aa2b89368` | 
| workloads | `workload-records` | 198.441 / 269.463 | 25192 / 20496 | 10.183 ms [9.961, 10.885] / 10.197 ms [9.927, 11.290] | exit 0, sha `c33159d9a511` | 
| workloads | `workload-tokens` | 150.272 / 187.574 | 16568 / 16272 | 10.188 ms [9.819, 10.398] / 10.076 ms [9.887, 10.442] | exit 0, sha `2e8474db092c` | 
| workloads | `workload-vector` | 155.707 / 198.031 | 20856 / 16368 | 9.964 ms [9.845, 10.688] / 10.013 ms [9.875, 10.424] | exit 0, sha `f3a97f615344` | 
| examples | `example-00_sanity.ldx` | 119.000 / 121.005 | 15984 / 15944 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-01a_variables.ldx` | 121.320 / 122.089 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-01b_arithmetic.ldx` | 125.066 / 122.865 | 16048 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-01c_boolean.ldx` | 123.492 / 124.394 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-02a_if_then_else.ldx` | 121.753 / 122.343 | 15992 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-02b_while_loop.ldx` | 121.278 / 122.983 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-02c_loop_break_continue.ldx` | 122.039 / 125.788 | 16000 / 15960 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-03a_functions.ldx` | 122.772 / 123.256 | 16016 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-03b_recursion.ldx` | 121.983 / 123.009 | 16024 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-04a_struct.ldx` | 121.444 / 122.139 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-04b_bitwise.ldx` | 121.533 / 123.143 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-04c_enum.ldx` | 121.578 / 121.282 | 15984 / 15944 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-05_comprehensive.ldx` | 122.061 / 124.314 | 16024 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-stage_b_exit_proof.ldx` | 174.054 / 244.130 | 20752 / 20376 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-stage_b_exit_proof_ms.ldx` | 174.466 / 246.358 | 20752 / 20384 | not run (compile/size only) | exit 0, sha `-` | 
| small loops | `loop-array_loop` | 123.035 / 123.892 | 15992 / 15952 | 10.465 ms [10.216, 11.030] / 10.326 ms [10.155, 10.643] | exit 0, sha `79d155fde3a4` | 
| small loops | `loop-match_loop` | 123.839 / 128.127 | 15976 / 15952 | 10.424 ms [10.097, 10.748] / 10.451 ms [10.063, 10.594] | exit 0, sha `2086f51c2ebf` | 
| small loops | `loop-recursion_frame` | 123.143 / 113.715 | 15984 / 15952 | 10.303 ms [10.082, 10.629] / 10.367 ms [10.100, 10.865] | exit 0, sha `62025e93a690` | 
| small loops | `loop-struct_copies` | 121.323 / 123.369 | 15984 / 15952 | 10.469 ms [10.115, 10.665] / 10.326 ms [10.033, 10.992] | exit 0, sha `70b0f3c79d67` | 
| small loops | `loop-text_building` | 127.594 / 128.738 | 16056 / 16008 | 10.323 ms [9.581, 10.741] / 10.390 ms [10.127, 10.786] | exit 0, sha `5abb0662afce` | 

## Deep recursion

- Stack soft limit during measurement: 8192 KiB.
- Frame-after-call recursion: plain `130889`, O2 `at least 1024000` maximum observed working depth.
- Loop-convertible recursion: plain `523812`, O2 `at least 1024000` maximum observed working depth.
- These are facts for F-09 only; O3 does not repair deep recursion.

## OD-COMPILER-INTERFACE-01 section 3 fixed points

- Native default pipeline: `tests/opt_o2_native.rs` and the tool/workload rows above.
- `--no-optimize` compatibility: every runtime row is built and run in both modes.
- `--emit-ir` identity: O2 test suite covers byte identity; O3 does not alter it.
- Freestanding/WebAssembly: O2 gate covers unchanged objects; O3 is out of scope.
- Speed: this report measures named programs only; no blanket claim is made.

## Open points and residuals

- Compile-time limit review: `workload-diagnostic` +133.1 ms median.
- Runtime improvement was not universal: the table contains the complete measured rows, including rows whose A/B spreads overlap or whose O2 median is not lower.
- Deep recursion remains open for F-09 and is not repaired here.
- The report includes compile and size for examples because they terminate immediately; runtime timing is not useful for those programs.
