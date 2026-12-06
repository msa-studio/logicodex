#!/usr/bin/env python3
"""
Verify Logicodex stdlib Stage 0 contract sidecars.

This is a dev/CI validation tool only.
It does not participate in normal compile, HIR, codegen, semantic analysis,
runtime profile selection, or capability enforcement.

When --run-cases is enabled, this tool generates temporary Logicodex programs
from [[cases]], compiles them with the Logicodex compiler, runs the produced
binary, and compares bounded stdout against the case's single expect_* key:
expect_i64 (stdout token), expect_bool (stdout token 1/0 from a generated
`if <expr>` program) or expect_text (exact stdout bytes of a STR[N] result).
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path
from typing import Any


REPO_ROOT = Path(__file__).resolve().parents[1]
STDLIB_ROOT = REPO_ROOT / "lib"

EXPECTED_TOP_LEVEL = {
    "contract",
    "module",
    "validation",
    "limits",
    "exports",
    "constraints",
    "capabilities",
    "cases",
}

EXPECTED_TABLE_KEYS = {
    "contract": {"version"},
    "module": {"name", "layer", "stage", "profile", "pure", "extern"},
    "validation": {"metadata", "static", "compile", "run", "stress"},
    "limits": {
        "compile_timeout_ms",
        "run_timeout_ms",
        "stdout_limit_bytes",
        "max_cases",
    },
    "exports": {"functions"},
    "constraints": {"allowed_imports", "forbidden_imports", "forbidden_features"},
    "capabilities": {"requires"},
}

EXPECT_KEYS = ("expect_i64", "expect_bool", "expect_text")

# Per-kind case schema (A26b2-1 Q26B2-13): (required keys, optional keys).
CASE_KEY_SCHEMA = {
    "expect_i64": ({"name", "expr", "expect_i64"}, set()),
    "expect_bool": ({"name", "expr", "expect_bool"}, {"body"}),
    "expect_text": ({"name", "body", "text_capacity", "expect_text"}, set()),
}

TEXT_CAPACITY_MAX = 4096

# core.text Stage 2 intrinsics (TX-9/TX-10). They are not exported functions,
# so core.text case bodies may call them instead of `core.text.<fn>`.
CORE_TEXT_INTRINSICS = (
    "text_len",
    "text_scalar_count",
    "text_eq",
    "text_byte_at",
    "text_append",
    "text_copy",
    "text_clear",
    "text_slice",
    "text_push_byte",
    "text_append_i64",
)

OFFICIAL_LAYERS = {"core", "std", "framework"}

CORE_FORBIDDEN_FEATURES = {"extern", "malloc", "free", "file", "network", "syscall"}

# ContractVerified Stage 0 modules. Older lib/core/*.ldx files that are not
# listed here remain LegacyUnverified and are intentionally not treated as
# Stage 0 contract failures.
STAGE0_CORE_MODULES = {
    "assert",
    "bits",
    "bool",
    "compare",
    "math",
    "range",
}


class ContractError(Exception):
    pass


def strip_line_comments(source: str) -> str:
    return "\n".join(line.split("//", 1)[0] for line in source.splitlines())


def load_toml(path: Path) -> dict[str, Any]:
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as exc:
        raise ContractError(f"{path}: invalid TOML: {exc}") from exc


def require_table(data: dict[str, Any], table: str) -> dict[str, Any]:
    value = data.get(table)
    if not isinstance(value, dict):
        raise ContractError(f"missing or invalid [{table}] table")
    return value


def assert_exact_keys(
    label: str, actual: set[str], expected: set[str], optional: set[str] | None = None
) -> None:
    optional = optional or set()
    extra = sorted(actual - expected - optional)
    missing = sorted(expected - actual)
    if extra:
        raise ContractError(f"{label}: unknown keys: {extra}")
    if missing:
        raise ContractError(f"{label}: missing keys: {missing}")


def public_functions(source: str) -> set[str]:
    clean = strip_line_comments(source)
    return set(re.findall(r"\bpublic\s+function\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(", clean))


def imported_modules(source: str) -> list[str]:
    clean = strip_line_comments(source)
    return re.findall(r"\bimport\s+([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*)\s*;", clean)


def contains_forbidden_feature(source: str, feature: str) -> bool:
    clean = strip_line_comments(source)
    pattern = rf"\b{re.escape(feature)}\b"
    return re.search(pattern, clean) is not None


def contract_to_source_path(contract_path: Path, module_name: str) -> Path:
    module_leaf = module_name.split(".")[-1]
    return contract_path.with_name(f"{module_leaf}.ldx")


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def emit_contract_hashes(contract_path: Path, data: dict[str, Any]) -> None:
    module_name = data["module"]["name"]
    source_path = contract_to_source_path(contract_path, module_name)

    print(f"HASH {contract_path.relative_to(REPO_ROOT)}")
    print(f"  module: {module_name}")
    print(f"  contract_sha256: {sha256_file(contract_path)}")
    print(f"  source: {source_path.relative_to(REPO_ROOT)}")
    print(f"  source_sha256: {sha256_file(source_path)}")


def logicodex_command(binary: Path | None) -> list[str]:
    if binary is not None:
        return [str(binary)]

    debug_bin = REPO_ROOT / "target" / "debug" / "logicodex"
    release_bin = REPO_ROOT / "target" / "release" / "logicodex"

    if debug_bin.exists():
        return [str(debug_bin)]
    if release_bin.exists():
        return [str(release_bin)]

    return ["cargo", "run", "--quiet", "--"]


def modules_referenced(module_name: str, *texts: str) -> list[str]:
    modules = {module_name}
    for text in texts:
        # Same code-only view as reference validation: comments and string
        # contents must not add generated imports.
        for match in re.findall(r"\b(?:core|std|framework)\.[A-Za-z_][A-Za-z0-9_]*(?=\.)", code_only(text)):
            modules.add(match)
    return sorted(modules)


def case_kind(label: str, case: dict[str, Any]) -> str:
    present = [key for key in EXPECT_KEYS if key in case]
    if len(present) != 1:
        raise ContractError(f"{label}: exactly one of expect_i64/expect_bool/expect_text required")
    return present[0]


def code_only(text: str) -> str:
    """Drop `#`/`//` line comments and string contents (lexer rules: no escapes).

    String literals keep their quotes but lose their contents, so neither
    comments nor strings can supply a module or intrinsic reference.
    """
    out: list[str] = []
    i = 0
    while i < len(text):
        ch = text[i]
        if ch == "#" or text.startswith("//", i):
            while i < len(text) and text[i] != "\n":
                i += 1
        elif ch == '"':
            out.append('""')
            i += 1
            while i < len(text) and text[i] not in '"\n':
                i += 1
            i += 1
        else:
            out.append(ch)
            i += 1
    # Normalise `a . b` so whitespace cannot hide a qualified name.
    return re.sub(r"\s*\.\s*", ".", "".join(out))


def references_module(text: str, module_name: str) -> bool:
    pattern = rf"(?<![\w.]){re.escape(module_name)}\."
    return re.search(pattern, code_only(text)) is not None


def calls_core_text_intrinsic(text: str) -> bool:
    """True only for a direct, unqualified intrinsic call in code."""
    names = "|".join(CORE_TEXT_INTRINSICS)
    return re.search(rf"(?<![\w.])(?:{names})\s*\(", code_only(text)) is not None


def indent_body(body: str) -> str:
    return "\n".join(f"    {line}" if line.strip() else line for line in body.splitlines())


def generated_case_program(module_name: str, case: dict[str, Any]) -> str:
    kind = case_kind("case", case)
    texts = [case.get("expr", ""), case.get("body", "")]
    imports = "\n".join(f"import {name};" for name in modules_referenced(module_name, *texts))

    if kind == "expect_i64":
        return f"{imports}\nPAPAR {case['expr']};\n"

    if kind == "expect_bool":
        body = f"{indent_body(case['body'])}\n" if "body" in case else ""
        return (
            f"{imports}\n"
            "function probe() -> I64 begin\n"
            "    let n: I64 = 0;\n"
            f"{body}"
            f"    if {case['expr']} begin\n"
            "        n = 1;\n"
            "    end\n"
            "    return n;\n"
            "end\n"
            "PAPAR probe();\n"
        )

    return (
        f"{imports}\n"
        "function probe() -> I64 begin\n"
        f"    let out: STR[{case['text_capacity']}] = \"\";\n"
        f"{indent_body(case['body'])}\n"
        "    PAPAR out;\n"
        "    return 0;\n"
        "end\n"
        "PAPAR probe();\n"
    )


def check_case_stdout(case_name: str, case: dict[str, Any], stdout: bytes, program: str) -> str:
    """Compare stdout with the case oracle; return a display form of the expectation."""
    if "expect_text" in case:
        expected_bytes = case["expect_text"].encode("utf-8") + b"\n0\n"
        try:
            stdout.decode("utf-8", errors="strict")
        except UnicodeDecodeError as exc:
            raise ContractError(f"{case_name!r}: stdout is not valid UTF-8: {exc}") from exc
        if stdout != expected_bytes:
            raise ContractError(
                f"{case_name!r}: stdout oracle mismatch\n"
                f"expected bytes: {expected_bytes!r}\n"
                f"actual bytes:   {stdout!r}\n"
                f"program:\n{program}"
            )
        return repr(case["expect_text"])

    if "expect_bool" in case:
        expected = "1" if case["expect_bool"] else "0"
    else:
        expected = str(case["expect_i64"])
    got = stdout.decode("utf-8", errors="replace").split()
    if got != [expected]:
        raise ContractError(
            f"{case_name!r}: stdout oracle mismatch for {case.get('expr', case.get('body'))}\n"
            f"expected tokens: {[expected]}\n"
            f"actual tokens:   {got}\n"
            f"program:\n{program}"
        )
    return expected if "expect_bool" not in case else str(case["expect_bool"]).lower()


def run_contract_case(
    *,
    contract_path: Path,
    module_name: str,
    case: dict[str, Any],
    limits: dict[str, Any],
    command: list[str],
) -> None:
    compile_timeout = max(float(limits["compile_timeout_ms"]) / 1000.0, 0.1)
    run_timeout = max(float(limits["run_timeout_ms"]) / 1000.0, 0.1)
    stdout_limit = int(limits["stdout_limit_bytes"])

    case_name = case["name"]

    env = os.environ.copy()
    env["LOGICODEX_STD"] = str(STDLIB_ROOT)

    with tempfile.TemporaryDirectory(prefix="ldx_std_contract_") as tmp:
        tmpdir = Path(tmp)
        main_path = tmpdir / "main.ldx"
        program = generated_case_program(module_name, case)
        main_path.write_text(program, encoding="utf-8")

        compile_cmd = command + ["compile", "--emit-ir", str(main_path)]
        try:
            compile_out = subprocess.run(
                compile_cmd,
                cwd=REPO_ROOT,
                env=env,
                capture_output=True,
                text=True,
                timeout=compile_timeout,
            )
        except subprocess.TimeoutExpired as exc:
            raise ContractError(f"{case_name!r}: compile timeout after {compile_timeout:.2f}s") from exc

        if compile_out.returncode != 0:
            raise ContractError(
                f"{case_name!r}: compile failed\n"
                f"command: {' '.join(compile_cmd)}\n"
                f"stdout:\n{compile_out.stdout}\n"
                f"stderr:\n{compile_out.stderr}"
            )

        exe_path = main_path.with_suffix("")
        try:
            run_out = subprocess.run(
                [str(exe_path)],
                cwd=tmpdir,
                capture_output=True,
                timeout=run_timeout,
            )
        except subprocess.TimeoutExpired as exc:
            raise ContractError(f"{case_name!r}: run timeout after {run_timeout:.2f}s") from exc

        # Follow the existing stdlib e2e tests: stdout is the behavioural oracle.
        # Some current compiled Logicodex programs may return a non-zero process
        # status even when PAPAR emits the correct value, so do not make exit
        # status the authority for Stage 0 contract cases.
        stdout = run_out.stdout
        if len(stdout) > stdout_limit:
            raise ContractError(
                f"{case_name!r}: stdout size {len(stdout)} exceeds limit {stdout_limit}"
            )

        shown = check_case_stdout(case_name, case, stdout, program)

    print(f"  OK case: {case_name} -> {shown}")


def run_contract_cases(path: Path, data: dict[str, Any], command: list[str]) -> None:
    module_name = data["module"]["name"]
    limits = data["limits"]
    cases = data["cases"]

    print(f"  running cases with: {' '.join(command)}")
    for case in cases:
        run_contract_case(
            contract_path=path,
            module_name=module_name,
            case=case,
            limits=limits,
            command=command,
        )


def stage0_core_sources() -> list[Path]:
    return sorted((STDLIB_ROOT / "core").glob("*.ldx"))


def stage0_core_contracts() -> list[Path]:
    return sorted((STDLIB_ROOT / "core").glob("*.std.toml"))


def validate_stage0_pairing() -> None:
    source_names = {path.stem for path in stage0_core_sources()}
    contract_names = {path.name.removesuffix(".std.toml") for path in stage0_core_contracts()}

    missing_stage0_source = sorted(STAGE0_CORE_MODULES - source_names)
    missing_stage0_contract = sorted(STAGE0_CORE_MODULES - contract_names)
    missing_source_for_contract = sorted(contract_names - source_names)

    if missing_stage0_source:
        raise ContractError(f"Stage 0 module missing source file: {missing_stage0_source}")
    if missing_stage0_contract:
        raise ContractError(f"Stage 0 module missing contract sidecar: {missing_stage0_contract}")
    if missing_source_for_contract:
        raise ContractError(f"contract sidecar missing source file: {missing_source_for_contract}")


def validate_case_values(label: str, case: dict[str, Any], module_name: str) -> None:
    kind = case_kind(label, case)

    if not isinstance(case["name"], str) or not case["name"]:
        raise ContractError("case.name must be non-empty string")

    if "expr" in case:
        expr = case["expr"]
        # core.text intrinsics are not exports, so a core.text bool case may
        # test one directly instead of `core.text.<fn>`.
        intrinsic_expr = (
            kind == "expect_bool"
            and module_name == "core.text"
            and isinstance(expr, str)
            and re.match(r"(?:%s)\s*\(" % "|".join(CORE_TEXT_INTRINSICS), expr) is not None
        )
        if not isinstance(expr, str) or not (expr.startswith(f"{module_name}.") or intrinsic_expr):
            raise ContractError(f"case.expr must start with {module_name}.")

    if "body" in case:
        body = case["body"]
        if not isinstance(body, str) or not body.strip():
            raise ContractError(f"{label}: body must be a non-empty string")
        if not references_module(body, module_name) and not (
            module_name == "core.text" and calls_core_text_intrinsic(body)
        ):
            raise ContractError(f"{label}: body must reference {module_name}.")

    if kind == "expect_i64":
        value = case["expect_i64"]
        if isinstance(value, bool) or not isinstance(value, int):
            raise ContractError("case.expect_i64 must be integer")
    elif kind == "expect_bool":
        if not isinstance(case["expect_bool"], bool):
            raise ContractError(f"{label}: expect_bool must be a bool")
    else:
        capacity = case["text_capacity"]
        if isinstance(capacity, bool) or not isinstance(capacity, int):
            raise ContractError(f"{label}: text_capacity must be an integer")
        if not 1 <= capacity <= TEXT_CAPACITY_MAX:
            raise ContractError(f"{label}: text_capacity must be in 1..={TEXT_CAPACITY_MAX}")
        text = case["expect_text"]
        if not isinstance(text, str):
            raise ContractError(f"{label}: expect_text must be a string")
        if any(ch in text for ch in ("\n", "\r", "\0")):
            raise ContractError(f"{label}: expect_text must not contain newline, carriage return or NUL")
        if len(text.encode("utf-8")) > capacity:
            raise ContractError(f"{label}: expect_text exceeds text_capacity {capacity} bytes")


def emit_case_programs(data: dict[str, Any], out_dir: Path) -> None:
    """Write the generated program of every case to `out_dir` (output only)."""
    module_name = data["module"]["name"]
    out_dir.mkdir(parents=True, exist_ok=True)
    for index, case in enumerate(data["cases"]):
        target = out_dir / f"{module_name.replace('.', '_')}__{index:03d}.ldx"
        target.write_text(generated_case_program(module_name, case), encoding="utf-8")
    print(f"  emitted programs: {len(data['cases'])}")


def validate_contract(
    path: Path,
    *,
    run_cases: bool,
    emit_hashes: bool,
    command: list[str],
    emit_programs: Path | None = None,
) -> None:
    data = load_toml(path)

    assert_exact_keys("top-level", set(data.keys()), EXPECTED_TOP_LEVEL)

    for table, expected in EXPECTED_TABLE_KEYS.items():
        actual_table = require_table(data, table)
        assert_exact_keys(f"[{table}]", set(actual_table.keys()), expected)

    cases = data.get("cases")
    if not isinstance(cases, list):
        raise ContractError("[[cases]] must exist as a list")
    if not cases:
        raise ContractError("[[cases]] must contain at least one run-case")
    for index, case in enumerate(cases):
        if not isinstance(case, dict):
            raise ContractError(f"case #{index}: must be a table")
        label = f"case #{index}"
        required, optional = CASE_KEY_SCHEMA[case_kind(label, case)]
        assert_exact_keys(label, set(case.keys()), required, optional)

    contract = data["contract"]
    module = data["module"]
    limits = data["limits"]
    exports = data["exports"]
    constraints = data["constraints"]
    capabilities = data["capabilities"]

    if contract["version"] != 0:
        raise ContractError("contract.version must be 0 for current stdlib contract schema")

    module_name = module["name"]
    layer = module["layer"]

    if layer not in OFFICIAL_LAYERS:
        raise ContractError(f"invalid module.layer: {layer!r}")

    if not isinstance(module_name, str) or not module_name.startswith(f"{layer}."):
        raise ContractError("module.name must start with '<layer>.'")

    stage = module["stage"]
    if not isinstance(stage, int) or stage < 0:
        raise ContractError("module.stage must be a non-negative integer")

    # Stage 0 completed modules are a compatibility baseline. New contract-backed
    # modules may use later stages, but these baseline modules must not drift.
    if layer == "core":
        short_name = module_name.removeprefix("core.")
        if short_name in STAGE0_CORE_MODULES and stage != 0:
            raise ContractError(f"{module_name} is a Stage 0 baseline module and must keep module.stage = 0")

    if not isinstance(exports["functions"], list) or not all(isinstance(x, str) for x in exports["functions"]):
        raise ContractError("exports.functions must be a list of strings")

    if not isinstance(capabilities["requires"], list):
        raise ContractError("capabilities.requires must be a list")

    max_cases = limits["max_cases"]
    if len(cases) > max_cases:
        raise ContractError(f"case count {len(cases)} exceeds limits.max_cases {max_cases}")

    source_path = contract_to_source_path(path, module_name)
    if not source_path.exists():
        raise ContractError(f"source module missing: {source_path}")

    source = source_path.read_text(encoding="utf-8")

    actual_exports = public_functions(source)
    declared_exports = set(exports["functions"])

    missing = sorted(actual_exports - declared_exports)
    extra = sorted(declared_exports - actual_exports)
    if missing:
        raise ContractError(f"exports missing from contract: {missing}")
    if extra:
        raise ContractError(f"exports declared but not public in source: {extra}")

    imports = imported_modules(source)
    forbidden_imports = constraints["forbidden_imports"]

    for imported in imports:
        for forbidden in forbidden_imports:
            prefix = forbidden.removesuffix(".*")
            if imported == prefix or imported.startswith(f"{prefix}."):
                raise ContractError(f"forbidden import {imported!r} matched {forbidden!r}")

    if layer == "core":
        if module["profile"] != "core":
            raise ContractError("core.* modules must have profile = \"core\"")
        if module["pure"] is not True:
            raise ContractError("core.* modules must have pure = true")
        if module["extern"] is not False:
            raise ContractError("core.* modules must have extern = false")
        if set(forbidden_imports) < {"std.*", "framework.*"}:
            raise ContractError("core.* modules must forbid std.* and framework.*")
        if capabilities["requires"] != []:
            raise ContractError("core.* contract-verified modules must require no capabilities")

    for feature in constraints["forbidden_features"]:
        if feature in CORE_FORBIDDEN_FEATURES and contains_forbidden_feature(source, feature):
            raise ContractError(f"forbidden feature token found in source: {feature}")

    for index, case in enumerate(cases):
        validate_case_values(f"case #{index}", case, module_name)

    print(f"OK {path.relative_to(REPO_ROOT)}")
    print(f"  module: {module_name}")
    print(f"  exports: {', '.join(sorted(declared_exports))}")
    print(f"  cases: {len(cases)}")

    if emit_hashes:
        emit_contract_hashes(path, data)

    if emit_programs is not None:
        emit_case_programs(data, emit_programs)

    if run_cases:
        run_contract_cases(path, data, command)


def main() -> int:
    parser = argparse.ArgumentParser(description="Verify Logicodex stdlib .std.toml contracts")
    parser.add_argument(
        "contracts",
        nargs="*",
        help="Contract files to verify. Defaults to lib/**/*.std.toml",
    )
    parser.add_argument(
        "--run-cases",
        action="store_true",
        help="Compile and run each [[cases]] expression through Logicodex and compare bounded stdout",
    )
    parser.add_argument(
        "--bin",
        type=Path,
        default=None,
        help="Path to a prebuilt logicodex binary. Defaults to target/debug, target/release, then cargo run.",
    )
    parser.add_argument(
        "--emit-hashes",
        action="store_true",
        help="Print SHA-256 hashes for each contract sidecar and paired .ldx source file",
    )
    parser.add_argument(
        "--emit-programs",
        type=Path,
        default=None,
        metavar="DIR",
        help="Write the generated program of every case to DIR (output only; validation is unchanged)",
    )
    args = parser.parse_args()

    if args.contracts:
        paths = [Path(p) for p in args.contracts]
    else:
        try:
            validate_stage0_pairing()
        except ContractError as exc:
            print(f"FAIL Stage 0 pairing: {exc}", file=sys.stderr)
            return 1
        paths = sorted(STDLIB_ROOT.glob("**/*.std.toml"))

    if not paths:
        print("No stdlib contract files found", file=sys.stderr)
        return 1

    command = logicodex_command(args.bin)

    failed = False
    for path in paths:
        path = path.resolve()
        try:
            validate_contract(
                path,
                run_cases=args.run_cases,
                emit_hashes=args.emit_hashes,
                command=command,
                emit_programs=args.emit_programs,
            )
        except ContractError as exc:
            failed = True
            print(f"FAIL {path.relative_to(REPO_ROOT)}: {exc}", file=sys.stderr)

    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
