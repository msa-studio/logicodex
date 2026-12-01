"""R5 comparative evidence ledger: structured statuses, no scores, no ranking.

HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION. Rows record what
the merged host prototypes observed; they never become a hard-gate verdict.
"""
import json
import os

import evidence

SCHEMA = "logicodex.r5.comparative_ledger/1"
BASELINE = "8056dbea5ac2cf16c5138ae01a023b074699046d"
CANDIDATES = ("M00", "M13", "M14", "M15")
NAMES = {"M00": "Static / Fixed Capacity (experimental control)",
         "M13": "MVS+Affine+RA+SCR", "M14": "MVS+Affine+RA+GR",
         "M15": "MVS+Affine+RA+Optional RC"}
DIMENSIONS = ("safety", "semantic_cost", "HIR_cost", "runtime_cost", "memory_overhead", "freestanding",
              "expressiveness", "hybrid_compatibility", "target_layout", "failure_policy", "evidence_status")
STATUSES = ("OBSERVED_HOST_EVIDENCE", "PARTIAL_HOST_EVIDENCE", "NOT_TESTED",
            "BLOCKED_OWNER_DECISION", "NOT_APPLICABLE")
GATE_STATUSES = ("NOT_TESTED", "PARTIAL_HOST_EVIDENCE", "BLOCKED_OWNER_DECISION")
GATES = tuple("DS-%d" % i for i in range(1, 8)) + tuple("HG-%d" % i for i in range(1, 8))
CELL_KEYS = ("evidence_refs", "finding", "limitation", "status")
FORBIDDEN_KEY_PARTS = ("score", "rank", "aggregate", "weight", "rating", "winner", "recommend", "overall", "select")
FORBIDDEN_STATUS_TOKENS = ("PASS", "FAIL", "ELIMINATED", "SELECTED", "RECOMMENDED")
GOV_APPROVAL = "docs/governance/stage-b-rfc-design-approval.json"
GOV_MANDATE = "docs/governance/stage-b-memory-research-mandate.json"
RFC = "docs/architecture/rfc-stage-b-memory-model.md"
EVIDENCE_CLASSES = ["HOST_REFERENCE_EXPERIMENT", "NOT_NATIVE_LOGICODEX_EXECUTION"]
NOT_CLAIMED = ["LLVM behavior or proof", "Stage B closure", "any hard-gate PASS or FAIL",
               "benchmark or wall-clock performance", "compiler integration (HIR, semantic_gate, LayoutEngine)",
               "memory-model recommendation, selection, ranking, scoring or elimination",
               "native Logicodex execution", "production qualification"]
NEXT_EVIDENCE = [
    "OD-RFP-1 owner decision on runtime failure policy and registered failure identities (blocks DS-6/HG-6 and failure_policy)",
    "native HIR representation evidence with semantic_gate as sole rule owner (HG-1, HIR_cost)",
    "LayoutEngine evidence for handle, header, slot and region layout on real targets (DS-4/HG-4, target_layout)",
    "LLVM lowering and freestanding-profile evidence without a mandatory runtime (DS-2/HG-2, freestanding)",
    "measured runtime and memory cost on native code, not host counters (runtime_cost, memory_overhead)",
    "first-slice evidence for string ownership, allocation policy and array bounds (HG-7)",
    "dependency, generics and trait-system boundary evidence (HG-5, DS-5, DS-7)",
    "M00 control executed under the same corpus as M13/M14/M15 (no M00 scenario exists today)",
    "hybrid candidate evidence beyond boundary rows: R4 rows CM.M13, CM.M14, CM.M15, CM.M14_RA, CM.M15_RA, CM.POOL_HANDLE are untested",
]

# Which candidates an R3 scenario is attributed to (F8 by scenario-name prefix).
_ALL = ("M13", "M14", "M15")


def r3_candidates(row):
    exp, sid = row["experiment"], row["id"]
    if exp == "F3":
        return ("M13",)
    if exp == "F5":
        return ("M14",)
    if exp == "F6":
        return ("M15",)
    if exp == "F8":
        part = sid.split(".")[1]
        if part.startswith("handle_"):
            return ("M14",)
        if part in ("owned_to_shared", "shared_to_owned", "round_trip"):
            return ("M15",)
    return _ALL


class Ctx:
    def __init__(self, index, catalog):
        self.index, self.catalog = index, catalog
        self.r3 = index["R3_falsification"]["scenarios"]
        self.r4 = index["R4_compatibility_matrix"]["rows"]
        self.mm = index["memory_models_prototype"]["scenarios"]

    def r3ids(self, exp, outcomes=None, cand=None):
        return sorted(r["id"] for r in self.r3 if r["experiment"] == exp
                      and (outcomes is None or r["outcome"] in outcomes)
                      and (cand is None or cand in r3_candidates(r)))

    def mmids(self, cand, cats=None, exclude_unsupported=True):
        out = []
        for s in self.mm:
            cat = s["categories"][cand]
            if exclude_unsupported and cat == "UNSUPPORTED_MECHANISM":
                continue
            if cats is None or cat in cats:
                out.append(s["id"])
        return sorted(out)

    def refs(self, ids=(), paths=()):
        grouped = {}
        for i in ids:
            grouped.setdefault(self.catalog[i], set()).add(i)
        for p in paths:
            grouped.setdefault(p, set())
        return [{"path": p, "scenario_ids": sorted(grouped[p])} for p in sorted(grouped)]

    def cell(self, status, finding, limitation, ids=(), paths=()):
        return {"status": status, "finding": finding, "limitation": limitation,
                "evidence_refs": self.refs(ids, paths)}


def _nt(ctx, finding, limitation, ids=(), paths=()):
    return ctx.cell("NOT_TESTED", finding, limitation, ids, paths)


def build_candidate_cells(ctx):
    oc = ctx.index["R3_falsification"]["outcome_classifications"]
    r4mixed = lambda ids: [i for i in ids if next(r for r in ctx.r4 if r["id"] == i)["observed_host_status"] == "HOST_OBSERVED_MIXED"]
    host = "host simulation only; not native Logicodex execution"
    blocked_fp = lambda c, ids: ctx.cell(
        "BLOCKED_OWNER_DECISION",
        "Host scenarios show deterministic and distinct prototype-local failure categories for %s; registered failure identity and runtime failure policy are owner-blocked (OD-RFP-1 UNRESOLVED)." % c,
        "Category names are prototype-local, not registered diagnostic identities; the host result does not resolve OD-RFP-1.",
        ids, [GOV_APPROVAL])
    nt_gen = "No evidence in the merged R2/R3/R4 artifacts."
    cells = {}

    # ---- M00 control: no scenario exists for it in any merged artifact.
    m00 = {d: _nt(ctx, "No M00 scenario exists in the merged host artifacts.", nt_gen) for d in DIMENSIONS}
    m00["failure_policy"] = blocked_fp("the common corpus (M00 itself is unexercised)", [])
    m00["evidence_status"] = _nt(ctx, "M00 is defined only as an experimental control baseline; it was not executed in R2, R3 or R4.",
                                 "A control with no executed scenario cannot anchor any comparison yet.", (), [GOV_MANDATE])
    cells["M00"] = m00

    # ---- M13
    m13 = {}
    f2d = ctx.r3ids("F2", ("COLLAPSED_DIVERGES_FROM_FULL",))
    f3fp = ctx.r3ids("F3", ("REJECT_SAFE_FALSE_POSITIVE",))
    f3ru = ctx.r3ids("F3", ("REJECT_UNSAFE",))
    m13["safety"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Second-class reference rule rejected %d unsafe host patterns and accepted %d safe ones (F3); simulated access-escape rejected at the offending op." % (oc["F3"]["REJECT_UNSAFE"], oc["F3"]["ACCEPT_SAFE"]),
        "Pattern-bounded host model; STATIC_ANALOG is a simulated early rejection, not a static analysis; %s." % host,
        f3ru + ctx.mmids("M13", ("ACCESS_ESCAPE",)))
    m13["semantic_cost"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Affine analysis needs the three-state domain: a two-state collapse diverged from it in %d F2 scenarios." % oc["F2"]["COLLAPSED_DIVERGES_FROM_FULL"],
        "Qualitative rule observation over tiny control-flow cases; HOST_MODEL_NOT_COMPILER_PROOF.", f2d)
    m13["HIR_cost"] = _nt(ctx, "No HIR representation was attempted for M13.", "HIR cost requires canonical HIR work; none exists.")
    m13["runtime_cost"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Host copy counters recorded for copy, move, destination-style and elision (F1); M13 adds no dynamic mechanism in the simulator.",
        "Element and operation counters only; no wall-clock, no optimizer or LLVM behavior.", ctx.r3ids("F1"))
    m13["memory_overhead"] = _nt(ctx, "No per-candidate metadata size was measured for M13.", "Region and access-token layout untested.")
    m13["freestanding"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "M13 has no dynamic mechanism in the simulator; fixed-capacity region fullness failed deterministically under the freestanding profile label.",
        "Profile label is a host parameter; no LLVM or freestanding build evidence.",
        ctx.r3ids("F8", ("FAILED:REGION_FULL",)))
    m13["expressiveness"] = ctx.cell("OBSERVED_HOST_EVIDENCE",
        "The second-class rule rejected %d safe host patterns (%s) and the simulator reported UNSUPPORTED_MECHANISM for all handle and shared-ownership scenarios." % (len(f3fp), "F3 false positives"),
        "Observation covers only the F3 pattern set and the 24-scenario corpus; says nothing about other programs.",
        f3fp + [s["id"] for s in ctx.mm if s["categories"]["M13"] == "UNSUPPORTED_MECHANISM"])
    cm13 = ["CM.M13", "CM.M13_GR", "CM.M13_OPTIONAL_RC", "CM.REGION_VALUE", "CM.STACK_REGION"]
    m13["hybrid_compatibility"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "%d of %d cited R4 rows have mixed host observations; CM.M13 itself is HYPOTHESIS_NOT_TESTED." % (len(r4mixed(cm13)), len(cm13)),
        "Boundary rows only; whole-candidate compatibility untested.", cm13)
    m13["target_layout"] = _nt(ctx, "M13 layout (regions, access tokens) was not tested against any layout authority.",
                               "R2 layout scenarios are synthetic and candidate-independent; they are not M13 evidence.")
    m13["failure_policy"] = blocked_fp("M13", ctx.mmids("M13", ("ACCESS_ESCAPE", "REGION_ESCAPE", "USE_AFTER_MOVE")))
    m13["evidence_status"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Host evidence: R3 F1/F2/F3/F8 and memory_models corpus; R4 row CM.M13 untested.",
        "All evidence is HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.", ["CM.M13"] + ctx.r3ids("F3"))
    cells["M13"] = m13

    # ---- M14
    m14 = {}
    f5acc = ctx.r3ids("F5", ("STALE_HANDLE_ACCEPTED_NAIVE_WRAP",))
    f5ret = ctx.r3ids("F5", ("NO_STALE_ACCEPTED_WITHIN_BOUND", "STALE_FREE_REJECTED_NO_STATE_CHANGE"))
    m14["safety"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Naive generation wraparound admitted a stale handle in %d F5 scenarios; retirement admitted none within the exhaustive bound (%d scenarios)." % (oc["F5"]["STALE_HANDLE_ACCEPTED_NAIVE_WRAP"], len(f5ret)),
        "Reduced-width bounded search; real generation widths and slot reuse across regions untested; %s." % host,
        f5acc + f5ret + ctx.mmids("M14", ("STALE_HANDLE",)))
    m14["semantic_cost"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "A handle needs an explicit stale policy (wrap vs retire) and alias-conflict handling at resolve (F5, F8).",
        "Qualitative; no rule count or HIR measure.", f5acc[:1] + ctx.r3ids("F8", ("FAILED:ALIAS_CONFLICT",)))
    m14["HIR_cost"] = _nt(ctx, "No HIR representation was attempted for M14.", "HIR cost requires canonical HIR work; none exists.")
    m14["runtime_cost"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Host operation counters recorded for slot-table checks and exhaustion; resolve-time check is the simulated detection phase.",
        "Counters only; no wall-clock, no LLVM codegen.", ctx.r3ids("F5", ("DETERMINISTIC_EXHAUSTION",)) + ctx.mmids("M14", ("STALE_HANDLE",)))
    m14["memory_overhead"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Retiring exhausted slots loses capacity (F5 capacity_cost); generation field size effect untested.",
        "Slot counts in a host table; no byte layout.", ctx.r3ids("F5", ("CAPACITY_LOSS_RECORDED",)))
    m14["freestanding"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Fixed owner-provided slot storage exhausted deterministically (SLOT_EXHAUSTED).",
        "Owner-provided storage is a host assumption; no freestanding build.", ctx.mmids("M14", ("SLOT_EXHAUSTED",)))
    m14["expressiveness"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Handle round trip works and stale resolve/take fail with STALE_HANDLE; shared ownership scenarios report UNSUPPORTED_MECHANISM.",
        "Small corpus; no aliasing model for exclusive handle access beyond F8 alias conflict.",
        ctx.mmids("M14", ("STALE_HANDLE",)) + ["handle_roundtrip"] + ctx.r3ids("F8", ("RESOLVED_BORROW", "FAILED:STALE_HANDLE")))
    cm14 = ["CM.M14", "CM.M14_RA", "CM.POOL_HANDLE", "CM.HANDLE_BORROW"]
    m14["hybrid_compatibility"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "%d of %d cited R4 rows have mixed host observations; CM.M14, CM.M14_RA and CM.POOL_HANDLE are HYPOTHESIS_NOT_TESTED." % (len(r4mixed(cm14)), len(cm14)),
        "Boundary rows only; whole-candidate compatibility untested.", cm14)
    m14["target_layout"] = _nt(ctx, "Handle and slot-table layout was not tested; handle_roundtrip is only a stand-in.",
                               "R2 layout scenarios are synthetic and candidate-independent; they are not M14 evidence.", ["handle_roundtrip"])
    m14["failure_policy"] = blocked_fp("M14", ctx.mmids("M14", ("STALE_HANDLE", "SLOT_EXHAUSTED")))
    m14["evidence_status"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Host evidence: R3 F1/F2/F5/F8 and memory_models corpus; R4 rows CM.M14, CM.M14_RA, CM.POOL_HANDLE untested.",
        "All evidence is HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.", ["CM.M14"] + f5acc[:1])
    cells["M14"] = m14

    # ---- M15
    m15 = {}
    f6leak = ctx.r3ids("F6", ("CYCLE_LEAK_NOT_SAFETY_VIOLATION",))
    f6bad = ctx.r3ids("F6", ("EARLY_FREE_UNDETECTED_BY_COUNTER", "OVERFLOW_WRAP_EARLY_FREE_UNSAFE", "UNDERFLOW_WRAP_COUNTER_RESURRECTION"))
    m15["safety"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Counter wrap on overflow/underflow and a missing retain produced early-free or resurrection outcomes (%d scenarios); rejecting overflow/underflow was safe in the host model." % len(f6bad),
        "Small constant count limit; real counter width and atomicity untested; %s." % host,
        f6bad + ctx.r3ids("F6", ("OVERFLOW_REJECTED_SAFE", "UNDERFLOW_REJECTED_SAFE")))
    m15["semantic_cost"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Optional RC needs balance, overflow and mutation-rejection rules, and a promotion/demotion boundary (F6, F8).",
        "Qualitative; no rule count or HIR measure.",
        ctx.r3ids("F8", ("PROMOTED", "DEMOTED", "FAILED:NOT_UNIQUE", "FAILED:USE_AFTER_MOVE")))
    m15["HIR_cost"] = _nt(ctx, "No HIR representation was attempted for M15.", "HIR cost requires canonical HIR work; none exists.")
    m15["runtime_cost"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Retain/release operation counts recorded for balanced, cyclic and overflow cases (F6).",
        "Operation counters only; no wall-clock, no LLVM codegen.", ctx.r3ids("F6", ("BALANCED_FREED_ONCE",)))
    m15["memory_overhead"] = _nt(ctx, "Counter header size was not measured; F6 uses an abstract count.", "Real counter width and header layout untested.")
    m15["freestanding"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Owned-to-shared promotion failed with PROFILE_NO_ALLOCATOR under the freestanding profile label and succeeded hosted.",
        "Profile label is a host parameter; no LLVM or freestanding build.",
        ctx.r3ids("F8", ("FAILED:PROFILE_NO_ALLOCATOR", "PROMOTED")))
    m15["expressiveness"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Shared immutable ownership works with balance checks; cycles leaked without a safety violation (%d F6 scenarios); handle scenarios report UNSUPPORTED_MECHANISM." % len(f6leak),
        "No weak references or cycle collection tested; small corpus.", f6leak + ["shared_balanced"])
    cm15 = ["CM.M15", "CM.M15_RA", "CM.OWNED_SHARED", "CM.M13_OPTIONAL_RC"]
    m15["hybrid_compatibility"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "%d of %d cited R4 rows have mixed host observations; CM.M15 and CM.M15_RA are HYPOTHESIS_NOT_TESTED." % (len(r4mixed(cm15)), len(cm15)),
        "Boundary rows only; whole-candidate compatibility untested.", cm15)
    m15["target_layout"] = _nt(ctx, "RC header layout was not tested; shared_balanced is only a stand-in.",
                               "R2 layout scenarios are synthetic and candidate-independent; they are not M15 evidence.", ["shared_balanced"])
    m15["failure_policy"] = blocked_fp("M15", ctx.mmids("M15", ("RC_OVERFLOW", "RC_IMBALANCE", "SHARED_MUTATION", "USE_AFTER_RELEASE")))
    m15["evidence_status"] = ctx.cell("PARTIAL_HOST_EVIDENCE",
        "Host evidence: R3 F1/F2/F6/F8 and memory_models corpus; R4 rows CM.M15, CM.M15_RA untested.",
        "All evidence is HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.", ["CM.M15"] + f6leak)
    cells["M15"] = m15
    return cells


GATE_LIMITATION = ("Host scenarios tagged with this gate are simulation evidence only; a gate verdict needs native "
                   "HIR/LayoutEngine/LLVM evidence and is not recorded here.")


def gate_ids(ctx, cand, gate):
    ids = [r["id"] for r in ctx.r3 if gate in r["criteria"] and cand in r3_candidates(r)]
    ids += [s["id"] for s in ctx.mm if gate in s["criteria"] and s["categories"][cand] != "UNSUPPORTED_MECHANISM"]
    return sorted(ids)


def build_gates(ctx, cand):
    out = {}
    for g in GATES:
        ids = gate_ids(ctx, cand, g) if cand != "M00" else []
        if not ids:
            out[g] = ctx.cell("NOT_TESTED", "No host scenario tagged %s is attributable to %s." % (g, cand),
                              "Not evaluated; absence of evidence is not a result.")
        elif g in ("DS-6", "HG-6"):
            out[g] = ctx.cell("BLOCKED_OWNER_DECISION",
                              "%d host scenario(s) tagged %s attributable to %s; stable failure identity is owner-blocked by OD-RFP-1 (UNRESOLVED)." % (len(ids), g, cand),
                              GATE_LIMITATION, ids, [GOV_APPROVAL])
        else:
            out[g] = ctx.cell("PARTIAL_HOST_EVIDENCE",
                              "%d host scenario(s) tagged %s attributable to %s." % (len(ids), g, cand),
                              GATE_LIMITATION, ids)
    return out


def build_common_controls(index):
    r2 = index["R2_common_controls"]
    tags = {}
    for s in r2["scenarios"]:
        for t in s["criteria"]:
            if t.startswith(("DS-", "HG-")):
                tags.setdefault(t, []).append(s["id"])
    return {"note": "Candidate-independent R2 control scenarios; not attributed to any candidate row or gate cell.",
            "scenario_ids_by_gate_tag": {k: sorted(v) for k, v in sorted(tags.items())}}


def build(snapshots=None):
    index, catalog = evidence.build_index(snapshots)
    ctx = Ctx(index, catalog)
    cells = build_candidate_cells(ctx)
    rows = [{"id": c, "name": NAMES[c], "dimensions": cells[c], "hard_gates": build_gates(ctx, c)} for c in CANDIDATES]
    return {
        "schema": SCHEMA, "artifact": "R5_COMPARATIVE_EVIDENCE_LEDGER", "baseline": BASELINE,
        "evidence_classes": EVIDENCE_CLASSES, "execution": "NOT_NATIVE_LOGICODEX_EXECUTION",
        "purpose": "Comparative evidence ledger only. Not a recommendation, selection, ranking or hard-gate result.",
        "open_decisions": {"OD-RFP-1": "UNRESOLVED"},
        "dimensions": list(DIMENSIONS), "status_vocabulary": list(STATUSES),
        "gate_definitions_ref": RFC, "gate_status_vocabulary": list(GATE_STATUSES),
        "not_claimed": sorted(NOT_CLAIMED), "next_evidence_required": NEXT_EVIDENCE,
        "rows": rows, "common_control_gate_evidence": build_common_controls(index),
        "raw_evidence_index": index,
    }


def dumps(obj):
    return json.dumps(obj, indent=2, sort_keys=True) + "\n"


def _walk_keys(obj, path=""):
    if isinstance(obj, dict):
        for k, v in obj.items():
            yield path + "/" + str(k), str(k)
            yield from _walk_keys(v, path + "/" + str(k))
    elif isinstance(obj, list):
        for i, v in enumerate(obj):
            yield from _walk_keys(v, "%s[%d]" % (path, i))


def validate(ledger, catalog=None):
    errs = []
    for key in ("schema", "artifact", "baseline", "rows", "raw_evidence_index", "not_claimed", "next_evidence_required"):
        if key not in ledger:
            errs.append("missing top-level key " + key)
    if errs:
        return errs
    if ledger["schema"] != SCHEMA:
        errs.append("bad schema")
    if ledger.get("open_decisions", {}).get("OD-RFP-1") != "UNRESOLVED":
        errs.append("OD-RFP-1 must be UNRESOLVED")
    for p, k in _walk_keys(ledger):
        if any(part in k.lower() for part in FORBIDDEN_KEY_PARTS):
            errs.append("forbidden aggregate/ranking key %s" % p)
    ids = [r.get("id") for r in ledger["rows"]]
    if ids != list(CANDIDATES):
        errs.append("candidate ids must be %s, got %s" % (list(CANDIDATES), ids))
    known = catalog
    if known is None:
        known = {}
        idx = ledger["raw_evidence_index"]
        for sec in idx.values():
            for e in sec.get("scenarios", []) + sec.get("rows", []):
                known[e["id"]] = e["source_path"]
    for row in ledger["rows"]:
        rid = row.get("id")
        dims = row.get("dimensions", {})
        if sorted(dims) != sorted(DIMENSIONS):
            errs.append("%s: dimension set mismatch" % rid)
        gates = row.get("hard_gates", {})
        if sorted(gates) != sorted(GATES):
            errs.append("%s: hard gate set mismatch" % rid)
        for name, cell in list(dims.items()) + list(gates.items()):
            where = "%s.%s" % (rid, name)
            allowed = GATE_STATUSES if name in GATES else STATUSES
            if sorted(cell) != sorted(CELL_KEYS):
                errs.append("%s: cell keys %s" % (where, sorted(cell)))
                continue
            st = cell["status"]
            if st not in allowed:
                errs.append("%s: invalid status %r" % (where, st))
            if any(tok in str(st).upper().split("_") for tok in FORBIDDEN_STATUS_TOKENS):
                errs.append("%s: forbidden verdict status %r" % (where, st))
            for f in ("finding", "limitation"):
                if not isinstance(cell[f], str) or not cell[f].strip():
                    errs.append("%s: empty %s" % (where, f))
            if st in ("OBSERVED_HOST_EVIDENCE", "PARTIAL_HOST_EVIDENCE", "BLOCKED_OWNER_DECISION") and not any(
                    r["scenario_ids"] or r["path"] for r in cell["evidence_refs"]):
                errs.append("%s: status %s requires evidence_refs" % (where, st))
            for ref in cell["evidence_refs"]:
                if sorted(ref) != ["path", "scenario_ids"]:
                    errs.append("%s: bad ref keys" % where)
                    continue
                if not os.path.exists(os.path.join(evidence.ROOT, ref["path"])):
                    errs.append("%s: missing path %s" % (where, ref["path"]))
                if ref["scenario_ids"] != sorted(set(ref["scenario_ids"])):
                    errs.append("%s: ref ids unsorted or duplicated" % where)
                for sid in ref["scenario_ids"]:
                    if known.get(sid) != ref["path"]:
                        errs.append("%s: scenario id %s not indexed under %s" % (where, sid, ref["path"]))
    for sec, v in ledger["raw_evidence_index"].items():
        if v.get("mismatched_count") or v.get("unexpected_count"):
            errs.append("%s: snapshot has mismatches" % sec)
        for p in (v["runner_path"], v["test_file"]):
            if not os.path.exists(os.path.join(evidence.ROOT, p)):
                errs.append("%s: missing path %s" % (sec, p))
    return errs
