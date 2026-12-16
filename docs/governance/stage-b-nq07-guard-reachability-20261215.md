# NQ-07 freestanding guard-reachability inspection (runtime IDs 1001-1005)

**Date:** 2026-12-15 · **Decision:** `OD-STAGE-B-TECHNICAL-ACCEPTANCE-RESET-01` section 4 (NQ-07) · **Candidate:** `4d73ae208ff99deac7dbf234c16e3f1d10cbc8c9` · **Compiler:** sha256 `c91f8055253a78d4ffe0e6ebee440a3d66c6989c50ee71401f78a1b24d1794b3` (artifact root copy)
**Status:** `SATISFIED` for the 1002-1004 per-fixture reachability gap (`path-trace-1002-1004`); no closure claim.

## Gap and method

All freestanding traps are a bare `ud2`, so `SIGILL` alone cannot show *which* guard fired, and guard presence in IR is not reachability. For each fixture the candidate compiler emits freestanding IR and an object; the object is linked with the harness entry stub (`m13_slice_evidence/harness.py` `STUB_ASM`) and executed under `ptrace`. At `SIGILL` the faulting `RIP` is mapped through the linked executable's local symbol table to the per-guard trap function (`__logicodex_*`). The expected function per runtime ID is taken from `stage-b-diagnostic-identities.json` (1001 `IndexOutOfBounds`, 1002 `TextCapacityExceeded`, 1003 `TextRangeOutOfBounds`, 1004 `TextScalarBoundary`, 1005 `TextInvalidByte`). A same-code-path control with valid inputs must exit normally, which shows each guard is conditional and not an unconditional trap. Inspection of the emitted IR for `fail_1002` confirms the structure: separate `text_guard_fail`/`text_guard_fail25`/`text_guard_ok24` blocks call `__logicodex_text_range`, `__logicodex_text_scalar_boundary` and `__logicodex_text_capacity` respectively, behind `br i1` conditions on the loaded source length and continuation bytes; for the fixture's literal inputs the optimizer resolves the destination-capacity check, which is why 1002 reaches the capacity guard after the range and boundary guards pass.

## Result

| ID | Fixture | Fault symbol | Intended guard fired | Valid-input control | Undefined symbols (fixture object) |
|---|---|---|---|---|---|
| 1001 | `fail_1001` | `__logicodex_index_oob` | yes | exit 0 | `[]` |
| 1002 | `fail_1002` | `__logicodex_text_capacity` | yes | exit 0 | `[]` |
| 1003 | `fail_1003` | `__logicodex_text_range` | yes | exit 0 | `[]` |
| 1004 | `fail_1004` | `__logicodex_text_scalar_boundary` | yes | exit 0 | `[]` |
| 1005 | `fail_1005` | `__logicodex_text_invalid_byte` | yes | exit 0 | `[]` |

`all_reachable_and_conditional = True`. Controls also report no undefined symbols and no signal. The same harness's own rerun on the same binary (`m13_slice_evidence/harness.py run`) reproduced `SIGILL` (-4) for `fail_1001..1005`, exit `20` for `pass_freestanding`, and three identical determinism reruns.

## Limits

- Numeric runtime-ID recovery from the trap alone is not required (A27-3) and is not claimed; `OBS-FS-ID-1` stays a documented observation. The ID is established by static attribution plus the per-guard fault symbol above.
- Linux x86_64 freestanding only; no other target was executed.
- The linker emits a deprecation warning for the stub's missing `.note.GNU-stack`; the inspection passes `-z noexecstack`.

## Reproduction

```
python3 -B nq07_guard_reachability.py <compiler> research/prototypes/m13_slice_evidence/fixtures <empty-workdir> <out.json>
```

Machine-readable result: `nq07-guard-reachability.json` (sha256 `57a10e7290cc0c245cbf4459868d87e5ee07ed885a66181a3b29f693f05803a4`, kept with the delivery scratch/evidence directory). Script sha256 `2a8119b16136601264e01581844245b6278a2c3ab13036e6d9857ebbb6197f0e`; verbatim copy:

```python
#!/usr/bin/env python3
"""NQ-07 freestanding guard-reachability inspection for runtime IDs 1001-1005.

For each failing fixture the candidate compiler emits freestanding IR + object; the object is linked
with the harness entry stub and run under ptrace. The trap is a bare `ud2`, so SIGILL alone cannot say
WHICH guard fired. This script reads RIP at SIGILL and maps it to the (local) symbol of the linked
executable, then compares with the guard expected for that runtime ID. A valid-input control per ID
must exit normally, which shows the guard is conditional, not an unconditional trap.

usage: nq07_guard_reachability.py COMPILER FIXTURE_DIR WORKDIR OUT_JSON
"""
import ctypes, json, os, re, signal, subprocess, sys
from pathlib import Path

compiler, fixtures, work, out_json = (Path(a) for a in sys.argv[1:5])
work.mkdir(parents=True, exist_ok=True)

STUB = ".globl _start\n_start:\n  call main\n  mov %eax, %edi\n  mov $60, %eax\n  syscall\n"
EXPECT = {  # runtime id -> (fixture, per-guard trap function the fault address must resolve to)
    1001: ("fail_1001", "__logicodex_index_oob"),
    1002: ("fail_1002", "__logicodex_text_capacity"),
    1003: ("fail_1003", "__logicodex_text_range"),
    1004: ("fail_1004", "__logicodex_text_scalar_boundary"),
    1005: ("fail_1005", "__logicodex_text_invalid_byte"),
}
CONTROLS = {  # same code path, valid inputs; must exit normally
    1001: ("function main() -> I64 begin\n    let xs: [I64; 3] = [10, 20, 30];\n    let i: I64 = 2;\n    return xs[i] - 30;\nend\n", 0),
    1002: ('function main() -> I64 begin\n    let s: STR[16] = "hello";\n    let d: STR[16] = "";\n    text_slice(d, s, 0, 5);\n    return 0;\nend\n', 0),
    1003: ('function main() -> I64 begin\n    let s: STR[16] = "hello";\n    let d: STR[16] = "";\n    text_slice(d, s, 1, 3);\n    return 0;\nend\n', 0),
    1004: ('function main() -> I64 begin\n    let s: STR[16] = "aé";\n    let d: STR[16] = "";\n    text_slice(d, s, 0, 1);\n    return 0;\nend\n', 0),
    1005: ('function main() -> I64 begin\n    let d: STR[4] = "";\n    text_push_byte(d, 65);\n    return 0;\nend\n', 0),
}

libc = ctypes.CDLL(None, use_errno=True)
PTRACE_TRACEME, PTRACE_GETREGS, PTRACE_CONT, PTRACE_KILL = 0, 12, 7, 8


class Regs(ctypes.Structure):
    _fields_ = [(n, ctypes.c_ulonglong) for n in (
        "r15 r14 r13 r12 rbp rbx r11 r10 r9 r8 rax rcx rdx rsi rdi orig_rax rip cs eflags rsp ss "
        "fs_base gs_base ds es fs gs").split()]


def run_traced(exe):
    pid = os.fork()
    if pid == 0:
        libc.ptrace(PTRACE_TRACEME, 0, 0, 0)
        os.execv(str(exe), [str(exe)])
    _, st = os.waitpid(pid, 0)  # exec stop
    while True:
        libc.ptrace(PTRACE_CONT, pid, 0, 0)
        _, st = os.waitpid(pid, 0)
        if os.WIFEXITED(st):
            return {"exit_code": os.WEXITSTATUS(st), "signal": None, "rip": None}
        if os.WIFSIGNALED(st):
            return {"exit_code": None, "signal": signal.Signals(os.WTERMSIG(st)).name, "rip": None}
        sig = os.WSTOPSIG(st)
        if sig == signal.SIGILL:
            r = Regs()
            libc.ptrace(PTRACE_GETREGS, pid, 0, ctypes.byref(r))
            libc.ptrace(PTRACE_KILL, pid, 0, 0)
            os.kill(pid, signal.SIGKILL)
            os.waitpid(pid, 0)
            return {"exit_code": None, "signal": "SIGILL", "rip": r.rip}


def build(name, src):
    o, ir, exe = work / f"{name}.o", work / f"{name}_ir", work / name
    for extra, dst in (("--object-only", o), ("--emit-ir", ir)):
        subprocess.run([str(compiler), "compile", str(src), "--target", "freestanding", extra, "-o", str(dst)],
                       check=True, capture_output=True)
    stub = work / "stub.s"
    stub.write_text(STUB)
    subprocess.run(["as", str(stub), "-o", str(work / "stub.o")], check=True)
    subprocess.run(["ld", "-static", "-nostdlib", "-z", "noexecstack", str(work / "stub.o"), str(o), "-o", str(exe)], check=True, capture_output=True)
    syms = []
    for ln in subprocess.run(["nm", "-n", str(exe)], capture_output=True, text=True, check=True).stdout.splitlines():
        p = ln.split()
        if len(p) == 3 and p[1] in "tT":
            syms.append((int(p[0], 16), p[2]))
    ir_text = (work / f"{name}_ir.ll").read_text()
    undef = subprocess.run(["nm", "-u", str(o)], capture_output=True, text=True).stdout.split()
    return exe, syms, ir_text, undef


def symbol_at(syms, addr):
    best = None
    for a, n in syms:
        if a <= addr:
            best = n
    return best


rows = []
for rid, (name, guard) in EXPECT.items():
    exe, syms, ir, undef = build(name, fixtures / f"{name}.ldx")
    res = run_traced(exe)
    where = symbol_at(syms, res["rip"]) if res["rip"] else None
    # structure: every fail block must be reached through a conditional branch or a guarded predecessor
    cond_branches = len(re.findall(r"br i1 ", ir))
    guard_calls = sorted(set(re.findall(r"call void @(__logicodex_text_\w+)\(\)", ir)))
    row = {"runtime_id": rid, "fixture": name, "signal": res["signal"], "exit_code": res["exit_code"],
           "fault_rip": hex(res["rip"]) if res["rip"] else None, "fault_symbol": where,
           "expected_guard_symbol": guard, "conditional_branches_in_ir": cond_branches,
           "ir_guard_functions_called": guard_calls, "undefined_symbols": undef}
    row["intended_guard_fired"] = res["signal"] == "SIGILL" and where == guard
    src, want = CONTROLS[rid]
    cpath = work / f"control_{rid}.ldx"
    cpath.write_text(src)
    cexe, _, _, cundef = build(f"control_{rid}", cpath)
    cres = run_traced(cexe)
    row["control"] = {"exit_code": cres["exit_code"], "signal": cres["signal"], "undefined_symbols": cundef,
                      "normal_exit_as_expected": cres["signal"] is None and cres["exit_code"] == want}
    row["reachable_and_conditional"] = bool(row["intended_guard_fired"] and row["control"]["normal_exit_as_expected"])
    rows.append(row)

out = {"schema": "logicodex.nq07.guard_reachability.v1", "compiler": str(compiler), "rows": rows,
       "all_reachable_and_conditional": all(r["reachable_and_conditional"] for r in rows)}
out_json.write_text(json.dumps(out, indent=2, sort_keys=True) + "\n")
print(json.dumps({r["runtime_id"]: [r["fault_symbol"], r["intended_guard_fired"], r["control"]["normal_exit_as_expected"]] for r in rows}))
print("all_reachable_and_conditional=", out["all_reachable_and_conditional"])
```
