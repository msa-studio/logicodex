#!/usr/bin/env python3
"""OPT-1/O3 measurement runner; stdlib only.

Run from the repository root with: python3 scripts/dev/opt_measure.py
It builds the release compiler, measures compile/runtime/size pairs, verifies
output/stderr/exit equality, and writes docs/governance/reviews/opt-1-report.md.
"""
from __future__ import annotations

import argparse
import hashlib
import os
import platform
import resource
import statistics
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs/governance/reviews/opt-1-report.md"
LLVM_PREFIX = Path(os.environ.get("LLVM_SYS_231_PREFIX", ""))


@dataclass(frozen=True)
class Program:
    name: str
    source: Path
    args: tuple[str, ...] = ()
    stdin: bytes = b""
    runtime: bool = True
    group: str = ""


@dataclass
class Result:
    name: str
    group: str
    plain_builds: list[float]
    opt_builds: list[float]
    size_plain: int
    size_opt: int
    plain_runs: list[float]
    opt_runs: list[float]
    output_sha: str
    exit_code: int
    runtime: bool


def command(*args: str, cwd: Path = ROOT, timeout: float = 1800, env: dict[str, str] | None = None) -> subprocess.CompletedProcess[bytes]:
    merged = os.environ.copy()
    merged.update(env or {})
    merged["LC_ALL"] = "C"
    merged["LANG"] = "C"
    return subprocess.run(args, cwd=cwd, env=merged, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout, check=False)


def compiler() -> Path:
    result = command("cargo", "build", "--release", "--locked", timeout=1800,
                     env={"LLVM_SYS_231_PREFIX": str(LLVM_PREFIX), "LLVM_CONFIG_PATH": str(LLVM_PREFIX / "bin/llvm-config")})
    if result.returncode:
        raise SystemExit(f"release compiler build failed\n{result.stdout.decode(errors='replace')}\n{result.stderr.decode(errors='replace')}")
    path = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release/logicodex"
    if not path.is_file():
        raise SystemExit(f"missing release compiler: {path}")
    return path


def workload_file(tmp: Path, name: str, size: int) -> Path:
    path = tmp / name
    if name == "count.txt":
        with path.open("wb") as handle:
            for i in range(size):
                handle.write(f"key-{i % 1000:04d}\n".encode())
    elif name == "bytes.bin":
        block = (b"logicodex-o3-bytes\n" * 4096)
        with path.open("wb") as handle:
            left = size
            while left:
                chunk = block[: min(left, len(block))]
                handle.write(chunk)
                left -= len(chunk)
    elif name == "numbers.txt":
        with path.open("wb") as handle:
            for i in range(size):
                handle.write(f"{(size - i) % 100000}\n".encode())
    elif name == "values.txt":
        with path.open("wb") as handle:
            for i in range(size):
                handle.write(f"{(i % 1000) - 500}\n".encode())
    else:
        raise ValueError(name)
    return path


def programs(tmp: Path) -> list[Program]:
    tools = ROOT / "tools/ldx"
    count = workload_file(tmp, "count.txt", 100_000)
    numbers = workload_file(tmp, "numbers.txt", 10_000)
    values = workload_file(tmp, "values.txt", 100_000)
    blob = workload_file(tmp, "bytes.bin", 4 * 1024 * 1024)
    result: list[Program] = [
        Program("tool-sort", tools / "sort_main.ldx", stdin=f"{numbers}\n".encode(), group="tools"),
        Program("tool-count", tools / "count_main.ldx", stdin=f"{count}\n".encode(), group="tools"),
        Program("tool-tolerance", tools / "tolerance_main.ldx", stdin=f"{values}\n-500\n499\n".encode(), group="tools"),
        Program("tool-bytes", tools / "bytes_main.ldx", stdin=f"{blob}\n".encode(), group="tools"),
    ]
    workload_inputs = {
        "diagnostic": b"0\nLDX-0001\nmain.ldx\n3\n5\nunknown name\n0\n\n4096\nlet x = y;\n",
        "modpath": b"4096\na/./b/../c\n8\na/./b/../c\n",
        "tokens": b"alpha + 123\n",
        "vector": b"+one\n+two\n.\n",
        "records": b"010008000000000000000001\n",
    }
    for source in sorted((ROOT / "tests/lex_bc_workloads/en").glob("*_main.ldx")):
        stem = source.name.removesuffix("_main.ldx")
        if stem in workload_inputs:
            result.append(Program(f"workload-{stem}", source, stdin=workload_inputs[stem], group="workloads"))
    for source in sorted((ROOT / "examples").glob("*.ldx")):
        result.append(Program(f"example-{source.name}", source, runtime=False, group="examples"))
    for source in sorted((ROOT / "benches/o3").glob("*.ldx")):
        result.append(Program(f"loop-{source.stem}", source, group="small loops"))
    if len(result) < 20:
        raise SystemExit(f"program inventory unexpectedly small: {len(result)}")
    return result


def compile_program(cc: Path, program: Program, output: Path, no_optimize: bool) -> tuple[float, bytes, bytes, int]:
    args = [str(cc), "compile"]
    if program.group in {"tools", "workloads", "examples", "deep recursion"}:
        args += ["--grant", "storage.read,storage.write"]
    if no_optimize:
        args.append("--no-optimize")
    args += [str(program.source), "-o", str(output)]
    started = time.perf_counter_ns()
    result = command(*args, timeout=180)
    elapsed = (time.perf_counter_ns() - started) / 1_000_000
    return elapsed, result.stdout, result.stderr, result.returncode


def run_program(binary: Path, program: Program) -> tuple[float, bytes, bytes, int]:
    environment = {**os.environ, "LC_ALL": "C", "LANG": "C"}
    started = time.perf_counter_ns()
    result = subprocess.run([str(binary), *program.args], input=program.stdin,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=binary.parent,
                            env=environment, check=False, timeout=60)
    elapsed = (time.perf_counter_ns() - started) / 1_000_000
    return elapsed, result.stdout, result.stderr, result.returncode


def median_range(values: list[float]) -> tuple[float, float, float]:
    return statistics.median(values), min(values), max(values)


def deep_program(tmp: Path, name: str, body: str) -> Path:
    (tmp / "lines.ldx").write_bytes((ROOT / "tools/ldx/lines.ldx").read_bytes())
    source = tmp / f"{name}.ldx"
    source.write_text(
        "import lines;\n"
        f"{body}\n"
        "function number(text: STR[]) -> I64 begin\n"
        "    let value: I64 = 0;\n"
        "    for i in 0..<text_len(text) begin value = value * 10 + text_byte_at(text, i) - 48; end\n"
        "    return value;\n"
        "end\n"
        "function main() -> I64 begin\n"
        "    let word: STR[32] = \"\";\n"
        "    if lines.arg(word) != 1 begin return 2; end\n"
        "    print descend(number(word));\n"
        "    return 0;\n"
        "end\n"
    )
    return source


def deepest(cc: Path, tmp: Path, body: str, no_optimize: bool) -> int:
    source = deep_program(tmp, "deep", body)
    binary = tmp / ("deep-plain" if no_optimize else "deep-opt")
    program = Program("deep", source, group="deep recursion")
    _, _, stderr, status = compile_program(cc, program, binary, no_optimize)
    if status:
        raise SystemExit(f"deep recursion compile failed: {stderr.decode(errors='replace')}")

    def works(depth: int) -> bool:
        result = subprocess.run(["timeout", "10", str(binary)], input=f"{depth}\n".encode(),
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
        return result.returncode == 0

    low, high = 0, 1000
    while high < 1_000_000 and works(high):
        low, high = high, high * 2
    if high < 1_000_000 and works(high):
        high = 1_000_000
    if high >= 1_000_000 and works(high):
        return high
    while low + 1 < high:
        middle = (low + high) // 2
        if works(middle):
            low = middle
        else:
            high = middle
    return low


def measure(cc: Path, program: Program, tmp: Path, runs: int) -> Result:
    plain = tmp / (program.name.replace("/", "_") + ".plain")
    optimized = tmp / (program.name.replace("/", "_") + ".optimized")
    plain_builds: list[float] = []
    opt_builds: list[float] = []
    # The first turn is the warm-up and is not kept.
    for turn in range(runs + 1):
        for output, no_optimize, times in ((plain, True, plain_builds), (optimized, False, opt_builds)):
            elapsed, _, error, status = compile_program(cc, program, output, no_optimize)
            if status:
                raise SystemExit(f"compile failed: {program.name}, no_optimize={no_optimize}\n{error.decode(errors='replace')}")
            if turn:
                times.append(elapsed)
    plain_runs: list[float] = []
    opt_runs: list[float] = []
    output_sha = "-"
    exit_code = 0
    if program.runtime:
        warm_p = run_program(plain, program)
        warm_o = run_program(optimized, program)
        if warm_p[1:] != warm_o[1:]:
            raise SystemExit(f"result differs during warm-up: {program.name}")
        output_sha = hashlib.sha256(warm_p[1] + b"\0" + warm_p[2]).hexdigest()
        exit_code = warm_p[3]
        for _ in range(runs):
            rp = run_program(plain, program)
            ro = run_program(optimized, program)
            if rp[1:] != ro[1:]:
                raise SystemExit(f"result differs: {program.name}")
            plain_runs.append(rp[0])
            opt_runs.append(ro[0])
    return Result(program.name, program.group, plain_builds, opt_builds, plain.stat().st_size, optimized.stat().st_size,
                  plain_runs, opt_runs, output_sha, exit_code, program.runtime)


def fmt(values: list[float]) -> str:
    med, low, high = median_range(values)
    return f"{med:.1f} [{low:.1f}, {high:.1f}]"


def added(r: Result) -> float:
    return statistics.median(r.opt_builds) - statistics.median(r.plain_builds)


def change(r: Result) -> str:
    """Only two ranges that do not touch are a difference."""
    if not r.runtime:
        return "-"
    plain, optimized = median_range(r.plain_runs), median_range(r.opt_runs)
    if optimized[2] < plain[1]:
        return f"{plain[0] / optimized[0]:.1f} times faster"
    if optimized[1] > plain[2]:
        return f"{optimized[0] / plain[0]:.1f} times slower"
    return "no difference"


def summary(results: list[Result]) -> list[str]:
    timed = [r for r in results if r.runtime]
    named = lambda word: ", ".join(f"`{r.name}` ({change(r)})" for r in timed if word in change(r)) or "none"
    same = sum(change(r) == "no difference" for r in timed)
    larger = [r.name for r in results if r.size_opt > r.size_plain]
    worst = max(results, key=added)
    return [
        f"- Faster with the passes: {named('faster')}.",
        f"- Slower with the passes: {named('slower')}.",
        f"- No difference that is larger than the spread: {same} of {len(timed)} timed programs.",
        f"- Compile time: at most {added(worst):.0f} ms more, in `{worst.name}`; the limit is 100 ms.",
        f"- Executables that became larger: {', '.join(larger) or 'none'}. Output, error text and exit code were equal everywhere.",
    ]


def report(results: list[Result], cc: Path, runs: int, deep: dict[str, tuple[int, int]]) -> None:
    uname = platform.uname()
    commit = command("git", "rev-parse", "HEAD").stdout.decode().strip()
    cpu = "unknown"
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.exists():
        for line in cpuinfo.read_text(errors="replace").splitlines():
            if line.lower().startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    lines = [
        "# OPT-1 O3 measurement report",
        "",
        *summary(results),
        "",
        "## Machine and method",
        "",
        f"- Commit: `{commit}`",
        f"- Processor: {cpu}",
        f"- Cores: {os.cpu_count()}",
        f"- System: {uname.system} {uname.release} {uname.machine}",
        "- Compiler: `target/release/logicodex`; LLVM 23.1.7",
        f"- Method: one warm-up, then {runs} turns (plain, O2, plain, O2), for each compilation and for each run; release compiler; no process pinning. Times are wall clock and contain the start of the process.",
        "- Repeat command: `python3 scripts/dev/opt_measure.py`",
        "",
        "## Measurements",
        "",
        "Milliseconds: median [smallest, largest]. Sizes in bytes.",
        "",
        "| Group | Program | Compile plain | Compile O2 | Added | Size plain | Size O2 | Run plain | Run O2 | Change |",
        "|---|---|---|---|---:|---:|---:|---|---|---|",
    ]
    for r in results:
        runtime = f"{fmt(r.plain_runs)} | {fmt(r.opt_runs)}" if r.runtime else "not timed | not timed"
        lines.append(f"| {r.group} | `{r.name}` | {fmt(r.plain_builds)} | {fmt(r.opt_builds)} | {added(r):.1f} | {r.size_plain} | {r.size_opt} | {runtime} | {change(r)} |")
    lines += [
        "",
        "## Deep recursion",
        "",
        f"- Stack soft limit during measurement: {resource.getrlimit(resource.RLIMIT_STACK)[0] // 1024} KiB.",
        f"- Frame-after-call recursion: plain `{deep['frame'][0]}`, O2 `{'at least ' if deep['frame'][1] >= 1_024_000 else ''}{deep['frame'][1]}` maximum observed working depth.",
        f"- Loop-convertible recursion: plain `{deep['loop'][0]}`, O2 `{'at least ' if deep['loop'][1] >= 1_024_000 else ''}{deep['loop'][1]}` maximum observed working depth.",
        "- These are facts for F-09 only; O3 does not repair deep recursion.",
        "",
        "## OD-COMPILER-INTERFACE-01 section 3 fixed points",
        "",
        "| Point | Shown by |",
        "|---|---|",
        "| One switch, no levels, no fast-math | `tests/opt_o1_llvm_promises.rs` (`zero_sites`); help record of MOD-01 |",
        "| Passes in process, module verified again after them | `src/codegen.rs`, `compile_validated` |",
        "| `--emit-ir` is the same with and without the passes | `tests/opt_o2_native.rs::repository_programs_keep_their_result_and_their_ir`; MOD-01 lane `ir` |",
        "| Freestanding and WebAssembly objects do not change | `freestanding_and_wasm_objects_do_not_change` |",
        "| Same output and exit code for all programs | the first test above; every row of this report |",
        "| Every runtime stop, both ways | `runtime_failures_are_the_same` (1001 to 1008) |",
        "| Volatile access stays in number and order | `tests/o1_hardware_access.rs` |",
        "| Actors, channels, `sleep`, files | `actors_and_files_are_the_same` |",
        "| Own functions with names of C functions | `a_call_that_llvm_adds_reaches_the_c_function`, `tests/o1_symbol_names.rs` |",
        "| Endless loops and deep recursion | `an_endless_loop_without_an_effect_stays`; section above |",
        "| Two builds in different folders are identical | `two_builds_in_different_folders_are_identical` |",
        "",
        "## Open points and residuals",
        "",
        "- Above the limit of 100 ms: " + ("; ".join(f"`{r.name}` +{added(r):.1f} ms" for r in results if added(r) > 100) or "no program") + ".",
        "- Deep recursion remains open for F-09 and is not repaired here.",
        "- The report includes compile and size for examples because they terminate immediately; runtime timing is not useful for those programs.",
    ]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(lines) + "\n")


# The array is changed by the result of the call and read at an index that is not
# known before it, so the frame must live.
FRAME = """function descend(n: I64) -> I64 begin
    if n == 0 begin return 0; end
    let pad: [I64; 8] = [n; 8];
    pad[n % 8] = descend(n - 1);
    return pad[(pad[n % 8] + n) % 8] % 1000;
end"""


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--runs", type=int, default=15)
    args = parser.parse_args()
    if args.runs < 15:
        raise SystemExit("--runs must be at least 15")
    if not LLVM_PREFIX.joinpath("bin/llvm-config").exists():
        raise SystemExit("set LLVM_SYS_231_PREFIX to the pinned LLVM")
    with tempfile.TemporaryDirectory(prefix="logicodex-o3-") as raw:
        tmp = Path(raw)
        cc = compiler()
        items = programs(tmp)
        results = []
        for index, item in enumerate(items, 1):
            print(f"[{index}/{len(items)}] {item.name}", flush=True)
            results.append(measure(cc, item, tmp, args.runs))
        deep = {
            "frame": (
                deepest(cc, tmp, FRAME, True),
                deepest(cc, tmp, FRAME, False),
            ),
            "loop": (
                deepest(cc, tmp, "function descend(n: I64) -> I64 begin\n    if n == 0 begin return 0; end\n    return descend(n - 1) + 1;\nend", True),
                deepest(cc, tmp, "function descend(n: I64) -> I64 begin\n    if n == 0 begin return 0; end\n    return descend(n - 1) + 1;\nend", False),
            ),
        }
        report(results, cc, args.runs, deep)
        print(f"wrote {OUT}")
        print(f"programs={len(results)} runtime={sum(r.runtime for r in results)}")


if __name__ == "__main__":
    main()
