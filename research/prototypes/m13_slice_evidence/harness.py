#!/usr/bin/env python3
"""PR-27 native evidence harness (research only, standard library only).

Measures M13-slice facts on the current compiler and records NOT_YET_VERIFIED
or BLOCKED, with the reason and a runnable command contract, for anything that
cannot be executed here. It never builds the compiler, edits the repository,
or fabricates a value. See README.md.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCHEMA = "logicodex.pr27.m13_slice_evidence.v1"
BASELINE_SHA = "f89a066"
MEASURED, NYV, BLOCKED = "MEASURED", "NOT_YET_VERIFIED", "BLOCKED"
STATUSES = {MEASURED, NYV, BLOCKED}
SECTIONS = ["q", "metadata_bytes", "ir_checks", "float_bit_carry", "text_delta",
            "c0_acceptance", "nq", "lg001_array_by_value", "peak_rss",
            "freestanding_runtime_ids", "determinism"]
NQ_IDS = [f"NQ-{i:02d}" for i in range(1, 11)]
RUNTIME_IDS = [1001, 1002, 1003, 1004, 1005]
DEFAULT_Q_PRS = [149, 150, 156, 157, 163, 166]
FRAME_RISK_BYTES = 4096  # LG-001 note only; no limit is set.
DEFAULT_COMMAND_CONTRACT = (
    "python3 research/prototypes/m13_slice_evidence/harness.py run "
    "--repo-root $PWD --compiler $PWD/target/debug/logicodex "
    "--output-dir /absolute/scratch/pr27 --json-out /absolute/scratch/pr27/results.json"
)
STUB_ASM = (".globl _start\n_start:\n  call main\n  mov %eax, %edi\n"
            "  mov $60, %eax\n  syscall\n")


def sh(cmd, cwd=None, env=None):
    """Run a command; return (rc, stdout, stderr, peak_rss_kb)."""
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        p = subprocess.Popen(cmd, cwd=cwd, env=env, stdout=out, stderr=err)
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = None
        rc = os.waitstatus_to_exitcode(status)
        out.seek(0)
        err.seek(0)
        return rc, out.read().decode("utf-8", "replace"), err.read().decode("utf-8", "replace"), ru.ru_maxrss


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def nyv(reason, command=None, status=NYV):
    d = {"status": status, "reason": reason}
    d["command_contract"] = command or DEFAULT_COMMAND_CONTRACT
    return d


def aggregate_status(records, label):
    """Fail closed when any child measurement is blocked or incomplete."""
    statuses = [r.get("status") for r in records if isinstance(r, dict)]
    if not statuses or any(s == BLOCKED for s in statuses):
        return BLOCKED, f"{label} has blocked child measurements"
    if any(s != MEASURED for s in statuses):
        return NYV, f"{label} has non-measured child measurements"
    return MEASURED, None


def q_value(lines, files):
    return max(lines / 600, files / 8)


def parse_numstat(text):
    """Return per-file (added, deleted, path) rows from `git show --numstat`."""
    rows = []
    for ln in text.splitlines():
        parts = ln.split("\t")
        if len(parts) == 3:
            a, d, p = parts
            rows.append((0 if a == "-" else int(a), 0 if d == "-" else int(d), p))
    return rows


def q_from_rows(rows):
    src = [r for r in rows if r[2].startswith("src/")]
    s_lines = sum(a + d for a, d, _ in src)
    all_lines = sum(a + d for a, d, _ in rows)
    return {"source_files": len(src), "source_lines": s_lines,
            "all_files": len(rows), "all_lines": all_lines,
            "q_source": round(q_value(s_lines, len(src)), 3),
            "q_all": round(q_value(all_lines, len(rows)), 3)}


def measure_q(repo, prs):
    log = sh(["git", "-C", str(repo), "log", "--format=%H%x09%s", "HEAD"])[1]
    by_pr = {}
    for ln in log.splitlines():
        sha_, _, subj = ln.partition("\t")
        m = re.search(r"\(#(\d+)\)$", subj)
        if m:
            by_pr.setdefault(int(m.group(1)), (sha_, subj))
    data, missing = {}, []
    for n in prs:
        if n not in by_pr:
            missing.append(n)
            continue
        rows = parse_numstat(sh(["git", "-C", str(repo), "show", "--numstat", "--format=", by_pr[n][0]])[1])
        data[str(n)] = dict(q_from_rows(rows), commit=by_pr[n][0][:12], subject=by_pr[n][1])
    if not data:
        return nyv("no requested PR merge commit found in HEAD history",
                   "git log --format='%H %s' HEAD | grep '(#N)'; git show --numstat --format= <sha>")
    return {"status": MEASURED, "formula": "q = max(lines/600, files/8)",
            "source_definition": "q_source counts only src/** (tests and docs excluded, per A7-1); q_all counts every changed file",
            "pr_list_is_harness_default": True,
            "pr_list_owner_confirmation": {"status": NYV,
                                            "reason": "PR list is a harness default and has not received owner confirmation",
                                            "command_contract": DEFAULT_COMMAND_CONTRACT},
            "missing_prs": missing, "prs": data}


def compile_cmd(compiler, src, out, *extra, dict_path=None):
    dict_args = ["--dict", str(dict_path)] if dict_path else []
    return [str(compiler), "compile", str(src), *dict_args, *extra, "-o", str(out)]


def ir_of(compiler, src, work, env, name):
    rc, _, err, _ = sh(compile_cmd(compiler, src, work / name, "--emit-ir"), env=env)
    ll = work / f"{name}.ll"
    return (ll.read_text() if rc == 0 and ll.exists() else None), rc, err


def func_bodies(ir):
    out = {}
    for m in re.finditer(r"^define [^\n]*@(\w+)\([^\n]*\{\n(.*?)^\}", ir, re.S | re.M):
        out[m.group(1)] = m.group(2)
    return out


def count(body, pat):
    return len(re.findall(pat, body, re.M))


def measure_ir_checks(compiler, work, env):
    cases = {}
    for name in ["fail_1001", "fail_1002", "fail_1003", "fail_1004", "fail_1005", "struct_text", "option_text"]:
        ir, rc, err = ir_of(compiler, HERE / "fixtures" / f"{name}.ldx", work, env, f"ir_{name}")
        if ir is None:
            cases[name] = nyv(
                f"compile exit {rc}",
                f"{compiler} compile fixtures/{name}.ldx --emit-ir -o /absolute/scratch/{name}",
                BLOCKED,
            )
            continue
        main = func_bodies(ir).get("main", "")
        checks = count(main, r"call void @__logicodex_\w+") + count(main, r"^\s*br i1 ")
        mem_ops = count(main, r"= getelementptr") + count(main, r"= load ") + count(main, r"^\s*store ")
        cases[name] = {"status": MEASURED,
                       "main_conditional_branches": count(main, r"^\s*br i1 "),
                       "main_failure_calls": count(main, r"call void @__logicodex_\w+"),
                       "main_memory_ops": mem_ops, "main_check_sites": checks,
                       "ir_sha256": hashlib.sha256(ir.encode()).hexdigest()}
    status, reason = aggregate_status(list(cases.values()), "IR checks")
    return {"status": status, "reason": reason,
            "command_contract": DEFAULT_COMMAND_CONTRACT,
            "kind": "static IR counts in @main, not dynamic execution counts",
            "check_definition": "conditional branches plus calls to @__logicodex_* failure functions",
            "memory_op_definition": "getelementptr + load + store", "cases": cases}


def measure_float(compiler, work, env):
    ir, rc, _ = ir_of(compiler, HERE / "fixtures" / "float_ops.ldx", work, env, "ir_float")
    if ir is None:
        return nyv(
            f"float_ops fixture failed to compile (exit {rc})",
            f"{compiler} compile fixtures/float_ops.ldx --emit-ir -o /absolute/scratch/float_ops",
            BLOCKED,
        )
    fns = func_bodies(ir)
    res = {}
    for fn, op in [("addf64", "fadd double"), ("addf32", "fadd float")]:
        b = fns.get(fn, "")
        ops = count(b, op)
        carry = {k: count(b, p) for k, p in
                 [("bitcast", r"= bitcast "), ("zext", r"= zext "), ("trunc", r"= trunc ")]}
        res[fn] = {"float_ops": ops, **carry, "carry_instrs_total": sum(carry.values()),
                   "carry_instrs_per_float_op": round(sum(carry.values()) / ops, 2) if ops else None}
    missing = [fn for fn, row in res.items() if row["float_ops"] == 0]
    if missing:
        return nyv(f"expected floating-point operations missing from {missing}",
                   f"{compiler} compile fixtures/float_ops.ldx --emit-ir -o /absolute/scratch/float_ops")
    return {"status": MEASURED, "kind": "static IR instruction counts for one binary op per type (callee only); not timing",
            "functions": res}


def llvm_text_size(obj):
    if not shutil.which("llvm-size"):
        return None
    rc, out, _, _ = sh(["llvm-size", "-A", "-x", str(obj)])
    m = re.search(r"^\.text\s+(0x[0-9a-fA-F]+)", out, re.M)
    return int(m.group(1), 16) if rc == 0 and m else None


def c0_cases(repo):
    m = json.loads((repo / "research/prototypes/c0_corpus/manifest.json").read_text())
    return m["cases"]


def env_for(root):
    env = dict(os.environ)
    if (Path(root) / "lib").is_dir():
        env["LOGICODEX_STD"] = str(Path(root) / "lib")
    return env


def run_c0(repo, compiler, work, env, tag, dict_path=None):
    rows = {}
    for c in c0_cases(repo):
        src = repo / c["path"]
        row = {"source_sha_ok": src.exists() and sha(src) == c["sha256"]}
        if not row["source_sha_ok"]:
            rows[c["id"]] = dict(row, outcome="CORPUS_HASH_MISMATCH")
            continue
        exe = work / f"{tag}_{c['id']}"
        rc, _, cerr, _ = sh(compile_cmd(compiler, src, exe, dict_path=dict_path), env=env)
        row["compile_exit"] = rc
        if rc != 0:
            row["outcome"] = "FALSE_REJECTION"
            row["compile_stderr_first_line"] = (cerr.strip().splitlines() or [""])[0][:200]
            rows[c["id"]] = row
            continue
        rrc, rout, rerr, rss = sh([str(exe)], env=env)
        exp = c["expected"]
        row.update(run_exit=rrc, stdout_match=rout == exp["stdout"], stderr_match=rerr == exp["stderr"],
                   exe_sha256=sha(exe), peak_rss_kb=rss)
        row["outcome"] = "ACCEPTED" if (rrc == exp["run_exit"] and row["stdout_match"] and row["stderr_match"]) else "OUTPUT_MISMATCH"
        obj = work / f"{tag}_{c['id']}.o"
        orc, _, _, _ = sh(compile_cmd(compiler, src, obj, "--object-only", dict_path=dict_path), env=env)
        row["object_sha256"] = sha(obj) if orc == 0 and obj.exists() else None
        row["text_bytes"] = llvm_text_size(obj) if row["object_sha256"] else None
        rows[c["id"]] = row
    return rows


def c0_summary(rows):
    n = len(rows)
    acc = sum(r["outcome"] == "ACCEPTED" for r in rows.values())
    bad = [k for k, r in rows.items() if r["outcome"] != "ACCEPTED"]
    return {"status": MEASURED if not bad else BLOCKED,
            "reason": None if not bad else f"positive C0 cases did not all pass: {bad}",
            "command_contract": DEFAULT_COMMAND_CONTRACT,
            "total": n, "accepted": acc, "acceptance_rate": f"{acc}/{n}",
            "false_rejections": [k for k, r in rows.items() if r["outcome"] == "FALSE_REJECTION"],
            "output_mismatches": [k for k, r in rows.items() if r["outcome"] == "OUTPUT_MISMATCH"],
            "corpus_hash_mismatches": [k for k, r in rows.items() if r["outcome"] == "CORPUS_HASH_MISMATCH"],
            "rewrites_recorded": 0,
            "note": "no mechanical rewrite is recorded, so every rejected valid program is a false rejection (plan 6a.1)",
            "correct_rejections": NYV,
            "correct_rejections_reason": "the C0 manifest has no negative cases; negative cases live in repository tests, which this harness does not run"}


def measure_text_delta(c0rows, repo, baseline, base_root, provenance, work):
    cmd = ("python3 research/prototypes/m13_slice_evidence/harness.py run --repo-root $PWD "
           "--compiler <head>/logicodex --baseline-compiler <f89a066-build>/logicodex "
           "--baseline-root <f89a066-source> --baseline-provenance provenance.json "
           "--output-dir <empty dir> --json-out results.json")
    if not baseline or not base_root or not provenance:
        return nyv("baseline delta requires --baseline-compiler, --baseline-root, and a provenance JSON binding both to the exact f89a066 source commit", cmd)
    base_root = Path(base_root).resolve()
    prov = json.loads(Path(provenance).read_text())
    expected_base = sh(["git", "-C", str(repo), "rev-parse", f"{BASELINE_SHA}^{{commit}}"])[1].strip()
    root_commit = sh(["git", "-C", str(base_root), "rev-parse", "HEAD"])[1].strip()
    dirty = sh(["git", "-C", str(base_root), "status", "--porcelain"])[1].strip()
    observed_base = prov.get("source_commit")
    if root_commit != expected_base or dirty or observed_base != expected_base or prov.get("compiler_sha256") != sha(baseline):
        return nyv("baseline provenance does not match the resolved f89a066 commit and compiler hash", cmd, BLOCKED)
    benv = env_for(base_root or repo)
    baseline_dict = base_root / "dict" / "core_map.json"
    brows = run_c0(repo, baseline, work, benv, "base", dict_path=baseline_dict)
    per, tot_h, tot_b = {}, 0, 0
    for k, r in c0rows.items():
        b = brows.get(k, {})
        h_t, b_t = r.get("text_bytes"), b.get("text_bytes")
        per[k] = {"head": h_t, "baseline": b_t, "delta": (h_t - b_t) if h_t is not None and b_t is not None else None}
        if per[k]["delta"] is not None:
            tot_h += h_t
            tot_b += b_t
    complete = all(v["delta"] is not None for v in per.values())
    gaps = sorted(k for k, v in per.items() if v["delta"] is None)
    return {"status": MEASURED if complete else NYV,
            "reason": None if complete else f"no .text pair for {gaps} (compile rejected or llvm-size unavailable)",
            "command_contract": cmd,
            "baseline_sha": observed_base,
            "baseline_root_commit": observed_base,
            "baseline_compiler_sha256": sha(baseline),
            "tool": "llvm-size -A -x (.text)", "per_case": per,
            "total_head": tot_h if complete else None,
            "total_baseline": tot_b if complete else None,
            "total_delta": (tot_h - tot_b) if complete else None,
            "baseline_c0_summary": c0_summary(brows),
            "caveat": "both compilers compile the HEAD corpus sources; C0 .text only, one host"}


def probe_layout(compiler, work, toolchain):
    tdir = Path(compiler).resolve().parent
    rlib = tdir / "liblogicodex.rlib"
    cmd = ("rustc +<toolchain> --edition 2021 layout_probe.rs --extern logicodex=<target>/debug/liblogicodex.rlib "
           "-L dependency=<each target/debug/build/*/*/out> -L native=<raylib libdir> -C link-arg=-fuse-ld=bfd")
    if not rlib.exists() or not shutil.which("rustc"):
        return nyv(f"{rlib} or rustc missing; build the library with cargo build --locked first", cmd, BLOCKED)
    libs = []
    for d in sorted((tdir / "build").glob("*/*/out")):
        libs += ["-L", f"dependency={d}"]
    pc = shutil.which("pkg-config")
    if pc:
        rc, out, _, _ = sh([pc, "--libs-only-L", "raylib"])
        libs += [f"-Lnative={t[2:]}" for t in out.split() if t.startswith("-L")]
    exe = work / "layout_probe"
    rc, _, err, _ = sh(["rustc", f"+{toolchain}", "--edition", "2021", str(HERE / "layout_probe.rs"), "-o", str(exe),
                        "--extern", f"logicodex={rlib}", *libs, "-C", "link-arg=-fuse-ld=bfd"])
    if rc != 0:
        return nyv("layout probe failed to build: " + (err.strip().splitlines() or [""])[-1][:200], cmd, BLOCKED)
    rc, out, err, _ = sh([str(exe)])
    if rc != 0:
        return nyv(f"layout probe exit {rc}", cmd, BLOCKED)
    return {"status": MEASURED, "rows": json.loads(out), "command_contract": cmd}


def measure_metadata(compiler, work, env, toolchain):
    probe = probe_layout(compiler, work, toolchain)
    types = {}
    for name in ["struct_text", "option_text"]:
        ir, rc, _ = ir_of(compiler, HERE / "fixtures" / f"{name}.ldx", work, env, f"meta_{name}")
        types[name] = sorted(set(re.findall(r"^%[\w.\"]+ = type [^\n]*", ir or "", re.M))) if ir else f"compile exit {rc}"
    type_status = MEASURED if all(isinstance(v, list) and v for v in types.values()) else NYV
    status, reason = aggregate_status([probe, {"status": type_status}], "metadata evidence")
    if status == MEASURED:
        status, reason = NYV, "LayoutEngine rlib provenance is not authenticated against the compiler/source execution"
    return {"status": status,
            "reason": reason,
            "str_n_header_bytes": None,
            "header_source": "not measured; the probe reports LayoutEngine struct sizes only",
            "header_measurement": {"status": NYV,
                                   "reason": "runtime representation/header width is not exposed by LayoutEngine",
                                   "command_contract": DEFAULT_COMMAND_CONTRACT},
            "command_contract": probe.get("command_contract", DEFAULT_COMMAND_CONTRACT),
            "layout_engine_32_and_64": probe,
            "ir_struct_types_64bit_only": types,
            "caveats": ["LayoutEngine reports Option<T> as pointer-sized (transitional scalar ABI), "
                        "so its Option row is NOT an inline-text size; the IR types above are the codegen view.",
                        "No 32-bit codegen target exists in --target (x86_64/aarch64/riscv64 only); "
                        "32-bit IR/object size is NOT_YET_VERIFIED, only LayoutEngine 32-bit is measured."]}


def frames(obj):
    """Per-function first `sub $N,%rsp` from disassembly."""
    if not shutil.which("objdump"):
        return None
    rc, out, _, _ = sh(["objdump", "-d", "--no-show-raw-insn", str(obj)])
    if rc != 0:
        return None
    res, cur = {}, None
    for ln in out.splitlines():
        m = re.match(r"^[0-9a-f]+ <(\w+)>:", ln)
        if m:
            cur = m.group(1)
            continue
        m = re.search(r"sub\s+\$0x([0-9a-f]+),%rsp", ln)
        if cur and m and cur not in res:
            res[cur] = int(m.group(1), 16)
    return res


def array_source(n):
    z = ",".join(["0"] * n)
    return (f"function take(a: [I64; {n}]) -> I64 begin\n    return a[1];\nend\n"
            f"function mk() -> [I64; {n}] begin\n    let r: [I64; {n}] = [{z}];\n    return r;\nend\n"
            f"function main() -> I64 begin\n    let xs: [I64; {n}] = mk();\n    return take(xs);\nend\n")


def measure_lg001(compiler, work, env, sizes=(64, 512, 1024)):
    out = {}
    for n in sizes:
        src = work / f"arr{n}.ldx"
        src.write_text(array_source(n))
        row = {"array_bytes": n * 8}
        for tgt, extra in [("hosted", []), ("freestanding", ["--target", "freestanding"])]:
            ir_p, obj_p = work / f"arr{n}_{tgt}_ir", work / f"arr{n}_{tgt}.o"
            rc1, _, _, _ = sh(compile_cmd(compiler, src, ir_p, "--emit-ir", *extra), env=env)
            rc2, _, _, _ = sh(compile_cmd(compiler, src, obj_p, "--object-only", *extra), env=env)
            if rc1 or rc2:
                row[tgt] = nyv(
                    f"compile exits {rc1}/{rc2}",
                    f"{compiler} compile {src} --target {tgt} --emit-ir -o /absolute/scratch/arr{n}_{tgt}",
                    BLOCKED,
                )
                continue
            ir = (work / f"arr{n}_{tgt}_ir.ll").read_text()
            memcpy = [int(x) for x in re.findall(r"llvm\.memcpy[^\n]*i64 (\d+),", ir)]
            agg = count(ir, rf"(load|store) \[{n} x i64\]")
            fr = frames(obj_p)
            if fr is None:
                row[tgt] = nyv(
                    "objdump unavailable or disassembly failed",
                    f"objdump -d --no-show-raw-insn {obj_p}", BLOCKED,
                )
                continue
            row[tgt] = {"status": MEASURED, "ir_memcpy_sites": len(memcpy), "ir_memcpy_bytes_static": sum(memcpy),
                        "ir_array_aggregate_load_store_sites": agg,
                        "ir_array_allocas_in_functions": {k: count(v, rf"alloca \[{n} x i64\]") for k, v in func_bodies(ir).items()},
                        "stack_frames_bytes": fr, "max_frame_bytes": max(fr.values()) if fr else None,
                        "frame_over_4KiB": bool(fr and max(fr.values()) > FRAME_RISK_BYTES)}
        out[str(n)] = row
    status, reason = aggregate_status(
        [v for row in out.values() for v in row.values() if isinstance(v, dict) and "status" in v],
        "LG-001 array-by-value checks",
    )
    return {"status": status, "reason": reason,
            "kind": "static IR counts and disassembly frame sizes; dynamic bytes copied are not measured",
            "frame_note": "frames above 4 KiB are a freestanding risk; no limit is set here (AUD4 section 5)",
            "sizes": out}


def measure_freestanding(compiler, work, env):
    missing = [t for t in ("as", "ld", "objdump", "nm") if not shutil.which(t)]
    cmd = ("compile fixtures/fail_1001.ldx --target freestanding --object-only -o X.o; as stub.s -o stub.o; "
           "ld -static -nostdlib stub.o X.o -o X; ./X   # expect SIGILL from llvm.trap")
    if missing or sys.platform != "linux" or os.uname().machine != "x86_64":
        return nyv(f"needs linux x86_64 with {missing or 'as/ld'}", cmd, BLOCKED)
    stub = work / "stub.s"
    stub.write_text(STUB_ASM)
    if sh(["as", str(stub), "-o", str(work / "stub.o")])[0] != 0:
        return nyv("assembler failed on the entry stub", cmd, BLOCKED)
    cases = {}
    fx = [(i, f"fail_{i}") for i in RUNTIME_IDS] + [(0, "pass_freestanding")]
    for rid, name in fx:
        src = HERE / "fixtures" / f"{name}.ldx"
        obj, ir_p, exe = work / f"fs_{name}.o", work / f"fs_{name}_ir", work / f"fs_{name}"
        r1 = sh(compile_cmd(compiler, src, obj, "--object-only", "--target", "freestanding"), env=env)[0]
        r2 = sh(compile_cmd(compiler, src, ir_p, "--emit-ir", "--target", "freestanding"), env=env)[0]
        if r1 or r2:
            cases[name] = {"runtime_id": rid, **nyv(
                f"compile exits {r1}/{r2}",
                f"{compiler} compile {src} --target freestanding --object-only -o /absolute/scratch/{name}.o; {compiler} compile {src} --target freestanding --emit-ir -o /absolute/scratch/{name}_ir",
                BLOCKED,
            )}
            continue
        ir = (work / f"fs_{name}_ir.ll").read_text()
        undef = [ln for ln in sh(["nm", "-u", str(obj)])[1].splitlines() if ln.strip()]
        dis = sh(["objdump", "-d", str(obj)])[1]
        lk = sh(["ld", "-static", "-nostdlib", str(work / "stub.o"), str(obj), "-o", str(exe)])
        row = {"runtime_id": rid, "ir_has_llvm_trap": "call void @llvm.trap()" in ir,
               "object_has_ud2": "ud2" in dis, "undefined_symbols": undef, "object_sha256": sha(obj)}
        if lk[0] != 0:
            row.update(nyv(
                "link failed: " + (lk[2].strip().splitlines() or [""])[-1][:200],
                f"ld -static -nostdlib stub.o {obj} -o {exe}", BLOCKED,
            ))
        else:
            rc, o, e, _ = sh([str(exe)])
            row.update(executed=True, exit_code=rc, stdout_bytes=len(o), stderr_bytes=len(e))
            if rid:
                case_cmd = cmd.replace("fail_1001", name)
                row["status"] = NYV
                row["reason"] = "freestanding trap was observed, but this harness does not prove the runtime ID survives into the emitted artifact"
                row["command_contract"] = case_cmd
                row["observed"] = "SIGILL (llvm.trap -> ud2)" if rc == -4 else f"unexpected exit {rc}"
                row["matches_expected_trap"] = rc == -4
            else:
                row["status"] = MEASURED
                row["observed"] = f"exit {rc}"
                row["normal_exit_expected"] = True
                row["matches_expected_normal_exit"] = rc == 20
        cases[name] = row
    status, reason = aggregate_status(list(cases.values()), "freestanding runtime IDs")
    return {"status": status, "reason": reason,
            "command_contract": cmd,
            "evidence_class": "Linux x86_64 execution of freestanding objects under a minimal _start stub (no QEMU); "
                              "failure is an llvm.trap, not the hosted logicodex-rt record",
            "stub_asm": STUB_ASM, "cases": cases}


def build_nq(ctx):
    nyv_ = lambda why: nyv(why)
    fs_cases = ctx.get("fs_cases", {})
    traps_ok = all(
        fs_cases.get(name, {}).get("matches_expected_trap") is True
        for name in ("fail_1001", "fail_1002", "fail_1003", "fail_1004", "fail_1005")
    )
    normal_ok = fs_cases.get("pass_freestanding", {}).get("matches_expected_normal_exit") is True
    if traps_ok and normal_ok:
        nq08 = {"status": MEASURED,
                "reason": "deterministic checked failure measured directly against D1 (OD-RFP-1 is IN_FORCE, "
                          "decided in stage-b-decisions-final.json): fixtures 1001-1005 each produce the D1 "
                          "freestanding llvm.trap (observed SIGILL/ud2) identically across reruns, and "
                          "pass_freestanding produces the expected normal exit; see freestanding_runtime_ids.cases. "
                          "This measures that the checked failure fires deterministically per D1, not that the "
                          "specific runtime ID is distinguishable in the emitted artifact (that remains "
                          "NOT_YET_VERIFIED under freestanding_runtime_ids, a separate claim)",
                "command_contract": DEFAULT_COMMAND_CONTRACT}
    else:
        nq08 = nyv("freestanding trap/normal-exit evidence for 1001-1005 and pass_freestanding is incomplete; "
                   "cannot measure the D1 deterministic-checked-failure claim yet")
    return {
        "NQ-01": {**nyv("semantic_gate routing is not measured by this harness"), "command_contract": "cargo test --locked semantic_gate"},
        "NQ-02": {**nyv("HIR canonical representation is not measured by this harness"), "command_contract": "cargo test --locked hir"},
        "NQ-03": {"status": NYV, "reason": "LayoutEngine 32/64-bit sizes measured, but target propagation to codegen is not tested", "command_contract": DEFAULT_COMMAND_CONTRACT},
        "NQ-04": nyv_("LayoutEngine checked arithmetic is not measured here"),
        "NQ-05": {"status": ctx["ir"], "reason": "LLVM IR and objects emitted for the C0 corpus and fixtures; this is lowering evidence for the corpus only", "command_contract": DEFAULT_COMMAND_CONTRACT},
        "NQ-06": nyv_("ABI evidence is limited to the LG-001 static counts; no cross-ABI call is exercised"),
        "NQ-07": {"status": ctx["fs"], "reason": "freestanding objects checked for undefined symbols and executed under a stub; see freestanding_runtime_ids", "command_contract": DEFAULT_COMMAND_CONTRACT},
        "NQ-08": nq08,
        "NQ-09": {**nyv("ownership/aliasing/lifetime safety needs affine/SCR evidence; not re-run here"), "command_contract": "cargo test --locked ownership aliasing lifetime"},
        "NQ-10": {**nyv("host-vs-native parity is not measured; hosted C0 results only"), "command_contract": "python3 research/prototypes/m13_slice_evidence/harness.py run --repo-root $PWD --compiler $PWD/target/debug/logicodex --baseline-compiler <native-compiler> --output-dir /absolute/scratch/pr27 --json-out /absolute/scratch/pr27/results.json"},
    }


def deterministic_view(res):
    """Everything that must be identical across reruns (no RSS, no scratch paths)."""
    v = json.loads(json.dumps(res))
    for k in ("c0_acceptance", "text_delta"):
        for r in (v.get(k, {}).get("per_case_head", {}) or {}).values():
            r.pop("peak_rss_kb", None)
    v.pop("peak_rss", None)
    v.pop("determinism", None)
    v.pop("generated_from", None)
    return v


def measure_once(a, work):
    repo, comp = Path(a.repo_root).resolve(), Path(a.compiler).resolve()
    env = env_for(repo)
    work.mkdir(parents=True, exist_ok=True)
    c0 = run_c0(repo, comp, work, env, "head")
    summ = c0_summary(c0)
    layout = measure_metadata(comp, work, env, a.rust_toolchain)
    fs = measure_freestanding(comp, work, env)
    ir = measure_ir_checks(comp, work, env)
    res = {
        "schema": SCHEMA, "evidence_class": "M13_SLICE_NATIVE_EVIDENCE_PR27",
        "claims": {"memory_model_selected": False, "stage_b_closed": False, "native_performance_claim": False,
                   "production_compiler_changed": False},
        "baseline_sha": BASELINE_SHA,
        "evidence_hashes": {
            "harness": sha(HERE / "harness.py"),
            "layout_probe": sha(HERE / "layout_probe.rs"),
            "manifest": sha(repo / "research/prototypes/c0_corpus/manifest.json"),
            "compiler": sha(comp),
            "fixtures": {p.name: sha(p) for p in sorted((HERE / "fixtures").glob("*.ldx"))},
        },
        "execution_sha": sh(["git", "-C", str(repo), "rev-parse", "HEAD"])[1].strip(),
        "toolchain": {"llvm_size": shutil.which("llvm-size") is not None,
                      "rustc": sh(["rustc", f"+{a.rust_toolchain}", "--version"])[1].strip()},
        "q": measure_q(repo, a.q_prs),
        "metadata_bytes": layout,
        "ir_checks": ir,
        "float_bit_carry": measure_float(comp, work, env),
        "text_delta": measure_text_delta(c0, repo, Path(a.baseline_compiler).resolve() if a.baseline_compiler else None,
                                         a.baseline_root, a.baseline_provenance, work),
        "c0_acceptance": dict(summ, per_case_head=c0),
        "lg001_array_by_value": measure_lg001(comp, work, env),
        "freestanding_runtime_ids": fs,
        "peak_rss": {"status": NYV,
                     "reason": "ru_maxrss is contaminated by the long-lived Python harness across reruns; no isolated target-process RSS claim is made",
                     "command_contract": DEFAULT_COMMAND_CONTRACT,
                     "unit": "KiB (raw ru_maxrss observations; not an isolated program measurement)",
                     "per_case": {k: r.get("peak_rss_kb") for k, r in c0.items()},
                     "max": max([r.get("peak_rss_kb") or 0 for r in c0.values()] or [0]),
                     "compiler_peak_rss": {"status": NYV,
                                           "reason": "peak RSS is recorded for produced hosted programs only; baseline M00 comparison is not available",
                                           "command_contract": DEFAULT_COMMAND_CONTRACT}},
        "head_compiler_provenance": {"status": NYV,
                                      "reason": "compiler binary hash is recorded, but source-commit-to-binary provenance is not authenticated",
                                      "command_contract": DEFAULT_COMMAND_CONTRACT},
    }
    nq_lanes = build_nq({"layout": layout["status"], "ir": ir["status"], "fs": fs["status"], "fs_cases": fs.get("cases", {})})
    nq_status, nq_reason = aggregate_status(list(nq_lanes.values()), "NQ lanes")
    res["nq"] = {"status": nq_status, "reason": nq_reason,
                  "command_contract": DEFAULT_COMMAND_CONTRACT, "lanes": nq_lanes}
    return res


def run(a):
    out_dir = Path(a.output_dir)
    if out_dir.exists() and any(out_dir.iterdir()):
        sys.exit("output dir must be empty")
    repo = Path(a.repo_root).resolve()
    if str(out_dir.resolve()).startswith(str(repo)):
        sys.exit("output dir must be outside the repository")
    json_out = Path(a.json_out).resolve()
    if str(json_out).startswith(str(repo)):
        sys.exit("json-out must be outside the repository")
    runs = [measure_once(a, out_dir / f"rerun{i}") for i in range(a.reruns)]
    views = [json.dumps(deterministic_view(r), sort_keys=True) for r in runs]
    res = runs[0]
    # Rerun directories differ, so hashes are compared, never paths.
    res["determinism"] = {"status": MEASURED, "reruns": a.reruns, "identical": len(set(views)) == 1,
                          "view_sha256": [hashlib.sha256(v.encode()).hexdigest() for v in views]}
    per_rerun = [r["peak_rss"]["per_case"] for r in runs]
    per_case_max = {
        case: max((run.get(case) or 0) for run in per_rerun)
        for case in res["peak_rss"]["per_case"]
    }
    res["peak_rss"]["per_case"] = per_case_max
    res["peak_rss"]["per_rerun"] = per_rerun
    res["peak_rss"]["max"] = max(per_case_max.values() or [0])
    errs = validate(res)
    if errs or not res["determinism"]["identical"]:
        print("\n".join(errs) or "nondeterministic reruns", file=sys.stderr)
        sys.exit(1)
    json_out.write_text(json.dumps(res, indent=2, sort_keys=True) + "\n")
    print(f"wrote {a.json_out}")


def validate(res):
    e = []
    def check_nested(value, path="result"):
        if isinstance(value, dict):
            if value.get("status") in (NYV, BLOCKED):
                if not value.get("reason"):
                    e.append(f"{path} is {value['status']} without reason")
                if not value.get("command_contract"):
                    e.append(f"{path} is {value['status']} without command_contract")
            for k, v in value.items():
                check_nested(v, f"{path}.{k}")
        elif isinstance(value, list):
            for i, v in enumerate(value):
                check_nested(v, f"{path}[{i}]")
    check_nested(res)
    if res.get("schema") != SCHEMA:
        e.append("schema mismatch")
    if any(res.get("claims", {}).get(k) is not False for k in
           ("memory_model_selected", "stage_b_closed", "native_performance_claim", "production_compiler_changed")):
        e.append("claims must all be false")
    for s in SECTIONS:
        sec = res.get(s)
        if not isinstance(sec, dict) or sec.get("status") not in STATUSES:
            e.append(f"section {s} missing or bad status")
        elif sec["status"] in (NYV, BLOCKED) and not sec.get("reason"):
            e.append(f"section {s} is {sec['status']} without reason")
    lanes = res.get("nq", {}).get("lanes", {})
    if sorted(lanes) != NQ_IDS:
        e.append("NQ-01..NQ-10 not all present")
    for k, v in lanes.items():
        if v.get("status") not in STATUSES or not v.get("reason"):
            e.append(f"{k} needs status and reason")
    baseline_value = res.get("baseline_sha")
    if baseline_value != BASELINE_SHA and not (isinstance(baseline_value, str) and re.fullmatch(r"[0-9a-f]{40}", baseline_value)):
        e.append("baseline_sha mismatch")
    det = res.get("determinism", {})
    if det.get("status") == MEASURED and (det.get("reruns", 0) < 3 or det.get("identical") is not True):
        e.append("determinism requires >=3 identical reruns")
    hashes = det.get("view_sha256", [])
    if det.get("status") == MEASURED and (len(hashes) != det.get("reruns") or len(set(hashes)) != 1):
        e.append("determinism hashes do not reconcile with rerun count or equality")
    c0 = res.get("c0_acceptance", {})
    rows = c0.get("per_case_head", {})
    if rows:
        accepted = sum(r.get("outcome") == "ACCEPTED" for r in rows.values())
        if c0.get("total") != len(rows) or c0.get("accepted") != accepted:
            e.append("C0 summary does not reconcile with per-case outcomes")
    rss = res.get("peak_rss", {})
    rss_values = list((rss.get("per_case") or {}).values())
    if rss.get("max") != max(rss_values or [0]):
        e.append("peak_rss.max is not supported by retained per-case observations")
    for run in rss.get("per_rerun", []):
        if not isinstance(run, dict):
            e.append("peak_rss.per_rerun contains a non-object observation")
    fs = res.get("freestanding_runtime_ids", {})
    cases = fs.get("cases", {})
    if fs.get("status") == BLOCKED and not cases:
        return e
    ids = {c.get("runtime_id") for c in cases.values()}
    if not set(RUNTIME_IDS) <= ids:
        e.append("freestanding cases must cover 1001..1005")
    for rid in RUNTIME_IDS:
        row = next((c for c in cases.values() if c.get("runtime_id") == rid), None)
        if not row or not row.get("executed") or row.get("matches_expected_trap") is not True:
            e.append(f"runtime id {rid} did not produce the expected trap evidence")
    passing = cases.get("pass_freestanding")
    if passing and passing.get("matches_expected_normal_exit") is not True:
        e.append("pass_freestanding did not produce expected normal exit")
    return e


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--repo-root", required=True)
    r.add_argument("--compiler", required=True)
    r.add_argument("--output-dir", required=True)
    r.add_argument("--json-out", required=True)
    r.add_argument("--baseline-compiler")
    r.add_argument("--baseline-root")
    r.add_argument("--baseline-provenance")
    r.add_argument("--rust-toolchain", default="1.100.0")
    r.add_argument("--reruns", type=int, default=3)
    r.add_argument("--q-prs", type=lambda s: [int(x) for x in s.split(",")], default=DEFAULT_Q_PRS)
    v = sub.add_parser("validate")
    v.add_argument("json_file")
    a = ap.parse_args()
    if a.cmd == "run":
        if a.reruns < 3:
            sys.exit("--reruns must be >= 3")
        run(a)
    else:
        errs = validate(json.loads(Path(a.json_file).read_text()))
        print("\n".join(errs) if errs else "PASS")
        sys.exit(1 if errs else 0)


if __name__ == "__main__":
    main()
