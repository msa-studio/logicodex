"""Build and validate the R6 architecture options and owner decision package.

HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION. No recommendation,
ranking, scoring, selection or elimination. Hard-gate statuses are carried from
the R5 ledger and are never PASS.
"""
import json
import os
import subprocess
import sys

import options

SCHEMA = "logicodex.r6.architecture_options/1"
BASELINE = "3071e34b2c91c58df97e687b515c0d7ef8fac446"
ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
R5_RUNNER = "research/prototypes/comparative_ledger/runner.py"
GATES = tuple("DS-%d" % i for i in range(1, 8)) + tuple("HG-%d" % i for i in range(1, 8))
GATE_STATUSES = ("NOT_TESTED", "PARTIAL_HOST_EVIDENCE", "BLOCKED_OWNER_DECISION")
FORBIDDEN_KEY_PARTS = ("score", "rank", "aggregate", "weight", "rating", "winner", "recommend", "overall", "select",
                       "eliminat", "preferred", "best")
FORBIDDEN_STATUS_TOKENS = ("PASS", "FAIL", "ELIMINATED", "SELECTED", "RECOMMENDED", "RANKED", "WINNER")
OPTION_KEYS = ("compatible_mechanisms", "deferred_questions", "disposition", "evidence_confidence", "id", "known_risks",
               "name", "profile_implications", "semantic_foundation", "strongest_blockers", "supporting_evidence_refs")
DECISION_KEYS = ("confidence", "consequence_of_choice", "consequence_of_deferral", "evidence_refs", "id", "options",
                 "risks", "status", "topic", "tradeoffs")
NOT_CLAIMED = ["Owner decision or production plan", "Memory-model or architecture recommendation, selection, ranking, scoring or elimination",
               "Hard-gate PASS or FAIL", "Stage B closure or implementation", "Native Logicodex execution (HIR, semantic_gate, LayoutEngine, LLVM)",
               "Benchmark or wall-clock performance", "Resolution of OD-RFP-1"]
NEXT_EVIDENCE = ["OD-RFP-1 owner decision on failure policy and registered identities", "OD-MEM-5 first-slice budget and scope (HG-7)",
                 "Native HIR representation of the chosen semantics", "LayoutEngine layout of handles, headers and regions after F-LO-001/F-LO-002",
                 "LLVM and freestanding build evidence", "Measured native runtime and memory cost",
                 "Executed M00 control and expressiveness evidence for option A",
                 "Hybrid combination evidence beyond R4 boundary rows", "A falsifiable first experiment for option F"]


def _r5():
    out = subprocess.run([sys.executable, os.path.join(ROOT, R5_RUNNER)], capture_output=True, text=True, cwd=ROOT)
    if out.returncode != 0:
        raise RuntimeError("R5 ledger runner failed: " + out.stderr[-300:])
    return json.loads(out.stdout)


def gate_map(ledger):
    """Per gate: statuses seen across R5 rows (never PASS), plus a conservative combined status."""
    cells = {}
    for row in ledger["rows"]:
        for g, cell in row["hard_gates"].items():
            cells.setdefault(g, {})[row["id"]] = cell["status"]
    result = {}
    for g in GATES:
        per = cells[g]
        seen = set(per.values())
        combined = ("BLOCKED_OWNER_DECISION" if "BLOCKED_OWNER_DECISION" in seen else
                    "PARTIAL_HOST_EVIDENCE" if "PARTIAL_HOST_EVIDENCE" in seen else "NOT_TESTED")
        result[g] = {"per_r5_row": dict(sorted(per.items())), "status": combined,
                     "note": "Host evidence only; not a gate verdict."}
    return result


def build():
    return {
        "schema": SCHEMA, "baseline": BASELINE,
        "evidence_class": ["HOST_REFERENCE_EXPERIMENT", "NOT_NATIVE_LOGICODEX_EXECUTION"],
        "purpose": "Architecture synthesis and owner decision preparation only.",
        "options": options.OPTIONS,
        "owner_decisions": options.DECISIONS,
        "evidence_map": options.EVIDENCE_MAP,
        "hard_gate_status": gate_map(_r5()),
        "od_rfp_1": {"status": "UNRESOLVED_OWNER_CONTROLLED", "alias": "OD-MEM-4",
                     "note": "Owner decision; this package resolves nothing."},
        "not_claimed": NOT_CLAIMED, "next_evidence_required": NEXT_EVIDENCE,
    }


def dumps(obj):
    return json.dumps(obj, indent=2, sort_keys=True) + "\n"


def _walk_keys(obj, path=""):
    if isinstance(obj, dict):
        for k, v in obj.items():
            yield path + "/" + k, k
            yield from _walk_keys(v, path + "/" + k)
    elif isinstance(obj, list):
        for v in obj:
            yield from _walk_keys(v, path)


def _walk_strs(obj):
    if isinstance(obj, dict):
        for v in obj.values():
            yield from _walk_strs(v)
    elif isinstance(obj, list):
        for v in obj:
            yield from _walk_strs(v)
    elif isinstance(obj, str):
        yield obj


def validate(doc, root=ROOT):
    p = []
    if doc.get("schema") != SCHEMA:
        p.append("bad schema")
    opts = doc.get("options", [])
    ids = [o.get("id") for o in opts]
    if ids != list(options.OPTION_IDS):
        p.append("option ids must be exactly A-F, got %r" % ids)
    for o in opts:
        if tuple(sorted(o)) != OPTION_KEYS:
            p.append("option %s keys %r" % (o.get("id"), sorted(o)))
        if o.get("disposition") not in options.DISPOSITIONS:
            p.append("option %s bad disposition" % o.get("id"))
        for k in ("strongest_blockers", "known_risks", "deferred_questions", "profile_implications", "supporting_evidence_refs"):
            if not o.get(k):
                p.append("option %s empty %s" % (o.get("id"), k))
    dids = [d.get("id") for d in doc.get("owner_decisions", [])]
    for need in options.DECISION_IDS:
        if need not in dids:
            p.append("missing decision %s" % need)
    for d in doc.get("owner_decisions", []):
        if tuple(sorted(d)) != DECISION_KEYS:
            p.append("decision %s keys %r" % (d.get("id"), sorted(d)))
        if d.get("status") not in options.DECISION_STATUSES:
            p.append("decision %s bad status" % d.get("id"))
        if not d.get("options") or not d.get("evidence_refs"):
            p.append("decision %s lacks options or evidence" % d.get("id"))
    rfp = [d for d in doc.get("owner_decisions", []) if d.get("id") == "OD-RFP-1"]
    if not rfp or rfp[0].get("status") != "UNRESOLVED_OWNER_CONTROLLED":
        p.append("OD-RFP-1 must stay UNRESOLVED_OWNER_CONTROLLED")
    emap = {e.get("id"): e for e in doc.get("evidence_map", [])}
    for e in emap.values():
        if not os.path.isfile(os.path.join(root, e.get("path", ""))):
            p.append("evidence path missing: %s" % e.get("path"))
    stages = {e.get("stage") for e in emap.values()}
    for s in ("R0", "R1", "R2", "R3", "R4", "R5"):
        if s not in stages:
            p.append("evidence map lacks stage %s" % s)
    for o in opts:
        for r in o.get("supporting_evidence_refs", []):
            if r not in emap:
                p.append("option %s unknown ref %s" % (o.get("id"), r))
    for d in doc.get("owner_decisions", []):
        for r in d.get("evidence_refs", []):
            if r not in emap:
                p.append("decision %s unknown ref %s" % (d.get("id"), r))
    gates = doc.get("hard_gate_status", {})
    if sorted(gates) != sorted(GATES):
        p.append("hard gate ids wrong")
    for g, v in gates.items():
        if v.get("status") not in GATE_STATUSES:
            p.append("gate %s bad status %r" % (g, v.get("status")))
    for path, k in _walk_keys(doc):
        if any(part in k.lower() for part in FORBIDDEN_KEY_PARTS):
            p.append("forbidden key %s" % path)
    for s in _walk_strs(doc):
        if s in FORBIDDEN_STATUS_TOKENS:
            p.append("forbidden status token %s" % s)
    return p
