#!/usr/bin/env python3
"""Validate the M13 affine probe manifest and optional evidence (standard library only)."""
import argparse, hashlib, json, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCHEMA = "m13-affine-probes/1"
BASELINE_SHA = "02fbd7a86ed86023be825f99ae06ef6e96ddc14f"
EXPECTED_IDS = [f"C0-D-0{i}" for i in range(1, 9)]
EVALUATED_IDS = EXPECTED_IDS[:3]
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
        if pid in EVALUATED_IDS:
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
    if (ev, de) != (3, 5):
        errs.append(f"counts evaluated/deferred = {ev}/{de}, want 3/5")
    if evidence:
        for k, want in (("evaluated", 3), ("deferred", 5)):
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
