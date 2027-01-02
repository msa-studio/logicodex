# OPT-1 O3 measurement report

O3 measures the native `default<O2>` pipeline against `--no-optimize`; it does not change compiler source.
The measured programs produced equal stdout, stderr and exit codes in both builds.
Runtime results below are medians with the observed minimum and maximum; no factor is stated when the difference is smaller than the two spreads.
Compile-time differences are measurements, not a repair authorization.

## Machine and method

- Commit: `c005aa58b5bfd1d8d59e87a9be5b22567c862bd6`
- Processor: Intel(R) Xeon(R) CPU E5-1650 0 @ 3.20GHz
- Cores: 12
- System: Linux 6.18.58.1-microsoft-standard-WSL2 x86_64
- Compiler: `target/release/logicodex`; LLVM 23.1.7
- Method: one warm-up, then 15 A/B turns; release compiler; isolated temporary outputs; no process pinning.
- Repeat command: `python3 scripts/dev/opt_measure.py`

## Measurements

| Group | Program | compile plain / O2 (ms) | size plain / O2 (bytes) | run plain / O2 | result |
|---|---|---:|---:|---|---|
| tools | `tool-sort` | 190.337 / 271.437 | 25640 / 24800 | 20.982 ms [20.436, 21.686] / 19.314 ms [17.905, 20.474] | exit 0, sha `b060500be109` | 
| tools | `tool-count` | 193.419 / 266.358 | 25616 / 24752 | 7059.919 ms [6968.377, 7116.447] / 587.809 ms [574.075, 593.779] | exit 0, sha `822e20872e37` | 
| tools | `tool-tolerance` | 200.812 / 283.400 | 25808 / 24832 | 21.185 ms [20.938, 21.961] / 14.438 ms [14.264, 15.446] | exit 0, sha `66fecbbf3756` | 
| tools | `tool-bytes` | 183.235 / 241.584 | 25544 / 20400 | 125.232 ms [121.618, 127.749] / 42.849 ms [40.806, 44.361] | exit 0, sha `b3a55c120446` | 
| workloads | `workload-diagnostic` | 185.068 / 294.751 | 25096 / 20336 | 10.188 ms [10.008, 10.503] / 10.217 ms [10.003, 10.505] | exit 0, sha `40d8a033d650` | 
| workloads | `workload-modpath` | 159.442 / 211.397 | 20856 / 20512 | 10.112 ms [8.640, 10.411] / 10.243 ms [9.989, 10.395] | exit 0, sha `662aa2b89368` | 
| workloads | `workload-records` | 200.016 / 272.737 | 25192 / 20496 | 12.081 ms [9.877, 13.970] / 11.988 ms [10.197, 12.586] | exit 0, sha `c33159d9a511` | 
| workloads | `workload-tokens` | 168.780 / 193.234 | 16568 / 16272 | 10.171 ms [9.948, 13.443] / 10.466 ms [9.880, 11.487] | exit 0, sha `2e8474db092c` | 
| workloads | `workload-vector` | 160.285 / 200.289 | 20856 / 16368 | 10.027 ms [9.744, 10.467] / 9.994 ms [9.700, 10.697] | exit 0, sha `f3a97f615344` | 
| examples | `example-00_sanity.ldx` | 116.548 / 117.656 | 15984 / 15944 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-01a_variables.ldx` | 116.530 / 115.976 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-01b_arithmetic.ldx` | 119.139 / 117.915 | 16048 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-01c_boolean.ldx` | 117.630 / 117.361 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-02a_if_then_else.ldx` | 117.458 / 106.678 | 15992 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-02b_while_loop.ldx` | 117.060 / 117.211 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-02c_loop_break_continue.ldx` | 116.692 / 120.703 | 16000 / 15960 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-03a_functions.ldx` | 118.321 / 117.157 | 16016 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-03b_recursion.ldx` | 117.683 / 118.359 | 16024 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-04a_struct.ldx` | 116.379 / 117.287 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-04b_bitwise.ldx` | 116.874 / 117.012 | 15984 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-04c_enum.ldx` | 117.508 / 116.664 | 15984 / 15944 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-05_comprehensive.ldx` | 116.850 / 124.635 | 16024 / 15952 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-stage_b_exit_proof.ldx` | 181.528 / 248.024 | 20752 / 20376 | not run (compile/size only) | exit 0, sha `-` | 
| examples | `example-stage_b_exit_proof_ms.ldx` | 168.591 / 237.768 | 20752 / 20384 | not run (compile/size only) | exit 0, sha `-` | 
| small loops | `loop-array_loop` | 121.023 / 120.268 | 15992 / 15952 | 10.102 ms [9.901, 10.302] / 9.980 ms [9.788, 10.229] | exit 0, sha `79d155fde3a4` | 
| small loops | `loop-match_loop` | 117.487 / 124.112 | 15976 / 15952 | 10.031 ms [9.729, 10.762] / 9.921 ms [9.780, 10.097] | exit 0, sha `2086f51c2ebf` | 
| small loops | `loop-recursion_frame` | 116.695 / 119.560 | 15984 / 15952 | 9.994 ms [9.781, 10.303] / 9.923 ms [9.708, 10.589] | exit 0, sha `62025e93a690` | 
| small loops | `loop-struct_copies` | 117.412 / 119.060 | 15984 / 15952 | 10.193 ms [9.603, 10.411] / 10.340 ms [9.805, 10.626] | exit 0, sha `70b0f3c79d67` | 
| small loops | `loop-text_building` | 126.267 / 127.817 | 16056 / 16008 | 10.201 ms [10.027, 10.578] / 10.326 ms [10.085, 10.432] | exit 0, sha `5abb0662afce` | 

## Deep recursion

- Stack soft limit during measurement: 8192 KiB.
- Frame-after-call recursion: plain `130866`, O2 `at least 1024000` maximum observed working depth.
- Loop-convertible recursion: plain `523635`, O2 `at least 1024000` maximum observed working depth.
- These are facts for F-09 only; O3 does not repair deep recursion.

## OD-COMPILER-INTERFACE-01 section 3 fixed points

- Native default pipeline: `tests/opt_o2_native.rs` and the tool/workload rows above.
- `--no-optimize` compatibility: every runtime row is built and run in both modes.
- `--emit-ir` identity: O2 test suite covers byte identity; O3 does not alter it.
- Freestanding/WebAssembly: O2 gate covers unchanged objects; O3 is out of scope.
- Speed: this report measures named programs only; no blanket claim is made.

## Open points and residuals

- Compile-time limit review: `workload-diagnostic` +109.7 ms median.
- Runtime improvement was not universal: the table contains the complete measured rows, including rows whose A/B spreads overlap or whose O2 median is not lower.
- Deep recursion remains open for F-09 and is not repaired here.
- The report includes compile and size for examples because they terminate immediately; runtime timing is not useful for those programs.
