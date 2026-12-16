#!/usr/bin/env python3
"""Fail-closed validator for MEM-B supplementary results."""
import argparse, hashlib, json, re, sys
from pathlib import Path

SHA_RE = re.compile(r"^[0-9a-f]{40}$")
LANES = {f"NQ-{i:02d}" for i in range(1, 11)}

def die(msg):
    print(f"INVALID: {msg}", file=sys.stderr)
    return 1

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("results", type=Path)
    ap.add_argument("--manifest", type=Path, default=Path(__file__).with_name("manifest.json"))
    a = ap.parse_args()
    try:
        r = json.loads(a.results.read_text())
        m = json.loads(a.manifest.read_text())
    except Exception as e:
        return die(f"cannot read JSON: {e}")
    if r.get("schema") != "logicodex.mem_b.supplementary_qualification.results.v1":
        return die("wrong results schema")
    if r.get("decision_id") != m.get("decision_id"):
        return die("decision ID mismatch")
    cand = r.get("candidate", {})
    sha = m.get("technical_candidate_sha")
    if not SHA_RE.fullmatch(sha or "") or cand.get("technical_candidate_sha") != sha:
        return die("candidate SHA mismatch or invalid")
    if not cand.get("code_identical_to_candidate"):
        return die("code identity is not proven")
    if cand.get("compiler_sha256") != cand.get("compiler_sha256_after_run"):
        return die("compiler hash changed or is missing")
    lanes = r.get("lanes")
    if not isinstance(lanes, list) or {x.get("id") for x in lanes} != LANES or len(lanes) != 10:
        return die("lane set is not exactly NQ-01..NQ-10")
    allowed = {"PASS", "NOT_TESTED", "BLOCKED", "FAIL"}
    for lane in lanes:
        if lane.get("status") not in allowed:
            return die(f"invalid lane status: {lane.get('id')}")
        if not isinstance(lane.get("children"), list) or not lane["children"]:
            return die(f"missing child evidence: {lane.get('id')}")
        for child in lane["children"]:
            if child.get("status") not in allowed:
                return die(f"invalid child status: {lane.get('id')}/{child.get('id')}")
    counts = r.get("lane_counts")
    actual = {s: sum(1 for x in lanes if x.get("status") == s) for s in allowed}
    if counts != actual:
        return die(f"lane count mismatch: declared={counts} actual={actual}")
    if "historical" not in r.get("c0", {}) or "current_semantic" not in r.get("c0", {}):
        return die("C0 historical/current separation missing")
    if r["c0"]["historical"].get("expected_acceptance") != "11/12":
        return die("historical 11/12 acceptance not preserved")
    if r["c0"]["current_semantic"].get("expected_acceptance") != "12/12":
        return die("current semantic acceptance record missing")
    if r["c0"]["historical"].get("historical_expected_stdout") != "0\n257\n":
        return die("historical C0 output not preserved")
    if r["c0"]["current_semantic"].get("expected_stdout") != "0\n1\n":
        return die("current semantic C0 output not recorded")
    if not any(o.get("id") == "OBS-FS-ID-1" and not o.get("counted_as_pass_evidence") for o in r.get("observations", [])):
        return die("OBS-FS-ID-1 handling missing")
    if r.get("overall") == "PASS" and any(x.get("status") != "PASS" for x in lanes):
        return die("overall PASS contradicts lane status")
    print(json.dumps({"valid": True, "overall": r.get("overall"), "lane_counts": counts}, sort_keys=True))
    return 0

if __name__ == "__main__":
    sys.exit(main())
