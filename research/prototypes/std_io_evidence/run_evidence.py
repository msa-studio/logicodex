#!/usr/bin/env python3
"""PR-17 I/O evidence runner (amendment A17-2.3).

Builds the compiler, compiles small Logicodex programs, runs each scenario
natively and records command, exit code, stdout/stderr SHA-256 and `nm -u`
results. Output is deterministic: no timestamps, sorted keys, scratch paths
normalised. Usage: run_evidence.py [--output FILE] [--check]
  --output FILE  write evidence JSON there (default: evidence.json next to this file)
  --check        write nothing; exit 1 if the run differs from the committed evidence.json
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
REPO = HERE.parents[2]
BIN = REPO / "target" / "debug" / "logicodex"
ENV = dict(os.environ, LOGICODEX_STD=str(REPO / "lib"), LC_ALL="C")

CODE_FN = """function code(r: Result<I64, IoError>) -> I64 begin
    match r begin
        Ok(n) => begin return n; end,
        Err(e) => begin
            match e begin
                IoError::NotFound => begin return 100; end,
                IoError::PermissionDenied => begin return 101; end,
                IoError::TooLarge => begin return 102; end,
                IoError::InvalidUtf8 => begin return 103; end,
                IoError::EndOfInput => begin return 104; end,
                IoError::Interrupted => begin return 105; end,
                IoError::Other => begin return 106; end
            end
        end
    end
    return 0;
end
"""
ERR_NAMES = {
    100: "NotFound", 101: "PermissionDenied", 102: "TooLarge", 103: "InvalidUtf8",
    104: "EndOfInput", 105: "Interrupted", 106: "Other",
}
GRANT_ALL = ["--grant", "storage.read,storage.write"]
ALL_INTRINSICS = """function main() -> I64 begin
    let buf: STR[8] = "";
    let a: Result<I64, IoError> = file_read_text("/tmp/x", buf);
    let b: Result<I64, IoError> = file_write_text("/tmp/x", "y");
    let g: Bool = file_exists("/tmp/x");
    let d: Result<I64, IoError> = stdin_read_line(buf);
    let e: Result<I64, IoError> = stdout_write("o");
    let f: Result<I64, IoError> = stderr_write("e");
    return 0;
end
"""
PLAIN = "function main() -> I64 begin\n    return 0;\nend\n"
# Unit tests that script EINTR results and short writes through the JIT (src/codegen.rs).
UNIT_TESTS = [
    "injected_eintr_is_retried_at_most_eight_times_then_returned",
    "write_loop_continues_short_writes_and_does_not_count_progress_as_eintr",
    "write_loop_stops_on_zero_progress_and_on_persistent_eintr",
    "errno_mapping_follows_io_6",
]


def program(body):
    return f"{CODE_FN}function main() -> I64 begin\n{body}\nend\n"


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Work:
    """A scratch directory; paths in recorded text are normalised to <work>."""

    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="ldx_io_evidence_"))

    def norm(self, data):
        text = data.decode("utf-8", "replace")
        text = text.replace(str(self.dir), "<work>").replace(str(REPO), "<repo>")
        return text.encode()

    def close(self):
        for root, dirs, _ in os.walk(self.dir):
            for d in dirs:
                os.chmod(Path(root) / d, 0o700)
        shutil.rmtree(self.dir, ignore_errors=True)


def run(work, argv, label, stdin=b"", shell_wrap=None):
    """Run `argv` in the scratch dir; return a record of the observation."""
    cmd = argv
    if shell_wrap:
        cmd = ["sh", "-c", shell_wrap + ' exec "$0" "$@"', *argv]
    proc = subprocess.run(
        cmd, cwd=work.dir, env=ENV, input=stdin, capture_output=True, check=False
    )
    shown = [("logicodex" if a == str(BIN) else a) for a in argv]
    if shell_wrap:
        shown = ["sh", "-c", shell_wrap + ' exec "$0" "$@"', *shown]
    out, err = work.norm(proc.stdout), work.norm(proc.stderr)
    rec = {
        "command": shown,
        "exit_code": proc.returncode,
        "stderr_sha256": sha(err),
        "stdout_sha256": sha(out),
    }
    if label:
        rec["stdout_text"] = out.decode("utf-8", "replace") if len(out) <= 64 else None
        rec["stderr_text"] = err.decode("utf-8", "replace") if len(err) <= 64 else None
    return rec, out, err


def compile_exe(work, source, extra=()):
    (work.dir / "main.ldx").write_text(source)
    rec, out, err = run(work, [str(BIN), "compile", *extra, "main.ldx"], None)
    if rec["exit_code"] != 0:
        raise SystemExit(f"fixture failed to compile:\n{err.decode()}\n{source}")
    return rec


def native(work, source, stdin=b"", shell_wrap=None, extra=GRANT_ALL):
    """Compile `source` (granting storage) and run it; return the run record."""
    compile_exe(work, source, extra)
    rec, out, err = run(work, ["./main"], True, stdin, shell_wrap)
    return rec, out, err


def scenario(expect_ok, **fields):
    return {"passed": bool(expect_ok), **fields}


def nm_undefined(work, source, extra=()):
    (work.dir / "main.ldx").write_text(source)
    rec, _, err = run(
        work, [str(BIN), "compile", *extra, "--object-only", "-o", "main.o", "main.ldx"], None
    )
    if rec["exit_code"] != 0:
        raise SystemExit(f"object build failed:\n{err.decode()}")
    nm = subprocess.run(["nm", "-u", "main.o"], cwd=work.dir, capture_output=True, check=True)
    symbols = sorted(l.split()[-1] for l in nm.stdout.decode().splitlines() if l.split())
    return rec, symbols


# --- scenarios --------------------------------------------------------------


def io_success():
    cases = {}
    w = Work()
    try:
        body = (
            '    let a: I64 = code(stdout_write("out"));\n'
            '    let b: I64 = code(stderr_write("error"));\n    return a * 10 + b;'
        )
        rec, out, err = native(w, program(body), extra=())
        cases["stdout_write_stderr_write_no_grant"] = scenario(
            rec["exit_code"] == 35 and out == b"out" and err == b"error",
            observed=rec, expect="exit 35 (3 and 5 bytes), stdout 'out', stderr 'error'",
        )
        body = (
            '    let w: I64 = code(file_write_text("data/a.txt", "hello"));\n'
            '    let buf: STR[16] = "";\n'
            '    let r: I64 = code(file_read_text("data/a.txt", buf));\n'
            "    if w != 5 begin return 90; end\n    if r != 5 begin return 91; end\n"
            "    if text_len(buf) != 5 begin return 92; end\n"
            "    let _x: I64 = code(stdout_write(buf));\n    return 0;"
        )
        (w.dir / "data").mkdir()
        rec, out, _ = native(w, program(body))
        disk = (w.dir / "data" / "a.txt").read_bytes()
        cases["file_write_text_then_file_read_text"] = scenario(
            rec["exit_code"] == 0 and out == b"hello" and disk == b"hello",
            observed=rec, expect="exit 0, stdout and file content 'hello'",
        )
        body = (
            '    if file_exists("data/here.txt") begin\n'
            '        if file_exists("data/gone.txt") begin return 2; end\n'
            "        return 0;\n    end\n    return 1;"
        )
        (w.dir / "data" / "here.txt").write_bytes(b"x")
        rec, _, _ = native(w, program(body))
        cases["file_exists_true_and_false"] = scenario(
            rec["exit_code"] == 0, observed=rec, expect="exit 0 (present true, absent false)"
        )
        body = (
            '    let buf: STR[8] = "";\n'
            "    let a: I64 = code(stdin_read_line(buf));\n"
            "    let _p: I64 = code(stdout_write(buf));\n"
            "    let b: I64 = code(stdin_read_line(buf));\n"
            "    let _q: I64 = code(stdout_write(buf));\n    return a * 10 + b;"
        )
        rec, out, _ = native(w, program(body), stdin=b"abc\ndefg\n")
        cases["stdin_read_line_two_lines"] = scenario(
            rec["exit_code"] == 34 and out == b"abcdefg",
            observed=rec, expect="exit 34 (3 and 4 bytes, newline stripped), stdout 'abcdefg'",
        )
    finally:
        w.close()
    return cases


def io_errors():
    """Each IoError tag the intrinsics can produce, observed natively."""
    cases = {}
    w = Work()
    try:
        data = w.dir / "data"
        data.mkdir()
        (data / "dir").mkdir()
        (data / "big.txt").write_bytes(b"123456789")
        (data / "bad.bin").write_bytes(b"\xff")

        def read_code(path, cap=8):
            body = (
                f'    let buf: STR[{cap}] = "seed";\n'
                f'    let r: I64 = code(file_read_text("{path}", buf));\n'
                "    if r >= 100 begin if text_len(buf) != 0 begin return 90; end end\n"
                "    return r;"
            )
            return native(w, program(body))[0]

        def expect(tag, rec, how):
            return scenario(
                rec["exit_code"] == tag, observed=rec,
                expect=f"exit {tag} = IoError::{ERR_NAMES[tag]} ({how}); buffer empty on error",
            )

        cases["NotFound_read_missing_file"] = expect(100, read_code("data/absent.txt"), "missing file")
        body = 'return code(file_write_text("data/nodir/x.txt", "x"));'
        cases["NotFound_write_missing_directory"] = expect(
            100, native(w, program("    " + body))[0], "missing directory"
        )
        if os.geteuid() == 0:
            skip = "running as root bypasses permissions"
            cases["PermissionDenied_read_write_create"] = {"passed": True, "skipped": skip}
            cases["PermissionDenied_create_in_read_only_dir"] = {"passed": True, "skipped": skip}
        else:
            locked = data / "locked"
            locked.mkdir()
            secret = locked / "secret.txt"
            secret.write_bytes(b"x")
            os.chmod(secret, 0)
            os.chmod(locked, 0o500)
            cases["PermissionDenied_read_write_create"] = expect(
                101, read_code("data/locked/secret.txt"), "mode 000 file"
            )
            body = '    return code(file_write_text("data/locked/new.txt", "x"));'
            cases["PermissionDenied_create_in_read_only_dir"] = expect(
                101, native(w, program(body))[0], "read-only directory"
            )
        cases["TooLarge_read_n_plus_one"] = expect(102, read_code("data/big.txt", 8), "9 bytes into STR[8]")
        cases["InvalidUtf8_read"] = expect(103, read_code("data/bad.bin"), "byte 0xFF")
        body = '    let buf: STR[8] = "seed";\n    return code(stdin_read_line(buf));'
        rec = native(w, program(body), stdin=b"")[0]
        cases["EndOfInput_stdin_empty"] = expect(104, rec, "empty stdin")
        body = '    return code(stdout_write("x"));'
        rec = native(w, program(body), shell_wrap=">&-", extra=())[0]
        cases["Other_write_to_closed_stdout"] = expect(106, rec, "EBADF on closed fd 1")
        rec = read_code("data/dir")
        cases["Other_read_directory"] = expect(106, rec, "EISDIR")
        cases["Interrupted"] = {
            "passed": True,
            "note": "EINTR cannot be raised deterministically from a native run; "
            "the Interrupted result is observed by the eintr_and_short_write unit scenario",
        }
    finally:
        w.close()
    return cases


def target_rejection():
    snippets = {
        "file_read_text": 'let buf: STR[8] = "";\n    let r: Result<I64, IoError> = file_read_text("p", buf);',
        "file_write_text": 'let r: Result<I64, IoError> = file_write_text("p", "t");',
        "file_exists": 'let r: Bool = file_exists("p");',
        "stdin_read_line": 'let buf: STR[8] = "";\n    let r: Result<I64, IoError> = stdin_read_line(buf);',
        "stdout_write": 'let r: Result<I64, IoError> = stdout_write("t");',
        "stderr_write": 'let r: Result<I64, IoError> = stderr_write("t");',
    }
    cases = {}
    w = Work()
    try:
        for name, snippet in snippets.items():
            (w.dir / "main.ldx").write_text(
                f"function main() -> I64 begin\n    {snippet}\n    return 0;\nend\n"
            )
            for target in ("freestanding", "wasm"):
                rec, _, err = run(
                    w,
                    [str(BIN), "compile", "--target", target, *GRANT_ALL, "--object-only",
                     "-o", "main.o", "main.ldx"],
                    None,
                )
                rec["stderr_names_IoUnavailableOnTarget"] = b"IoUnavailableOnTarget" in err
                cases[f"{name}_{target}"] = scenario(
                    rec["exit_code"] != 0 and rec["stderr_names_IoUnavailableOnTarget"],
                    observed=rec,
                    expect="non-zero exit, IoUnavailableOnTarget (target first, even when granted)",
                )
    finally:
        w.close()
    return cases


def grants():
    read = ('function main() -> I64 begin\n    let buf: STR[8] = "";\n'
            '    let r: Result<I64, IoError> = file_read_text("p", buf);\n    return 0;\nend\n')
    exists = 'function main() -> I64 begin\n    let r: Bool = file_exists("p");\n    return 0;\nend\n'
    write = ('function main() -> I64 begin\n'
             '    let r: Result<I64, IoError> = file_write_text("p", "t");\n    return 0;\nend\n')
    matrix = [
        ("file_read_text", read, "storage.read", "storage_read", "storage.write"),
        ("file_exists", exists, "storage.read", "storage_read", "storage.write"),
        ("file_write_text", write, "storage.write", "storage_write", "storage.read"),
    ]
    cases = {}
    w = Work()
    try:
        def go(source, command, extra, manifest):
            (w.dir / "main.ldx").write_text(source)
            manifest_path = w.dir / "logicodex.toml"
            manifest_path.unlink(missing_ok=True)
            if manifest:
                manifest_path.write_text(manifest)
            argv = [str(BIN), command, *extra]
            if command == "compile":
                argv += ["--object-only", "-o", "main.o"]
            rec, _, err = run(w, argv + ["main.ldx"], None)
            rec["manifest"] = manifest
            rec["stderr_names_IoCapabilityDenied"] = b"IoCapabilityDenied" in err
            return rec

        for name, source, grant, key, other in matrix:
            for command in ("check", "compile"):
                denied = go(source, command, [], None)
                flag = go(source, command, ["--grant", grant], None)
                manifest = go(source, command, [], f"[capabilities]\n{key} = true\n")
                wrong = go(source, command, ["--grant", other], None)
                cases[f"{name}_{command}"] = {
                    "passed": denied["exit_code"] != 0 and denied["stderr_names_IoCapabilityDenied"]
                    and flag["exit_code"] == 0 and manifest["exit_code"] == 0
                    and wrong["exit_code"] != 0 and wrong["stderr_names_IoCapabilityDenied"],
                    "expect": "denied by default; granted by --grant and by manifest; "
                    "the other storage grant does not cover it",
                    "denied_default": denied, "granted_flag": flag,
                    "granted_manifest": manifest, "wrong_grant": wrong,
                }
        console = ('function main() -> I64 begin\n    let b: Result<I64, IoError> = stdout_write("o");\n'
                   "    return 0;\nend\n")
        rec = go(console, "check", [], None)
        cases["console_granted_by_default_on_hosted_linux"] = scenario(
            rec["exit_code"] == 0, observed=rec, expect="check passes with no grant"
        )
        rec = go(PLAIN, "check", ["--grant", "unknown.cap"], None)
        cases["unknown_grant_rejected"] = scenario(
            rec["exit_code"] != 0, observed=rec, expect="non-zero exit"
        )
        # A17-2.2: grants are compile-time only; the compiled program has no grant check.
        rec = go(write, "compile", ["--grant", "storage.write"], None)
        helptext = subprocess.run(
            [str(BIN), "--help"], capture_output=True, env=ENV, check=True
        ).stdout.decode()
        section = helptext.split("Commands:")[1].split("Options:")[0]
        commands = sorted(l.split()[0] for l in section.splitlines() if l.strip())
        cases["grants_apply_to_check_and_compile_only"] = scenario(
            rec["exit_code"] == 0 and "run" not in commands,
            observed=rec, commands=commands,
            expect="compile accepts --grant; there is no `run` subcommand",
        )
    finally:
        w.close()
    return cases


def invalid_utf8_and_capacity():
    cases = {}
    w = Work()
    try:
        data = w.dir / "data"
        data.mkdir()

        def read_case(cap, content):
            (data / "f.bin").write_bytes(content)
            body = (
                f'    let buf: STR[{cap}] = "";\n'
                '    let r: I64 = code(file_read_text("data/f.bin", buf));\n'
                "    let _x: I64 = code(stdout_write(buf));\n    return r;"
            )
            rec, out, _ = native(w, program(body))
            return rec, out

        valid = "aé€\U0001f600".encode()
        rec, out = read_case(16, valid)
        cases["utf8_valid_2_3_4_byte_scalars"] = scenario(
            rec["exit_code"] == len(valid) and out == valid, observed=rec,
            expect=f"exit {len(valid)} (Ok), buffer holds the bytes",
        )
        invalid = {
            "ff_never_valid": b"\xff", "c0_80_overlong_nul": b"\xc0\x80",
            "c1_bf_overlong": b"\xc1\xbf", "e0_80_80_overlong_3": b"\xe0\x80\x80",
            "ed_a0_80_surrogate": b"\xed\xa0\x80", "f4_90_80_80_above_max": b"\xf4\x90\x80\x80",
            "f0_80_80_80_overlong_4": b"\xf0\x80\x80\x80", "e2_82_truncated": b"\xe2\x82",
            "80_lone_continuation": b"\x80",
        }
        for name, content in invalid.items():
            rec, out = read_case(16, content)
            cases[f"utf8_invalid_{name}"] = scenario(
                rec["exit_code"] == 103 and out == b"", observed=rec,
                expect="exit 103 = InvalidUtf8, buffer empty",
            )
        rec, out = read_case(2, b"\xff\xff\xff\xff")
        cases["precedence_too_large_over_invalid_utf8"] = scenario(
            rec["exit_code"] == 102 and out == b"", observed=rec,
            expect="exit 102 = TooLarge when both apply",
        )
        rec, out = read_case(2, b"\xff\xff")
        cases["exactly_n_invalid_is_invalid_utf8"] = scenario(
            rec["exit_code"] == 103 and out == b"", observed=rec,
            expect="exit 103 (only the UTF-8 check applies at exactly N)",
        )
        rec, out = read_case(8, b"12345678")
        cases["file_capacity_N_ok"] = scenario(
            rec["exit_code"] == 8 and out == b"12345678", observed=rec,
            expect="N=8: exit 8 = Ok(8), full content",
        )
        rec, out = read_case(8, b"123456789")
        cases["file_capacity_N_plus_1_too_large"] = scenario(
            rec["exit_code"] == 102 and out == b"", observed=rec,
            expect="N+1: exit 102 = TooLarge, buffer empty (no partial content)",
        )

        def stdin_case(cap, stdin):
            body = (
                f'    let buf: STR[{cap}] = "";\n    let log: STR[128] = "";\n'
                + (
                    "    let r: I64 = code(stdin_read_line(buf));\n"
                    "    text_append_i64(log, r);\n    text_append(log, \":\");\n"
                    "    text_append(log, buf);\n    text_append(log, \"|\");\n"
                ) * 3
                + "    let w: I64 = code(stdout_write(log));\n    return w;"
            )
            rec, out, _ = native(w, program(body), stdin=stdin)
            return rec, out

        rec, out = stdin_case(4, b"abcd\nz\n")
        cases["stdin_capacity_N_ok"] = scenario(
            out == b"4:abcd|1:z|104:|", observed=rec, expect="log 4:abcd|1:z|104:|"
        )
        rec, out = stdin_case(4, b"abcdef\nxy\n")
        cases["stdin_capacity_N_plus_1_too_large"] = scenario(
            out == b"102:|1:f|2:xy|", observed=rec,
            expect="log 102:|1:f|2:xy| (TooLarge; later input left unread)",
        )
        rec, out = stdin_case(8, b"\xff\xfe\nok\n")
        cases["stdin_invalid_utf8"] = scenario(
            out == b"103:|2:ok|104:|", observed=rec, expect="log 103:|2:ok|104:| (later lines intact)"
        )
    finally:
        w.close()
    return cases


def fd_cleanup():
    """Every success and error path closes its descriptor.

    300 rounds of each path run under a descriptor limit of 32, then the program
    probes /proc/self/fd/3..15 with file_exists: after a clean run none exists.
    The probe is shown to work by finding the open fd 0 first.
    """
    cases = {}
    w = Work()
    try:
        data = w.dir / "data"
        data.mkdir()
        (data / "ok.txt").write_bytes(b"ok")
        (data / "big.txt").write_bytes(b"123456789")
        (data / "bad.bin").write_bytes(b"\xff")
        probes = "".join(
            f'    if file_exists("/proc/self/fd/{n}") begin return {100 + n}; end\n' for n in range(3, 16)
        )
        body = (
            '    if !file_exists("/proc/self/fd/0") begin return 97; end\n'
            '    let buf: STR[4] = "";\n    let i: I64 = 0;\n    while i < 300 begin\n'
            '        if code(file_read_text("data/ok.txt", buf)) != 2 begin return 91; end\n'
            '        if code(file_read_text("data/big.txt", buf)) != 102 begin return 92; end\n'
            '        if code(file_read_text("data/bad.bin", buf)) != 103 begin return 93; end\n'
            '        if code(file_read_text("data/absent.txt", buf)) != 100 begin return 94; end\n'
            '        if code(file_write_text("data/out.txt", "w")) != 1 begin return 95; end\n'
            '        if !file_exists("data/ok.txt") begin return 96; end\n'
            "        i = i + 1;\n    end\n" + probes + "    return 0;"
        )
        rec, _, _ = native(w, program(body), shell_wrap="ulimit -n 32;")
        cases["300_rounds_of_every_path_leave_no_open_descriptor"] = scenario(
            rec["exit_code"] == 0, observed=rec,
            expect="exit 0 under ulimit -n 32: ok, TooLarge, InvalidUtf8, NotFound, write and probe "
            "release their fd; /proc/self/fd/3..15 absent afterwards; probe control (fd 0 present) holds",
        )
    finally:
        w.close()
    return cases


def object_symbols():
    cases = {}
    w = Work()
    try:
        rec, free = nm_undefined(w, PLAIN, ["--target", "freestanding"])
        cases["freestanding_nm_undefined_is_empty"] = scenario(
            free == [], observed=rec, undefined_symbols=free, expect="empty `nm -u`"
        )
        rec_p, plain = nm_undefined(w, PLAIN)
        rec_i, io = nm_undefined(w, ALL_INTRINSICS, GRANT_ALL)
        cases["hosted_undefined_symbols_unchanged_by_io"] = scenario(
            io == plain, baseline_command=rec_p["command"], io_command=rec_i["command"],
            baseline_undefined_symbols=plain, io_undefined_symbols=io,
            expect="`nm -u` of an object using all six intrinsics equals the I/O-free baseline",
        )
        forbidden = ["malloc", "free", "memcpy", "memset", "read", "write", "open", "close"]
        cases["hosted_io_object_has_no_libc_io_or_allocator_symbol"] = scenario(
            not [s for s in io if s in forbidden], undefined_symbols=io, forbidden=forbidden,
            expect="none of the forbidden symbols is undefined",
        )
    finally:
        w.close()
    return cases


def cargo_tests(args):
    proc = subprocess.run(
        ["cargo", "test", "--locked", *args, "--", "--test-threads=4"],
        cwd=REPO, env=ENV, capture_output=True, check=False,
    )
    text = proc.stdout.decode()
    results = dict(re.findall(r"^test (\S+) \.\.\. (\w+)", text, re.M))
    return proc.returncode, dict(sorted(results.items())), text


def eintr_and_short_write():
    results = {}
    ok = True
    for name in UNIT_TESTS:
        rc, res, _ = cargo_tests(["--lib", name])
        hit = {k: v for k, v in res.items() if k.endswith(name)}
        results.update(hit)
        ok = ok and rc == 0 and len(hit) == 1 and all(v == "ok" for v in hit.values())
    return scenario(
        ok, command="cargo test --locked --lib <name>", unit_tests=dict(sorted(results.items())),
        expect="EINTR retried at most 8 times then Interrupted; short writes continued; "
        "zero progress -> Other; progress not counted against the EINTR bound; errno mapping",
    )


def cli_suite():
    rc, results, _ = cargo_tests(["--test", "std_io_stage_b"])
    passed = sum(1 for v in results.values() if v == "ok")
    return scenario(
        rc == 0 and results and passed == len(results),
        command="cargo test --locked --test std_io_stage_b",
        test_count=len(results), passed=passed, tests=results,
    )


def collect():
    build = subprocess.run(
        ["cargo", "build", "--locked", "--bin", "logicodex"], cwd=REPO, capture_output=True
    )
    if build.returncode != 0:
        raise SystemExit(build.stderr.decode())
    scenarios = {
        "io_success": io_success(),
        "io_errors": io_errors(),
        "target_rejection": target_rejection(),
        "capability_denied_and_granted": grants(),
        "invalid_utf8_and_capacity_n_n_plus_1": invalid_utf8_and_capacity(),
        "fd_cleanup": fd_cleanup(),
        "object_symbols": object_symbols(),
        "eintr_and_short_write": {"unit_tests": eintr_and_short_write()},
        "std_io_stage_b_suite": {"cargo_test": cli_suite()},
    }
    flat = [c["passed"] for group in scenarios.values() for c in group.values()]
    return {
        "schema_version": 1,
        "amendment": "A17-2.3",
        "scenarios": scenarios,
        "summary": {"scenario_count": len(flat), "failed": flat.count(False), "all_passed": all(flat)},
        "claims": {"mem_b_closed": False, "stage_b_closed": False, "runtime_sandbox": False},
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--output", type=Path, default=HERE / "evidence.json")
    ap.add_argument("--check", action="store_true")
    args = ap.parse_args()
    if sys.platform != "linux" or os.uname().machine != "x86_64":
        raise SystemExit("hosted Linux x86_64 required")
    text = json.dumps(collect(), indent=2, sort_keys=True) + "\n"
    if args.check:
        same = (HERE / "evidence.json").read_text() == text
        print("evidence.json " + ("matches" if same else "DIFFERS from") + " this run")
        return 0 if same else 1
    args.output.write_text(text)
    data = json.loads(text)
    print(json.dumps(data["summary"], sort_keys=True))
    return 0 if data["summary"]["all_passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
