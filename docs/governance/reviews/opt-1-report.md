# OPT-1 O3 measurement report

O3 measures the native `default<O2>` pipeline against `--no-optimize`; it does not change compiler source.
The measured programs produced equal stdout, stderr and exit codes in both builds.
Runtime results below are medians with the observed minimum and maximum; no factor is stated when the difference is smaller than the two spreads.
Compile-time differences are measurements, not a repair authorization.

## Machine and method

- Commit: `099c9ac4e428747821ad5ec756c09d545c5e97ef`
- Processor: Intel(R) Xeon(R) CPU E5-1650 0 @ 3.20GHz
- Cores: 12
- System: Linux 6.18.58.1-microsoft-standard-WSL2 x86_64
- Compiler: `target/release/logicodex`; LLVM 23.1.7
- Method: one warm-up, then 15 A/B turns; release compiler; isolated temporary outputs; no process pinning.
- Repeat command: `python3 scripts/dev/opt_measure.py`

## Measurements

| Group | Program | compile plain / O2 (ms) | size plain / O2 (bytes) | run plain / O2 | result |
|---|---|---:|---:|---|---|
| tools | `tool-sort` | 194.077 / 279.642 | 25640 / 24800 | 21.025 ms [20.491, 21.760] / 19.883 ms [19.313, 20.506] | exit 0, sha `b060500be109` |
| tools | `tool-count` | 198.622 / 270.902 | 25616 / 24752 | 6914.266 ms [6802.811, 7370.048] / 576.482 ms [564.380, 625.192] | exit 0, sha `822e20872e37` |
| tools | `tool-tolerance` | 196.474 / 276.049 | 25808 / 24832 | 20.382 ms [20.099, 20.737] / 14.140 ms [13.776, 14.653] | exit 0, sha `66fecbbf3756` |
| tools | `tool-bytes` | 175.584 / 235.667 | 25544 / 20400 | 122.120 ms [119.363, 130.764] / 41.624 ms [39.947, 44.427] | exit 0, sha `b3a55c120446` |
| workloads | `workload-diagnostic` | 193.612 / 305.830 | 25096 / 20336 | 10.485 ms [10.247, 10.965] / 10.649 ms [10.346, 11.203] | exit 0, sha `40d8a033d650` |
| workloads | `workload-modpath` | 163.917 / 220.430 | 20856 / 20512 | 10.546 ms [10.344, 10.814] / 10.457 ms [10.228, 11.168] | exit 0, sha `662aa2b89368` |
| workloads | `workload-records` | 204.342 / 280.655 | 25192 / 20496 | 10.451 ms [10.082, 11.123] / 10.506 ms [10.167, 10.942] | exit 0, sha `c33159d9a511` |
| workloads | `workload-tokens` | 153.056 / 196.015 | 16568 / 16272 | 10.404 ms [10.087, 10.723] / 10.440 ms [10.245, 11.051] | exit 0, sha `2e8474db092c` |
| workloads | `workload-vector` | 161.286 / 203.725 | 20856 / 16368 | 10.369 ms [10.164, 10.754] / 10.444 ms [10.187, 10.834] | exit 0, sha `f3a97f615344` |
| examples | `example-00_sanity.ldx` | 121.403 / 116.956 | 15984 / 15944 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-01a_variables.ldx` | 122.501 / 116.987 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-01b_arithmetic.ldx` | 126.272 / 124.568 | 16048 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-01c_boolean.ldx` | 121.205 / 122.117 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-02a_if_then_else.ldx` | 122.724 / 117.178 | 15992 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-02b_while_loop.ldx` | 123.867 / 113.558 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-02c_loop_break_continue.ldx` | 124.819 / 126.802 | 16000 / 15960 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-03a_functions.ldx` | 113.383 / 114.743 | 16016 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-03b_recursion.ldx` | 122.594 / 124.888 | 16024 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-04a_struct.ldx` | 122.895 / 120.186 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-04b_bitwise.ldx` | 118.586 / 122.904 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-04c_enum.ldx` | 121.984 / 115.075 | 15984 / 15944 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-05_comprehensive.ldx` | 117.768 / 124.506 | 16024 / 15952 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-stage_b_exit_proof.ldx` | 178.749 / 256.647 | 20752 / 20376 | not run (compile/size only) | exit 0, sha `-` |
| examples | `example-stage_b_exit_proof_ms.ldx` | 170.730 / 238.436 | 20752 / 20384 | not run (compile/size only) | exit 0, sha `-` |
| small loops | `loop-array_loop` | 119.250 / 116.829 | 15992 / 15952 | 9.797 ms [9.638, 10.382] / 9.755 ms [9.573, 10.355] | exit 0, sha `79d155fde3a4` |
| small loops | `loop-match_loop` | 111.493 / 123.110 | 15976 / 15952 | 9.845 ms [9.670, 10.165] / 9.876 ms [9.702, 10.215] | exit 0, sha `2086f51c2ebf` |
| small loops | `loop-recursion_frame` | 120.636 / 118.481 | 15984 / 15952 | 9.951 ms [9.803, 10.329] / 9.825 ms [9.648, 10.170] | exit 0, sha `62025e93a690` |
| small loops | `loop-struct_copies` | 106.921 / 117.763 | 15984 / 15952 | 9.815 ms [9.566, 10.167] / 9.773 ms [9.589, 10.175] | exit 0, sha `70b0f3c79d67` |
| small loops | `loop-text_building` | 121.150 / 118.456 | 16056 / 16008 | 9.946 ms [9.592, 10.351] / 9.809 ms [9.653, 10.556] | exit 0, sha `5abb0662afce` |

## Deep recursion

- Stack soft limit during measurement: 8192 KiB.
- Frame-after-call recursion: plain `130896`, O2 `at least 1024000` maximum observed working depth.
- Loop-convertible recursion: plain `523875`, O2 `at least 1024000` maximum observed working depth.
- These are facts for F-09 only; O3 does not repair deep recursion.

## OD-COMPILER-INTERFACE-01 section 3 fixed points

- Native default pipeline: `tests/opt_o2_native.rs` and the tool/workload rows above.
- `--no-optimize` compatibility: every runtime row is built and run in both modes.
- `--emit-ir` identity: O2 test suite covers byte identity; O3 does not alter it.
- Freestanding/WebAssembly: O2 gate covers unchanged objects; O3 is out of scope.
- Speed: this report measures named programs only; no blanket claim is made.

## Open points and residuals

- Compile-time limit review: `workload-diagnostic` +112.2 ms median.
- Runtime improvement was not universal: the table contains the complete measured rows, including rows whose A/B spreads overlap or whose O2 median is not lower.
- Deep recursion remains open for F-09 and is not repaired here.
- The report includes compile and size for examples because they terminate immediately; runtime timing is not useful for those programs.
