"""R8 native-evidence readiness audit: builder and validator (standard library only).

Static source audit only. Reads source files as text; executes nothing.
"""
import copy
import importlib.util
import json
import os
import re
import sys

import audit_data as D

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
FLAG_RE = re.compile(r"^--[a-z0-9][a-z0-9-]*$")


def _read_lines(path, root):
    with open(os.path.join(root, path), encoding="utf-8", errors="replace") as fh:
        return fh.read().split("\n")


def cli_flags(root=ROOT):
    """Long flags derivable from clap field names inside the CLI region of src/main.rs."""
    path, lo, hi = D.CLI_REGION
    lines = _read_lines(path, root)[lo - 1:hi]
    flags = set()
    for ln in lines:
        m = re.match(r"^\s{8}([a-z_][a-z0-9_]*)\s*:\s*[A-Za-z<>]", ln)
        if m and m.group(1) not in ("file",):
            flags.add("--" + m.group(1).replace("_", "-"))
    flags.add("--dict")
    return flags


def derive_status(lane):
    if lane["command_contract_status"] == "BLOCKED_OWNER_DECISION":
        return "BLOCKED_OWNER_DECISION"
    if lane["command_contract_status"] == "CANDIDATE_PLACEHOLDER_UNVERIFIED":
        return "COMMAND_CONTRACT_UNVERIFIED"
    if lane["command_contract_status"] == "NO_NATIVE_COMMAND_HOST_ONLY":
        return "PARTIAL_HOST_EVIDENCE"
    if lane["command_contract_status"] == "ALL_FLAGS_OBSERVED_IN_SOURCE" and lane["observed_source_anchors"]:
        return "OBSERVED_SOURCE_ANCHOR"
    return "NOT_TESTED"


def _flag_view(flag, root):
    claim = D.FLAG_CLAIMS[flag]
    return {"anchors": copy.deepcopy(claim["anchors"]), "flag": flag, "note": claim["note"],
            "scope": claim["scope"], "verified_in_source": claim["verified"]}


def build(root=ROOT):
    lanes = []
    for lane in D.LANES:
        l = copy.deepcopy(lane)
        l["flag_claims"] = [_flag_view(f, root) for f in lane["flag_claims"]]
        l["source_anchor_observed"] = bool(l["observed_source_anchors"])
        l["status"] = derive_status(lane)
        l["gate_dimension_candidates"] = {"candidates": l.pop("candidates"), "gates": l.pop("gates")}
        lanes.append(l)
    counts = {s: 0 for s in sorted(D.STATUSES)}
    for l in lanes:
        counts[l["status"]] += 1
    all_claims = [c for l in lanes for c in l["flag_claims"]]
    summary = {
        "counts_by_status": counts,
        "lane_count": len(lanes),
        "lanes_with_observed_source_anchor": sum(1 for l in lanes if l["source_anchor_observed"]),
        "flag_claims_unverified": sum(1 for c in all_claims if not c["verified_in_source"]),
        "flag_claims_verified_in_source": sum(1 for c in all_claims if c["verified_in_source"]),
        "native_execution_performed": False,
        "note": "Counts describe static readiness only. No ordering, preference or gate result is implied.",
    }
    gate_map = {g: sorted(l["id"] for l in lanes if g in l["gate_dimension_candidates"]["gates"]) for g in D.GATES}
    return {
        "baseline": D.BASELINE,
        "candidate_map": {c: sorted(l["id"] for l in lanes if c in l["gate_dimension_candidates"]["candidates"])
                          for c in D.CANDIDATES},
        "disposition": copy.deepcopy(D.DISPOSITION),
        "foundation_findings": copy.deepcopy(D.FOUNDATION_FINDINGS),
        "gate_map": gate_map,
        "host_references": copy.deepcopy(D.HOST_REFERENCES),
        "lanes": lanes,
        "non_claims": list(D.NON_CLAIMS),
        "schema": D.SCHEMA,
        "static_audit_only": True,
        "summary": summary,
    }


def dumps(obj):
    return json.dumps(obj, indent=2, sort_keys=True, ensure_ascii=True) + "\n"


def _walk(obj, path=""):
    if isinstance(obj, dict):
        for k, v in obj.items():
            yield path + "/" + str(k), k
            for x in _walk(v, path + "/" + str(k)):
                yield x
    elif isinstance(obj, list):
        for i, v in enumerate(obj):
            for x in _walk(v, "%s[%d]" % (path, i)):
                yield x


def check_anchor(a, root, where, errs):
    for k in ("path", "line", "symbol"):
        if k not in a:
            errs.append("%s: anchor missing %s" % (where, k))
            return
    p = a["path"]
    if not os.path.isfile(os.path.join(root, p)):
        errs.append("%s: source path does not exist: %s" % (where, p))
        return
    ln = a["line"]
    if not isinstance(ln, int) or isinstance(ln, bool) or ln <= 0:
        errs.append("%s: line must be a positive integer: %r" % (where, ln))
        return
    lines = _read_lines(p, root)
    if ln > len(lines):
        errs.append("%s: line %d beyond end of %s (%d lines)" % (where, ln, p, len(lines)))
        return
    end = a.get("end_line", ln)
    if not isinstance(end, int) or end < ln or end > len(lines):
        errs.append("%s: bad end_line %r" % (where, end))
    if a["symbol"] not in lines[ln - 1]:
        errs.append("%s: symbol %r not found at %s:%d" % (where, a["symbol"], p, ln))


def _load_r7(root):
    path = os.path.join(root, D.R7_PLAN)
    old = sys.dont_write_bytecode
    sys.dont_write_bytecode = True
    try:
        spec = importlib.util.spec_from_file_location("r7_plan_readonly", path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
    finally:
        sys.dont_write_bytecode = old
    return mod


def validate(doc, root=ROOT):
    errs = []
    if doc.get("schema") != D.SCHEMA:
        errs.append("schema mismatch")
    if doc.get("static_audit_only") is not True:
        errs.append("static_audit_only must be true")
    lanes = doc.get("lanes", [])
    ids = [l.get("id") for l in lanes]
    if ids != list(D.LANE_IDS):
        errs.append("lane ids must be exactly %s, got %s" % (list(D.LANE_IDS), ids))
    # forbidden keys / status tokens
    for path, key in _walk(doc):
        low = str(key).lower()
        if any(part in low for part in D.FORBIDDEN_KEY_PARTS):
            errs.append("forbidden key %r at %s" % (key, path))
    cli = cli_flags(root)
    for l in lanes:
        lid = l.get("id")
        w = lid
        if l.get("status") not in D.STATUSES:
            errs.append("%s: status %r not in vocabulary" % (w, l.get("status")))
        if l.get("command_contract_status") not in D.CONTRACT_STATUSES:
            errs.append("%s: bad command_contract_status" % w)
        if l.get("source_evidence_class") not in D.EVIDENCE_CLASSES:
            errs.append("%s: bad source_evidence_class" % w)
        for tok in D.FORBIDDEN_STATUS_TOKENS:
            if tok in (str(l.get("status")), str(l.get("command_contract_status")), str(l.get("source_evidence_class"))):
                errs.append("%s: forbidden status token %s" % (w, tok))
        for req in ("missing_prerequisite", "non_claim", "proposed_probe_command", "observed_source_anchors",
                    "existing_test_anchors"):
            if req not in l or l[req] in (None, ""):
                if req not in ("observed_source_anchors", "existing_test_anchors") or req not in l:
                    errs.append("%s: missing field %s" % (w, req))
        if l.get("status") in D.STATUSES and l["status"] != derive_status(l):
            errs.append("%s: status %s inconsistent with derived %s" % (w, l["status"], derive_status(l)))
        for a in l.get("observed_source_anchors", []):
            check_anchor(a, root, w + " source", errs)
        for a in l.get("existing_test_anchors", []):
            check_anchor(a, root, w + " test", errs)
        cmd = l.get("proposed_probe_command", {})
        if l.get("executable") is not False or cmd.get("executable") is not False:
            errs.append("%s: lane/command must not be executable" % w)
        if cmd.get("candidate_placeholder") is not True:
            errs.append("%s: proposed command must be a candidate placeholder" % w)
        claimed = {}
        for c in l.get("flag_claims", []):
            f = c.get("flag", "")
            if not FLAG_RE.match(f):
                errs.append("%s: malformed flag %r" % (w, f))
                continue
            claimed[f] = c
            if c.get("scope") == "external_tool" and c.get("verified_in_source"):
                errs.append("%s: external-tool flag %s cannot be verified from Logicodex source" % (w, f))
            if c.get("scope") == "logicodex_cli":
                in_src = f in cli
                if c.get("verified_in_source") and not in_src:
                    errs.append("%s: unsupported flag claim: %s marked verified but absent from src/main.rs CLI" % (w, f))
                if c.get("verified_in_source") and not c.get("anchors"):
                    errs.append("%s: verified flag %s has no anchor" % (w, f))
                if not c.get("verified_in_source") and in_src:
                    errs.append("%s: flag %s is in source but recorded unverified" % (w, f))
            for a in c.get("anchors", []):
                check_anchor(a, root, "%s flag %s" % (w, f), errs)
        for tok in cmd.get("argv_template", []):
            if tok.startswith("--") and tok not in claimed:
                errs.append("%s: argv flag %s has no flag claim record" % (w, tok))
        unverified = [f for f, c in claimed.items() if not c.get("verified_in_source")]
        if unverified and l.get("command_contract_status") == "ALL_FLAGS_OBSERVED_IN_SOURCE":
            errs.append("%s: contract cannot be ALL_FLAGS_OBSERVED with unverified flags %s" % (w, unverified))
        surf = l.get("observed_cli_surface")
        if surf:
            if surf.get("adopted") is not False:
                errs.append("%s: observed_cli_surface must not be adopted" % w)
            for tok in surf.get("argv", []):
                if tok.startswith("--") and tok not in cli:
                    errs.append("%s: observed surface flag %s not in CLI source" % (w, tok))
            for a in surf.get("anchors", []):
                check_anchor(a, root, w + " surface", errs)
        gm = l.get("gate_dimension_candidates", {})
        if not set(gm.get("gates", [])) <= set(D.GATES) or not gm.get("gates"):
            errs.append("%s: bad gates" % w)
        if not set(gm.get("candidates", [])) == set(D.CANDIDATES):
            errs.append("%s: candidates must be M00/M13/M14/M15" % w)
    # host references
    for lid, paths in doc.get("host_references", {}).items():
        for p in paths:
            if not os.path.isfile(os.path.join(root, p)):
                errs.append("%s: host reference missing: %s" % (lid, p))
    # foundation findings
    ff = {f.get("id"): f for f in doc.get("foundation_findings", [])}
    for need in ("F-LO-001", "F-LO-002"):
        if need not in ff:
            errs.append("missing foundation finding %s" % need)
    for f in ff.values():
        for a in f.get("anchors", []):
            check_anchor(a, root, "finding " + str(f.get("id")), errs)
        if f.get("doc_ref"):
            check_anchor(f["doc_ref"], root, "finding doc " + str(f.get("id")), errs)
        if f.get("status") != "OBSERVED_NOT_FIXED":
            errs.append("finding %s must be OBSERVED_NOT_FIXED" % f.get("id"))
    # disposition
    disp = doc.get("disposition", {})
    if disp.get("production_implementation_authorized") is not False:
        errs.append("production_implementation_authorized must be false")
    if disp.get("native_execution_performed") is not False:
        errs.append("native_execution_performed must be false")
    if disp.get("stage_b_closed") is not False or disp.get("memory_model_decided") is not False:
        errs.append("stage_b_closed and memory_model_decided must be false")
    if disp.get("open_decisions") != {"OD-MEM-4": "UNRESOLVED", "OD-RFP-1": "UNRESOLVED"}:
        errs.append("OD-RFP-1 and OD-MEM-4 must be UNRESOLVED")
    # summary
    s = doc.get("summary", {})
    if s.get("native_execution_performed") is not False:
        errs.append("summary.native_execution_performed must be false")
    recount = {st: 0 for st in sorted(D.STATUSES)}
    for l in lanes:
        if l.get("status") in recount:
            recount[l["status"]] += 1
    if s.get("counts_by_status") != recount:
        errs.append("summary counts_by_status does not match lanes")
    if s.get("lane_count") != len(lanes) or sum(s.get("counts_by_status", {}).values()) != len(lanes):
        errs.append("summary lane_count mismatch")
    # cross-check against R7 plan (read-only, no bytecode written)
    try:
        r7 = _load_r7(root)
        r7_lanes = {l["id"]: l for l in r7.LANES}
        for l in lanes:
            r = r7_lanes.get(l["id"])
            if r is None:
                errs.append("%s: not in R7 plan" % l["id"])
            elif r["command_contract"]["argv_template"] != l["proposed_probe_command"]["argv_template"]:
                errs.append("%s: proposed command differs from R7 argv_template" % l["id"])
            elif sorted(r["gates"]) != sorted(l["gate_dimension_candidates"]["gates"]):
                errs.append("%s: gates differ from R7 plan" % l["id"])
    except Exception as exc:  # noqa: BLE001
        errs.append("could not load R7 plan: %s" % exc)
    return errs
