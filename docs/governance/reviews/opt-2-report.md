# OPT-2 review (card O4): LLVM passes for freestanding and WebAssembly

**Date:** 2027-01-02. **By:** the reviewer. **Base:** `main` `fb4d3d7` (PR #320), LLVM 23.1.7, QEMU x86_64.
**Method:** a trial build of the compiler that runs `default<O2>` for these targets. It was not committed. Decision: [`OD-OPT2-01`](../opt-2-owner-decision-20270102.md).

## 1. Recommendation

| Target | Passes | Reason |
|---|---|---|
| Freestanding | **Yes**, with `no-builtins`, after the repairs of section 2 | Results are right, loops are up to five times faster, and no new call appears |
| WebAssembly | **Not now** | Results are right, but few programs can be built for this target: an index that is not fixed and text operations are refused, because it has no runtime failure. That gap matters more than speed |

## 2. Defects that exist without the passes

| | Defect | Evidence |
|---|---|---|
| A | The kernel of the repository does not turn on SSE. A program with `F64`, or with a struct that starts with zeros, stops | QEMU: `EXC 6 (Invalid Opcode)`. With CR4 bits 9 and 10 set, the same object runs |
| B | Functions keep data below the stack pointer (the red zone). In a kernel, an interrupt writes there | `mov %edi,-0x8(%rsp)` in `maks` of `showcase.ldx`. The kernel of the repository has interrupts off, so no wrong result was seen |
| C | A program without `return` gives its caller a random value | QEMU: `ldx ret=3472275312702652416` |

## 3. Questions of `OD-COMPILER-INTERFACE-01` section 4

| Question | Result |
|---|---|
| Boot code | It is Rust and assembly, not our output. `make boot-e2e` gives 10, 20, 55, 17, 36 with the passes |
| Interrupts | Defect B. The handlers of the repository do not save SSE registers; they are built without SSE and do not change them. A kernel whose handlers use SSE must save them |
| Port access | The language has none. Memory-mapped access is volatile: four writes and two reads of one address stayed, in order, and 80 writes to VGA memory were read back right |
| `memcpy`, `memset` | `default<O2>` adds both. With `"no-builtins"` on each function, none of the tested objects had one |
| Runtime stops | The same with and without the passes: an index outside an array ends in `ud2` |
| Stack | The kernel stack has 16 KB and no guard page. A program that needs more restarts the machine without a message. The passes can make frames smaller or larger. F-09 does not cover this target |

## 4. Results

180 generated programs for freestanding gave the expected output without the passes, with them, and with `no-builtins`. They were linked with a small C program on Linux. For WebAssembly, 151 of 180 were refused for the reason in section 1; the other 29 were right.

Freestanding, median of 7 runs on Linux:

| Loop | Without | `default<O2>` | With `no-builtins` | Size without | Size with |
|---|---:|---:|---:|---:|---:|
| `array_loop` | 88.8 ms | 17.5 ms | 17.8 ms | 410 | 360 |
| `match_loop` | 119.5 ms | 104.5 ms | 122.6 ms | 665 | 355 |
| `recursion` | 64.3 ms | 32.3 ms | 31.7 ms | 191 | 175 |
| `struct_copies` | 133.4 ms | 20.6 ms | 31.4 ms | 971 | 689 |
| `text_building` | 81.0 ms | 99.9 ms | 65.5 ms | 711 | 719 |

One test program with array loops grew from 463 to 1,156 bytes.

WebAssembly with Node 22: `recursion` 232.1 ms to 76.5 ms, `match_loop` 310.3 ms to 261.2 ms. The other three loops cannot be built for it.

## 5. Limits of this review

aarch64 and riscv64 were not run. The times are from one machine and contain the start of the process.
