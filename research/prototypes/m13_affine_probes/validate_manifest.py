#!/usr/bin/env python3
"""Validate the M13 affine probe manifest and optional evidence (standard library only)."""
import argparse, hashlib, json, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCHEMA = "m13-affine-probes/2"
BASELINE_SHA = "02fbd7a86ed86023be825f99ae06ef6e96ddc14f"
EXPECTED_IDS = [f"C0-D-0{i}" for i in range(1, 9)]
STAGE1_IDS = EXPECTED_IDS[:3]
D8_IDS = ["C0-D-06", "C0-D-07", "C0-D-08"]
EVALUATED_IDS = STAGE1_IDS + D8_IDS
VARIANT_KINDS = ("check_rejected", "check_accepted", "run", "freestanding_object")
EXPECTED_PROBES = [
    "move", "use-after-move", "maybe-moved-branch-loop", "nested-region",
    "temporary-region-escape", "scoped-reference-storage-return",
    "string-ownership-allocation", "array-capacity-overflow",
]
EXPECTED_CODES = {"C0-D-01": "UseAfterMove", "C0-D-02": "UseAfterMove",
                  "C0-D-03": "MoveFromMaybeMovedValue"}
SHA_RE = re.compile(r"^[0-9a-f]{64}$")
SECRET_RE = re.compile(
    r"AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----|gh[pousr]_[A-Za-z0-9]{20,}"
    r"|sk-[A-Za-z0-9]{20,}|(?i:(password|secret|api[_-]?key|token)\s*[:=]\s*\S+)")
RESULT_KEYS = ("observed", "deterministic", "rerun_status", "repetitions")


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


def check_expected(e, where, pid, errs):
    if not (isinstance(e, dict) and e.get("code") == EXPECTED_CODES[pid]
            and isinstance(e.get("count"), int) and e["count"] >= 1):
        errs.append(f"{where}: bad expected {e!r}")


def check_source(r, where, pid, errs):
    src = r.get("source")
    if not isinstance(src, str) or not src:
        errs.append(f"{where}: missing source")
    elif r.get("source_sha256") != sha(src):
        errs.append(f"{where}: source_sha256 mismatch")
    if not SHA_RE.match(str(r.get("source_sha256", ""))):
        errs.append(f"{where}: source_sha256 not sha256 hex")
    check_expected(r.get("expected"), where, pid, errs)


def check_observed(r, where, errs):
    o = r.get("observed")
    if not isinstance(o, dict):
        errs.append(f"{where}: missing observed")
        return
    if not isinstance(o.get("exit_code"), int) or o["exit_code"] == 0:
        errs.append(f"{where}: observed exit_code must be nonzero int")
    for k in ("stdout_sha256", "stderr_sha256"):
        if not SHA_RE.match(str(o.get(k, ""))):
            errs.append(f"{where}: observed {k} not sha256 hex")
    exp = r["expected"]
    if o.get("code") != exp["code"] or o.get("code_count") != exp["count"]:
        errs.append(f"{where}: observed diagnostics do not match expected")
    if r.get("deterministic") is not True or r.get("rerun_status") != "DETERMINISTIC":
        errs.append(f"{where}: not deterministic")
    if not isinstance(r.get("repetitions"), int) or r["repetitions"] < 1:
        errs.append(f"{where}: bad repetitions")


def check_d8_variant(v, where, pid, evidence, errs):
    """A8-1 section 5 variant: typed expectation, observed result per kind."""
    src = v.get("source")
    if not isinstance(src, str) or not src:
        errs.append(f"{where}: missing source")
    elif v.get("source_sha256") != sha(src):
        errs.append(f"{where}: source_sha256 mismatch")
    exp = v.get("expected")
    kind = exp.get("kind") if isinstance(exp, dict) else None
    if kind not in VARIANT_KINDS:
        errs.append(f"{where}: expected.kind must be one of {VARIANT_KINDS}")
        return
    if kind == "run" and not (isinstance(exp.get("exit_code"), int) and isinstance(exp.get("stderr"), str)):
        errs.append(f"{where}: run expectation needs exit_code and stderr")
    if kind == "check_rejected" and exp.get("code") is not None and not isinstance(exp.get("code"), str):
        errs.append(f"{where}: check_rejected code must be a string or null")
    if kind == "freestanding_object" and not (isinstance(exp.get("ir_contains"), list)
                                                and isinstance(exp.get("ir_absent"), list)):
        errs.append(f"{where}: freestanding_object needs ir_contains and ir_absent lists")
    if not evidence:
        return
    o = v.get("observed")
    if not isinstance(o, dict):
        errs.append(f"{where}: missing observed")
        return
    for k in ("stdout_sha256", "stderr_sha256"):
        if not SHA_RE.match(str(o.get(k, ""))):
            errs.append(f"{where}: observed {k} not sha256 hex")
    if kind == "check_rejected":
        if not isinstance(o.get("exit_code"), int) or o["exit_code"] == 0:
            errs.append(f"{where}: observed exit_code must be nonzero")
        if exp.get("code") is not None and o.get("code_count") != exp.get("count"):
            errs.append(f"{where}: observed diagnostics do not match expected")
    elif kind == "check_accepted":
        if o.get("exit_code") != 0:
            errs.append(f"{where}: observed exit_code must be 0")
    elif kind == "run":
        if o.get("exit_code") != exp["exit_code"] or o.get("stderr") != exp["stderr"]:
            errs.append(f"{where}: observed run does not match expected")
    else:
        if o.get("compile_exit_code") != 0 or o.get("ir_contains_all") is not True \
                or o.get("ir_absent_all") is not True or o.get("undefined_symbols") != []:
            errs.append(f"{where}: observed freestanding object does not match expected")
    if v.get("deterministic") is not True or v.get("rerun_status") != "DETERMINISTIC":
        errs.append(f"{where}: not deterministic")
    if not isinstance(v.get("repetitions"), int) or v["repetitions"] < 1:
        errs.append(f"{where}: bad repetitions")


def validate(doc, evidence, errs):
    if doc.get("schema") != SCHEMA:
        errs.append(f"schema != {SCHEMA}")
    if doc.get("baseline_sha") != BASELINE_SHA:
        errs.append("baseline_sha pin mismatch")
    if doc.get("candidate_name") != "M13":
        errs.append("candidate_name != M13")
    if doc.get("stage") != "affine-stage1":
        errs.append("stage != affine-stage1")
    probes = doc.get("probes")
    if not isinstance(probes, list) or [p.get("id") for p in probes] != EXPECTED_IDS:
        errs.append(f"probe ids must be exactly {EXPECTED_IDS} in order")
        return
    for p, name in zip(probes, EXPECTED_PROBES):
        pid, where = p["id"], p["id"]
        if p.get("probe") != name:
            errs.append(f"{where}: probe name != {name}")
        if pid in D8_IDS:
            if p.get("status") != "EVALUATED":
                errs.append(f"{where}: status must be EVALUATED")
                continue
            if "reason" in p:
                errs.append(f"{where}: evaluated probe must not carry reason")
            variants = p.get("variants")
            if not isinstance(variants, list) or not variants:
                errs.append(f"{where}: D8 probe needs variants")
                continue
            for v in variants:
                check_d8_variant(v, f"{where}/{v.get('name')}", pid, evidence, errs)
        elif pid in EVALUATED_IDS:
            if p.get("status") != "EVALUATED":
                errs.append(f"{where}: status must be EVALUATED")
                continue
            if "reason" in p:
                errs.append(f"{where}: evaluated probe must not carry reason")
            check_source(p, where, pid, errs)
            variants = p.get("variants", [])
            if variants and pid != "C0-D-03":
                errs.append(f"{where}: variants only allowed on C0-D-03")
            for v in variants:
                vw = f"{where}/{v.get('name')}"
                check_source(v, vw, pid, errs)
                if evidence:
                    check_observed(v, vw, errs)
            if evidence:
                check_observed(p, where, errs)
        else:
            if p.get("status") != "DEFERRED_PENDING_STAGE":
                errs.append(f"{where}: status must be DEFERRED_PENDING_STAGE")
            if not (isinstance(p.get("reason"), str) and len(p["reason"]) >= 10):
                errs.append(f"{where}: deferred probe needs explicit reason")
            extra = {"source", "source_sha256", "expected", "variants", *RESULT_KEYS} & set(p)
            if extra:
                errs.append(f"{where}: deferred probe carries fabricated fields {sorted(extra)}")
    ev = sum(p.get("status") == "EVALUATED" for p in probes)
    de = sum(p.get("status") == "DEFERRED_PENDING_STAGE" for p in probes)
    if (ev, de) != (6, 2):
        errs.append(f"counts evaluated/deferred = {ev}/{de}, want 6/2")
    if evidence:
        for k, want in (("evaluated", 6), ("deferred", 2)):
            if doc.get("summary", {}).get(k) != want:
                errs.append(f"summary.{k} != {want}")


def validate_file(path, evidence=False):
    errs = []
    text = Path(path).read_text()
    if SECRET_RE.search(text):
        errs.append(f"{path}: secret-like pattern found")
    try:
        doc = json.loads(text)
    except ValueError as e:
        return [f"{path}: invalid JSON: {e}"]
    validate(doc, evidence, errs)
    return errs


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--manifest", default=str(HERE / "manifest.json"))
    ap.add_argument("--evidence", help="evidence.json to validate as well")
    a = ap.parse_args()
    errs = validate_file(a.manifest)
    if a.evidence:
        errs += validate_file(a.evidence, evidence=True)
    for e in errs:
        print("FAIL:", e)
    if errs:
        sys.exit(1)
    print("PASS: m13-affine-probes validation OK" + (" (manifest+evidence)" if a.evidence else " (manifest)"))


if __name__ == "__main__":
    main()
