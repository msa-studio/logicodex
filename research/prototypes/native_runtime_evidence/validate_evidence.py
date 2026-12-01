#!/usr/bin/env python3
"""Validate evidence.json against the observed values. Exit 1 on any mismatch."""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
RECORD = "logicodex-rt:1001\n"
HOSTED = "HOSTED_NATIVE_EXECUTION_OBSERVED"
FREESTANDING = "FREESTANDING_LLVM_IR_TRAP_OBSERVED_NOT_RUNTIME_EXECUTION"
EXPECTED = {
    "hosted_in_range": (HOSTED, True, {"compile_exit_code": 0, "exit_code": 20, "stderr": ""}),
    "hosted_out_of_range": (HOSTED, True, {"compile_exit_code": 0, "exit_code": 70, "stderr": RECORD}),
    "hosted_negative_out_of_range": (HOSTED, True, {"compile_exit_code": 0, "exit_code": 70, "stderr": RECORD}),
    "freestanding_out_of_range": (
        FREESTANDING,
        False,
        {
            "compile_exit_code": 0,
            "ir_contains": ["llvm.trap", "array_in_bounds", "array_bounds_fail", "__logicodex_index_oob"],
        },
    ),
}
CLAIMS = {"memory_model_selected": False, "stage_b_closed": False, "freestanding_runtime_executed": False}


def validate(data):
    errors = []
    if data.get("schema_version") != 1:
        errors.append("schema_version != 1")
    cases = {c.get("id"): c for c in data.get("cases", [])}
    if set(cases) != set(EXPECTED):
        errors.append(f"case ids {sorted(cases, key=str)} != {sorted(EXPECTED)}")
    for cid, (klass, executed, observed) in EXPECTED.items():
        case = cases.get(cid)
        if case is None:
            continue
        if case.get("evidence_class") != klass:
            errors.append(f"{cid}: evidence_class")
        if case.get("executed") is not executed:
            errors.append(f"{cid}: executed")
        if case.get("observed") != observed:
            errors.append(f"{cid}: observed {case.get('observed')!r} != {observed!r}")
        if not (HERE / case.get("fixture", "")).is_file():
            errors.append(f"{cid}: fixture missing")
    if data.get("claims") != CLAIMS:
        errors.append("claims mismatch")
    if not data.get("limitations"):
        errors.append("limitations empty")
    return errors


def main():
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "evidence.json"
    try:
        data = json.loads(path.read_text())
    except (OSError, ValueError) as exc:
        print(f"FAIL: cannot load {path}: {exc}", file=sys.stderr)
        return 1
    errors = validate(data)
    for e in errors:
        print(f"FAIL: {e}", file=sys.stderr)
    if errors:
        return 1
    print(f"OK: {path.name} matches expected observations ({len(EXPECTED)} cases)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
