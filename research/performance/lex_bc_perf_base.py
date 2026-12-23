#!/usr/bin/env python3
"""LEX-BC performance base runner. Report only; nothing here is a gate.

usage: lex_bc_perf_base.py SCRATCH [--samples 10] [--builds 5]

SCRATCH (outside the repo) must hold one worktree per revision in REVS, named
wt-<name>. Sources, targets, executables and results.json are written there.
"""

import argparse
import hashlib
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

REVS = ["82c64bc", "472125c", "e7cea2f", "e7cea2f-parent"]
HF7_REVS = ["82c64bc", "472125c"]
HF2_REVS = ["e7cea2f", "e7cea2f-parent"]


# Compile inputs ----------------------------------------------------------------

def generics_sources(n=100):
    """n functions, each instantiating shared generic functions and enums."""
    out = [
        "enum Maybe<T> begin\n    Just(T);\n    Nothing;\nend\n",
        "function id<T>(SINK a: T) -> T begin\n    return a;\nend\n",
        "function first<T>(a: T, b: T) -> T begin\n    return a;\nend\n",
    ]
    for k in range(n):
        out.append(
            f"function g{k}(x: I64) -> I64 begin\n"
            f"    let m: Maybe<I64> = Maybe::Just(id(x));\n"
            f"    let y: I64 = first(x, {k});\n"
            f"    match m begin\n"
            f"        Maybe::Just(v) => begin return v + y; end,\n"
            f"        Maybe::Nothing => begin return y; end\n"
            f"    end\nend\n"
        )
    out.append(call_all("g", n))
    return {"main.ldx": "".join(out)}


def modules_sources(mods=10, funcs=40):
    files = {}
    for m in range(mods):
        files[f"m{m}.ldx"] = "".join(
            f"public function f{k}(x: I64) -> I64 begin\n"
            f"    let a: I64 = x + {m};\n"
            f"    let b: I64 = a * 3 - {k};\n"
            f"    if b > 100 begin\n        return b - 100;\n    end\n"
            f"    return b;\nend\n"
            for k in range(funcs)
        )
    main = "".join(f"import m{m};\n" for m in range(mods))
    main += "function main() -> I64 begin\n    let acc: I64 = 0;\n"
    for m in range(mods):
        for k in range(funcs):
            main += f"    acc = acc + m{m}.f{k}({k});\n"
    main += "    print acc;\n    return 0;\nend\n"
    files["main.ldx"] = main
    return files


def matching_sources(n=50, variants=12):
    out = ["enum Op begin\n"] + [f"    V{v};\n" for v in range(variants)] + ["end\n"]
    for k in range(n):
        arms = ",\n".join(
            f"        Op::V{v} => begin return x + {v + k}; end" for v in range(variants)
        )
        out.append(
            f"function h{k}(o: Op, x: I64) -> I64 begin\n"
            f"    match o begin\n{arms}\n    end\n    return x;\nend\n"
        )
    out.append("function main() -> I64 begin\n    let o: Op = Op::V3;\n    let acc: I64 = 0;\n")
    out += [f"    acc = acc + h{k}(o, {k});\n" for k in range(n)]
    out.append("    print acc;\n    return 0;\nend\n")
    return {"main.ldx": "".join(out)}


def call_all(prefix, n):
    body = "".join(f"    acc = acc + {prefix}{k}({k});\n" for k in range(n))
    return f"function main() -> I64 begin\n    let acc: I64 = 0;\n{body}    print acc;\n    return 0;\nend\n"


# Runtime workloads -------------------------------------------------------------

def loop_main(setup, turns, body, result="acc"):
    return (
        f"function main() -> I64 begin\n{setup}    let i: I64 = 0;\n"
        f"    while i < {turns} begin\n{body}        i = i + 1;\n    end\n"
        f"    print {result};\n    return 0;\nend\n"
    )


def rt_division():
    return {"main.ldx": loop_main(
        "    let acc: I64 = 0;\n",
        60_000_000,
        "        let d: I64 = i - i / 97 * 97 + 1;\n"
        "        acc = acc + i / d + (1000000007 - i) / d - acc / 1024;\n",
    )}


def rt_shift():
    return {"main.ldx": loop_main(
        "    let acc: I64 = 0;\n",
        120_000_000,
        "        let s: I64 = i - i / 64 * 64;\n"
        "        acc = acc + (i << s >> s) + (i >> s) - (acc >> 7);\n",
    )}


def rt_hf2():
    """Checked division, remainder and shifts. No `let` inside the loop: the HF-2
    commits predate DF-13 (LEX-HF-6) and overflow the stack on one."""
    return {"main.ldx": loop_main(
        "    let acc: I64 = 0;\n    let d: I64 = 1;\n    let s: I64 = 0;\n",
        60_000_000,
        "        d = (i & 63) + 1;\n"
        "        s = i & 31;\n"
        "        acc = (acc + i / d + i % d + (i << s) + (acc >> s)) & 1048575;\n",
    )}


def rt_elements():
    n = 64
    zeros = ", ".join(str(v) for v in range(n))
    return {"main.ldx": loop_main(
        f"    let a: [I64; {n}] = [{zeros}];\n    let acc: I64 = 0;\n",
        200_000_000,
        f"        let j: I64 = i & {n - 1};\n"
        f"        a[j] = (a[j] + a[(j + 7) & {n - 1}] + i) & 1048575;\n"
        f"        acc = (acc + a[j]) & 1048575;\n",
    )}


def rt_struct_copy():
    """Copies are read before their source changes, so address and value
    semantics must print the same number."""
    fields = [f"f{k}" for k in range(8)]
    decl = "struct P begin\n" + "".join(f"    {f}: I64;\n" for f in fields) + "end\n"
    decl += "function peek(p: P) -> I64 begin\n    return p.f0 + p.f7;\nend\n"
    init = "P(1, 2, 3, 4, 5, 6, 7, 8)"
    main = loop_main(
        f"    let src: P = {init};\n    let dst: P = {init};\n"
        f"    let ring: [P; 4] = [{init}, {init}, {init}, {init}];\n"
        f"    let acc: I64 = 0;\n",
        100_000_000,
        "        dst = src;\n"
        "        ring[i & 3] = dst;\n"
        "        let got: P = ring[i & 3];\n"
        "        acc = (acc + peek(got) + dst.f3) & 1048575;\n"
        "        src.f0 = i & 255;\n"
        "        src.f7 = acc & 255;\n",
    )
    return {"main.ldx": decl + main}


WORKLOADS = {
    # name: (kind, revisions, generator)
    "compile_generics": ("compile", HF7_REVS, generics_sources),
    "compile_modules": ("compile", HF7_REVS, modules_sources),
    "compile_matching": ("compile", HF7_REVS, matching_sources),
    "rt_division": ("runtime", HF7_REVS, rt_division),
    "rt_shift": ("runtime", HF7_REVS, rt_shift),
    "rt_elements": ("runtime", HF7_REVS, rt_elements),
    "rt_struct_copy": ("runtime", HF7_REVS, rt_struct_copy),
    "rt_hf2": ("runtime", HF2_REVS, rt_hf2),
}


# Measurement -------------------------------------------------------------------

def timed(cmd, cwd=None, env=None):
    start = time.perf_counter()
    done = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True)
    seconds = time.perf_counter() - start
    if done.returncode != 0:
        sys.exit(f"FAILED ({done.returncode}): {cmd}\n{done.stdout}{done.stderr}")
    return seconds, done.stdout


def stats(samples):
    median = statistics.median(samples)
    return {
        "samples": [round(s, 4) for s in samples],
        "median": median,
        "min": min(samples),
        "max": max(samples),
        "n": (max(samples) - min(samples)) / median,
    }


def write_sources(scratch):
    hashes = {}
    for name, (_, _, generate) in WORKLOADS.items():
        directory = scratch / "src" / name
        directory.mkdir(parents=True, exist_ok=True)
        digest = hashlib.sha256()
        size = 0
        for rel, text in sorted(generate().items()):
            (directory / rel).write_text(text)
            digest.update(f"{rel}\0{len(text)}\0{text}".encode())
            size += len(text)
        hashes[name] = {"sha256": digest.hexdigest(), "bytes": size}
    return hashes


def compile_cmd(scratch, rev, name):
    out = scratch / "bin" / rev / name
    out.parent.mkdir(parents=True, exist_ok=True)
    return out, [str(scratch / f"target-{rev}/release/logicodex"), "compile", "--profile", "std",
                 "-o", str(out), str(scratch / "src" / name / "main.ldx")]


def measure_workloads(scratch, samples, record):
    for name, (kind, revs, _) in WORKLOADS.items():
        times = {rev: [] for rev in revs}
        outputs, sizes, cmds = {}, {}, {}
        for rev in revs:
            out, cmd = compile_cmd(scratch, rev, name)
            cmds[rev] = (out, cmd)
            timed(cmd)  # warm-up, not sampled
            outputs[rev] = timed([str(out)])[1].strip()
        # Revisions alternate, and swap order each round, so drift hits both.
        for turn in range(samples):
            for rev in revs if turn % 2 == 0 else revs[::-1]:
                out, cmd = cmds[rev]
                if kind == "compile":
                    times[rev].append(timed(cmd)[0])
                else:
                    seconds, stdout = timed([str(out)])
                    if stdout.strip() != outputs[rev]:
                        sys.exit(f"UNSTABLE OUTPUT {name} {rev}: {stdout!r}")
                    times[rev].append(seconds)
        if len(set(outputs.values())) != 1:
            sys.exit(f"OUTPUT DIFFERS between revisions for {name}: {outputs}")
        for rev in revs:
            sizes[rev] = cmds[rev][0].stat().st_size
        record[name] = {
            "kind": kind,
            "output": outputs[revs[0]],
            "revisions": {rev: {**stats(times[rev]), "binary_bytes": sizes[rev]} for rev in revs},
        }
        print(name, {rev: (round(statistics.median(t), 3), round(stats(t)["n"], 3)) for rev, t in times.items()},
              flush=True)


def measure_builds(scratch, count):
    tree = scratch / "wt-82c64bc"
    env = {**os.environ, "CARGO_TARGET_DIR": str(scratch / "target-build-timing")}
    build = ["cargo", "build", "--release", "--bin", "logicodex"]
    cold, incremental = [], []
    for _ in range(count):
        timed(["cargo", "clean"], cwd=tree, env=env)
        cold.append(timed(build, cwd=tree, env=env)[0])
        (tree / "src/lib.rs").touch()
        incremental.append(timed(build, cwd=tree, env=env)[0])
        print("build", round(cold[-1], 2), round(incremental[-1], 2), flush=True)
    compiler = scratch / "target-build-timing/release/logicodex"
    return {"cold": stats(cold), "touch_lib_rs": stats(incremental),
            "compiler_bytes": compiler.stat().st_size}


def host():
    def run(*cmd):
        return subprocess.run(cmd, capture_output=True, text=True).stdout.strip()

    cpu = next(line.split(":", 1)[1].strip() for line in open("/proc/cpuinfo") if line.startswith("model name"))
    return {"cpu": cpu, "cpus": os.cpu_count(), "kernel": run("uname", "-r"), "rustc": run("rustc", "-V"),
            "cargo": run("cargo", "-V"), "llvm": run(os.environ.get("LLVM_CONFIG_PATH", "llvm-config"), "--version"), "cc": run("cc", "--version").splitlines()[0],
            "llvm_config": os.environ.get("LLVM_CONFIG_PATH"), "rustflags": os.environ.get("RUSTFLAGS")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scratch", type=Path)
    parser.add_argument("--samples", type=int, default=10)
    parser.add_argument("--builds", type=int, default=5)
    args = parser.parse_args()
    scratch = args.scratch.resolve()

    result = {"host": host(), "load_before": os.getloadavg(), "sources": write_sources(scratch),
              "compilers": {}, "workloads": {}}
    for rev in REVS:
        tree = scratch / f"wt-{rev}"
        env = {**os.environ, "CARGO_TARGET_DIR": str(scratch / f"target-{rev}")}
        timed(["cargo", "build", "--release", "--bin", "logicodex"], cwd=tree, env=env)
        result["compilers"][rev] = {
            "commit": timed(["git", "rev-parse", "HEAD"], cwd=tree)[1].strip(),
            "bytes": (scratch / f"target-{rev}/release/logicodex").stat().st_size,
        }
    measure_workloads(scratch, args.samples, result["workloads"])
    if args.builds:
        result["builds"] = measure_builds(scratch, args.builds)
    result["load_after"] = os.getloadavg()
    (scratch / "results.json").write_text(json.dumps(result, indent=1) + "\n")


if __name__ == "__main__":
    main()
