"""R7 native-evidence qualification plan: static data and validator.

PLANNING ARTIFACT ONLY. Nothing here executes native Logicodex code, runs
cargo, invokes LLVM, or produces evidence. Every lane records what a future,
separately authorized native probe would have to show. No lane is PASS or FAIL.
"""
import json
import os

SCHEMA = "logicodex.r7.native_evidence_plan/1"
BASELINE = "6c0639e95ea5984414cb2472ed36631ad5a7a18e"
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
PLAN_DIR = "research/prototypes/native_evidence_plan"
PROBE_ROOT = PLAN_DIR + "/_proposed_probes"

PLAN_EVIDENCE_CLASS = ["PLANNING_ARTIFACT_NOT_EXECUTION", "NOT_NATIVE_LOGICODEX_EXECUTION"]
STATUSES = ("NOT_TESTED", "PARTIAL_HOST_EVIDENCE", "BLOCKED_OWNER_DECISION")
CANDIDATES = ("M00", "M13", "M14", "M15")
GATES = tuple("DS-%d" % i for i in range(1, 8)) + tuple("HG-%d" % i for i in range(1, 8))
FAILURE_CLASSES = ("CANDIDATE_DEFECT", "ENVIRONMENT_UNAVAILABLE", "FOUNDATION_DEFECT",
                   "INCONCLUSIVE", "OWNER_DECISION_PENDING", "PROBE_DEFECT")
LANE_KEYS = ("acceptance_predicate", "blocked_by", "candidates", "command_contract", "dimension",
             "evidence_class", "execution_state", "expected_observable_evidence", "failure_classification",
             "gates", "id", "prerequisite_sources", "proposed_probe_location", "rollback_disposal",
             "status", "tier")
COMMAND_KEYS = ("argv_template", "forbidden", "not_executed_by_this_package", "preconditions", "writes_only_under")
FORBIDDEN_KEY_PARTS = ("score", "rank", "aggregate", "weight", "rating", "winner", "recommend", "overall", "select")
FORBIDDEN_STATUS_TOKENS = ("PASS", "FAIL", "ELIMINATED", "SELECTED", "RECOMMENDED", "EXECUTED", "VERIFIED")
NOT_CLAIMED = [
    "native Logicodex execution of any lane", "any hard-gate PASS or FAIL", "LLVM behavior or proof",
    "production implementation or authorization", "memory-model recommendation, selection, ranking, scoring or elimination",
    "resolution of OD-RFP-1 / OD-MEM-4", "resolution of F-LO-001 or F-LO-002", "Stage B closure",
    "first-slice scope or budget approval", "native artifact availability",
]
ORDER = "ordered_gate_graph"

GOV_MANDATE = "docs/governance/stage-b-memory-research-mandate.json"
AUDIT = "docs/architecture/stage-b-memory-common-foundation-audit.md"
RFC = "docs/architecture/rfc-stage-b-memory-model.md"
AUTH = "docs/architecture/current-authority.md"
R2 = "research/prototypes/common_controls/runner.py"
R3 = "research/prototypes/falsification_m13_m14_m15/falsify_runner.py"
R5 = "research/prototypes/comparative_ledger/runner.py"
R6 = "research/prototypes/architecture_options/runner.py"

BLOCKERS = [
    {"id": "BLK-OD-RFP-1", "title": "OD-RFP-1 (= OD-MEM-4) runtime failure policy unresolved",
     "status": "UNRESOLVED_OWNER_CONTROLLED", "affects_gates": ["DS-6", "HG-6"],
     "evidence_refs": [RFC, "research/prototypes/architecture_options/options.py"]},
    {"id": "BLK-PRODUCTION-AUTH", "title": "production_implementation_authorized is false in the research mandate",
     "status": "FALSE_PER_MANDATE", "affects_gates": list(GATES), "evidence_refs": [GOV_MANDATE]},
    {"id": "BLK-NATIVE-ARTIFACT", "title": "No native Logicodex build artifact was observed at this baseline (no target/ directory); availability of a built compiler and an LLVM toolchain for probes is unconfirmed",
     "status": "UNCONFIRMED", "affects_gates": ["DS-1", "DS-2", "DS-4", "HG-1", "HG-2", "HG-4"],
     "evidence_refs": ["Cargo.toml"]},
    {"id": "BLK-OD-FIRST-SLICE", "title": "Owner decision on first-slice scope and budget (OD-MEM-5, HG-7) not made",
     "status": "UNRESOLVED_OWNER_CONTROLLED", "affects_gates": ["DS-7", "HG-7"],
     "evidence_refs": [RFC, "research/prototypes/architecture_options/options.py"]},
    {"id": "BLK-F-LO-001", "title": "F-LO-001: LayoutEngine::new ignores the supplied target (src/layout.rs stores TargetLayout::native())",
     "status": "OPEN_UNFIXED", "affects_gates": ["DS-4", "HG-4"], "evidence_refs": [AUDIT, "src/layout.rs"]},
]
BLOCKER_IDS = tuple(b["id"] for b in BLOCKERS)

LANE_IDS = tuple("NQ-%02d" % i for i in range(1, 11))
FOUNDATION = "COMMON_FOUNDATION"
CANDIDATE = "CANDIDATE_NATIVE"


def _cmd(argv, pre, writes=PROBE_ROOT):
    return {"argv_template": argv, "preconditions": pre, "writes_only_under": writes,
            "forbidden": ["editing src/, tests/, Cargo files, workflows, docs/", "network access", "commit or push"],
            "not_executed_by_this_package": True}


def _fc(**kw):
    out = {}
    for k, v in kw.items():
        assert k in FAILURE_CLASSES, k
        out[k] = v
    return out


def _lane(i, dim, tier, ev, gates, status, blocked, src, cmd, obs, pred, fc, rb, cands=CANDIDATES):
    lid = "NQ-%02d" % i
    return {"id": lid, "dimension": dim, "tier": tier, "evidence_class": ev, "gates": list(gates),
            "candidates": list(cands), "status": status, "blocked_by": list(blocked),
            "prerequisite_sources": list(src), "proposed_probe_location": "%s/%s" % (PROBE_ROOT, lid),
            "command_contract": cmd, "expected_observable_evidence": obs, "acceptance_predicate": pred,
            "failure_classification": fc, "rollback_disposal": rb, "execution_state": "NOT_EXECUTED"}


_DISPOSE = "Delete %s/%s/ (never committed under src/ or tests/); no other file references it."
_NATIVE = ["BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"]

LANES = [
    _lane(1, "semantic_gate routing", FOUNDATION, "NATIVE_ROUTING_TRACE", ["DS-1", "HG-1"], "NOT_TESTED", _NATIVE,
          ["src/semantic_gate.rs", "tests/semantic_authority_boundary.rs", AUTH],
          _cmd(["<built-logicodex-compiler>", "--emit-diagnostics", "<probe>/case.lod"],
               ["authorized native build exists", "inspect src/semantic_gate.rs entry points first"]),
          "Every memory-rule diagnostic for a probe program originates from semantic_gate; no rule fires from semantic.rs::Analyzer or from codegen.",
          "For each probe case the set of emitting components is exactly {semantic_gate}; a second emitter is a recorded finding, not tolerated.",
          _fc(CANDIDATE_DEFECT="rule emitted outside semantic_gate for a candidate construct",
              FOUNDATION_DEFECT="routing already bypasses semantic_gate for existing constructs",
              ENVIRONMENT_UNAVAILABLE="no native compiler artifact", INCONCLUSIVE="trace cannot attribute an emitter"),
          _DISPOSE % (PROBE_ROOT, "NQ-01")),
    _lane(2, "HIR canonical representation", FOUNDATION, "NATIVE_HIR_DUMP", ["DS-1", "HG-1"], "NOT_TESTED", _NATIVE,
          ["src/hir.rs", "src/semantic_gate.rs", "tests/e2e_pipeline.rs", R6],
          _cmd(["<built-logicodex-compiler>", "--dump-hir", "<probe>/case.lod"],
               ["NQ-01 lane evidence recorded", "HIR dump flag existence confirmed from source, not assumed"]),
          "HIR dump of each probe construct (handle, count, region, move/copy) as existing nodes or explicitly proposed annotations, with no second meaning owner.",
          "Each construct has one canonical HIR form and semantic_gate alone decides its legality from that form; nodes versus annotations choice is reported for the owner, not made.",
          _fc(CANDIDATE_DEFECT="construct has no canonical HIR form", FOUNDATION_DEFECT="existing HIR cannot carry the needed information",
              ENVIRONMENT_UNAVAILABLE="no HIR dump facility or native build", OWNER_DECISION_PENDING="HIR extension needs owner approval"),
          _DISPOSE % (PROBE_ROOT, "NQ-02")),
    _lane(3, "LayoutEngine target propagation", FOUNDATION, "NATIVE_LAYOUT_QUERY", ["DS-4", "HG-4"], "PARTIAL_HOST_EVIDENCE",
          ["BLK-F-LO-001", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"],
          ["src/layout.rs", "src/types.rs", AUDIT, "research/prototypes/common_controls/target_layout.py"],
          _cmd(["cargo", "test", "--manifest-path", "<scratch-copy>/Cargo.toml", "--test", "<probe-layout-test>"],
               ["run only against a disposable scratch copy, never this worktree's src/", "32-bit, 64-bit and custom TargetLayout inputs defined"]),
          "LayoutEngine::new with a 32-bit and a custom TargetLayout reports that target's pointer size and alignment for pointer, handle, header and region layout, compared with LLVM DataLayout.",
          "Supplied target is preserved for every probe target and equals the LLVM DataLayout value; currently source inspection shows the supplied target is ignored (F-LO-001).",
          _fc(FOUNDATION_DEFECT="supplied target not preserved (F-LO-001 reproduced)", PROBE_DEFECT="probe target descriptor malformed",
              ENVIRONMENT_UNAVAILABLE="no scratch build or LLVM DataLayout source", OWNER_DECISION_PENDING="fix requires separate authorization"),
          _DISPOSE % (PROBE_ROOT, "NQ-03") + " Discard any scratch copy."),
    _lane(4, "LayoutEngine checked arithmetic", FOUNDATION, "NATIVE_CHECKED_ARITHMETIC", ["DS-4", "HG-4", "DS-6", "HG-6"],
          "PARTIAL_HOST_EVIDENCE", ["BLK-OD-RFP-1", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"],
          ["src/layout.rs", AUDIT, "research/prototypes/common_controls/bounds.py"],
          _cmd(["cargo", "test", "--manifest-path", "<scratch-copy>/Cargo.toml", "--test", "<probe-overflow-test>"],
               ["scratch copy only", "overflow and boundary inputs enumerated from F-LO-002"]),
          "Array size and align_to computations at overflow and boundary inputs yield a structured failure instead of saturation or wrap.",
          "Every overflow probe returns a deterministic failure value; no silent saturation. Failure identity naming waits for OD-RFP-1.",
          _fc(FOUNDATION_DEFECT="saturation or unchecked add observed (F-LO-002 reproduced)", OWNER_DECISION_PENDING="failure identity not registered",
              ENVIRONMENT_UNAVAILABLE="no scratch build", INCONCLUSIVE="boundary set incomplete"),
          _DISPOSE % (PROBE_ROOT, "NQ-04") + " Discard any scratch copy."),
    _lane(5, "LLVM lowering", FOUNDATION, "NATIVE_LLVM_IR", ["DS-2", "HG-2"], "NOT_TESTED", _NATIVE + ["BLK-OD-FIRST-SLICE"],
          ["src/codegen.rs", "tests/llvm23_codegen_api.rs", "tests/p1b3_array_codegen_barrier.rs", "tests/cpb_fixed_array_boundary.rs"],
          _cmd(["<built-logicodex-compiler>", "--emit-llvm-ir", "<probe>/case.lod"],
               ["NQ-02 lane evidence recorded", "IR emit flag existence confirmed from source"]),
          "LLVM IR for probe constructs lowers through the existing LLVM backend with no new backend and no runtime call that is mandatory.",
          "Emitted IR contains only declarations already available to the freestanding profile; no new backend path is introduced.",
          _fc(CANDIDATE_DEFECT="lowering needs a new backend or runtime entry", FOUNDATION_DEFECT="existing lowering mis-handles the construct",
              ENVIRONMENT_UNAVAILABLE="no compiler or LLVM toolchain", INCONCLUSIVE="IR not attributable to the probe construct"),
          _DISPOSE % (PROBE_ROOT, "NQ-05")),
    _lane(6, "ABI", FOUNDATION, "NATIVE_ABI_LAYOUT", ["DS-2", "HG-2", "DS-4", "HG-4"], "NOT_TESTED",
          ["BLK-F-LO-001", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"],
          ["src/codegen_contract.rs", "src/ffi.rs", "tests/llvm23_target_contract.rs", "src/layout.rs"],
          _cmd(["<built-logicodex-compiler>", "--emit-llvm-ir", "--target", "<triple>", "<probe>/case.lod"],
               ["NQ-03 target layout lane evidence recorded", "target triples enumerated"]),
          "Size, alignment and field offsets of handle/header/region types in emitted IR match the LayoutEngine query for each target triple.",
          "Per target, IR struct layout equals LayoutEngine layout; any mismatch is reported with both values.",
          _fc(FOUNDATION_DEFECT="LayoutEngine and IR layout disagree", PROBE_DEFECT="wrong target triple for probe",
              ENVIRONMENT_UNAVAILABLE="target not installed", INCONCLUSIVE="NQ-03 not recorded"),
          _DISPOSE % (PROBE_ROOT, "NQ-06")),
    _lane(7, "freestanding zero-runtime behavior", FOUNDATION, "NATIVE_FREESTANDING_ARTIFACT", ["DS-2", "HG-2"], "NOT_TESTED",
          _NATIVE + ["BLK-OD-FIRST-SLICE"],
          ["tests/freestanding_v144_gaps.rs", "src/runtime/runtime_actor.c", "src/codegen.rs"],
          _cmd(["<built-logicodex-compiler>", "--freestanding", "--emit-obj", "<probe>/case.lod"],
               ["NQ-05 lane evidence recorded", "freestanding flag name confirmed from source"]),
          "Linked or inspected freestanding object for probe constructs has no undefined symbol from a hosted runtime, allocator or unwinder.",
          "Symbol table lists no mandatory runtime symbol; owner-provided hooks are listed separately as explicit inputs.",
          _fc(CANDIDATE_DEFECT="mechanism needs a hidden runtime symbol", FOUNDATION_DEFECT="existing freestanding path already pulls a runtime",
              ENVIRONMENT_UNAVAILABLE="no freestanding toolchain", INCONCLUSIVE="symbols not attributable"),
          _DISPOSE % (PROBE_ROOT, "NQ-07")),
    _lane(8, "deterministic checked failure", FOUNDATION, "NATIVE_FAILURE_IDENTITY", ["DS-6", "HG-6"], "BLOCKED_OWNER_DECISION",
          ["BLK-OD-RFP-1", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"],
          ["tests/diagnostics_fail_fast.rs", "docs/architecture/diagnostic-message-catalog.md", RFC, "research/prototypes/common_controls/failure.py"],
          _cmd(["<built-logicodex-compiler>", "<probe>/case.lod"],
               ["OD-RFP-1 decided by the owner", "registered failure identities exist"]),
          "Each rejected or runtime-failing probe case yields one stable registered identity, identical across two runs, with the owner-chosen per-profile action.",
          "Two runs produce byte-identical diagnostic or trap identity for every case; every case maps to a registered identity.",
          _fc(OWNER_DECISION_PENDING="OD-RFP-1 unresolved so no identity can be registered", CANDIDATE_DEFECT="candidate failure has no stable identity",
              ENVIRONMENT_UNAVAILABLE="no native build", INCONCLUSIVE="nondeterministic output source unidentified"),
          _DISPOSE % (PROBE_ROOT, "NQ-08")),
    _lane(9, "ownership, value independence, aliasing, lifetime, safety", CANDIDATE, "NATIVE_SAFETY_DIAGNOSTIC",
          ["DS-3", "HG-3", "DS-5", "HG-5", "DS-7", "HG-7"], "PARTIAL_HOST_EVIDENCE",
          ["BLK-OD-FIRST-SLICE", "BLK-OD-RFP-1", "BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH"],
          [R3, "research/prototypes/falsification_m13_m14_m15/scenario.py", "research/prototypes/common_controls/common_corpus.py", RFC],
          _cmd(["<built-logicodex-compiler>", "<probe>/<candidate>/case.lod"],
               ["NQ-01, NQ-02, NQ-03, NQ-04 and NQ-08 lane evidence recorded", "first-slice scope owner-approved"]),
          "For each candidate, the common corpus (copy independence, aliased mutation, use after free or move, escape) is accepted or rejected by native diagnostics per the section 4 guarantee floor.",
          "Each corpus case yields the host-expected accept or reject with a registered identity; any divergence is recorded against the candidate, not averaged.",
          _fc(CANDIDATE_DEFECT="native result violates the guarantee floor", FOUNDATION_DEFECT="foundation lane evidence missing or contradicted",
              OWNER_DECISION_PENDING="scope or failure policy undecided", INCONCLUSIVE="M00 control has no scenario"),
          _DISPOSE % (PROBE_ROOT, "NQ-09")),
    _lane(10, "host-vs-native parity", CANDIDATE, "NATIVE_HOST_PARITY_DIFF", list(GATES), "PARTIAL_HOST_EVIDENCE",
          ["BLK-NATIVE-ARTIFACT", "BLK-PRODUCTION-AUTH", "BLK-OD-FIRST-SLICE"],
          [R2, R3, R5, "research/prototypes/compatibility_matrix/runner.py", "research/prototypes/memory_models/run_comparison.py"],
          _cmd(["python3", "<probe>/compare.py", "--host", "<host-json>", "--native", "<native-json>"],
               ["host JSON regenerated from R2/R3/R5 runners", "native JSON produced by lanes NQ-01..NQ-09"], PROBE_ROOT),
          "A scenario-by-scenario table of host-expected versus native-observed outcomes, with each difference listed and none explained away.",
          "Every host scenario id has a native counterpart or an explicit no-counterpart entry; differences are reported verbatim.",
          _fc(CANDIDATE_DEFECT="native outcome differs from host model", PROBE_DEFECT="scenario id mapping wrong",
              ENVIRONMENT_UNAVAILABLE="native JSON absent", INCONCLUSIVE="host model simplification explains difference"),
          _DISPOSE % (PROBE_ROOT, "NQ-10")),
]

# Gate-order graph. Nodes are lane ids plus decision/closure pseudo-nodes. Edge (a, b): a before b.
PSEUDO_NODES = ("CANDIDATE_NATIVE_QUALIFICATION_START", "IDENTITY_CLOSURE", "OD-RFP-1")
EDGES = sorted(
    [["NQ-%02d" % i, "CANDIDATE_NATIVE_QUALIFICATION_START"] for i in range(1, 9)]
    + [["CANDIDATE_NATIVE_QUALIFICATION_START", "NQ-09"], ["CANDIDATE_NATIVE_QUALIFICATION_START", "NQ-10"],
       ["NQ-01", "NQ-02"], ["NQ-02", "NQ-05"], ["NQ-03", "NQ-04"], ["NQ-03", "NQ-06"], ["NQ-05", "NQ-06"],
       ["NQ-05", "NQ-07"], ["OD-RFP-1", "NQ-08"], ["OD-RFP-1", "IDENTITY_CLOSURE"], ["NQ-08", "IDENTITY_CLOSURE"],
       ["IDENTITY_CLOSURE", "NQ-09"]])
REQUIRED_EDGES = (("NQ-01", "NQ-02"), ("NQ-02", "NQ-05"), ("NQ-03", "NQ-06"), ("OD-RFP-1", "IDENTITY_CLOSURE"),
                  ("NQ-08", "IDENTITY_CLOSURE"), ("NQ-01", "CANDIDATE_NATIVE_QUALIFICATION_START"),
                  ("CANDIDATE_NATIVE_QUALIFICATION_START", "NQ-09"))

# Exact gate mappings the validator enforces.
GATE_MAP = {"DS-1": ["NQ-01", "NQ-02", "NQ-10"], "HG-1": ["NQ-01", "NQ-02", "NQ-10"],
            "DS-2": ["NQ-05", "NQ-06", "NQ-07", "NQ-10"], "HG-2": ["NQ-05", "NQ-06", "NQ-07", "NQ-10"],
            "DS-3": ["NQ-09", "NQ-10"], "HG-3": ["NQ-09", "NQ-10"],
            "DS-4": ["NQ-03", "NQ-04", "NQ-06", "NQ-10"], "HG-4": ["NQ-03", "NQ-04", "NQ-06", "NQ-10"],
            "DS-5": ["NQ-09", "NQ-10"], "HG-5": ["NQ-09", "NQ-10"],
            "DS-6": ["NQ-04", "NQ-08", "NQ-10"], "HG-6": ["NQ-04", "NQ-08", "NQ-10"],
            "DS-7": ["NQ-09", "NQ-10"], "HG-7": ["NQ-09", "NQ-10"]}

DISPOSITION = {"candidate_choice_made": False, "candidate_order_imposed": False, "stage_b_closed": False,
               "production_implementation_authorized": False, "native_execution_performed": False,
               "od_rfp_1": "UNRESOLVED_OWNER_CONTROLLED", "any_gate_passed": False}


def gates_to_lanes():
    out = {g: [] for g in GATES}
    for lane in LANES:
        for g in lane["gates"]:
            out[g].append(lane["id"])
    return {g: sorted(v) for g, v in out.items()}


def build():
    return {
        "schema": SCHEMA, "baseline": BASELINE, "evidence_class": PLAN_EVIDENCE_CLASS,
        "purpose": "Bounded native-evidence qualification plan only; no native execution.",
        "lanes": LANES, "blockers": BLOCKERS,
        "gate_to_lanes": gates_to_lanes(),
        "candidate_lanes": {c: [l["id"] for l in LANES if c in l["candidates"]] for c in CANDIDATES},
        "gate_order_graph": {"edges": EDGES, "nodes": sorted([l["id"] for l in LANES] + list(PSEUDO_NODES))},
        "disposition": DISPOSITION, "not_claimed": NOT_CLAIMED,
    }


def dumps(obj):
    return json.dumps(obj, indent=2, sort_keys=True) + "\n"


def _walk(obj, path=""):
    if isinstance(obj, dict):
        for k, v in obj.items():
            yield "key", path + "/" + k, k
            yield from _walk(v, path + "/" + k)
    elif isinstance(obj, list):
        for v in obj:
            yield from _walk(v, path)
    elif isinstance(obj, str):
        yield "str", path, obj


def _acyclic(nodes, edges):
    indeg = {n: 0 for n in nodes}
    for a, b in edges:
        indeg[b] += 1
    ready = sorted(n for n, d in indeg.items() if d == 0)
    seen = 0
    while ready:
        n = ready.pop()
        seen += 1
        for a, b in edges:
            if a == n:
                indeg[b] -= 1
                if indeg[b] == 0:
                    ready.append(b)
    return seen == len(nodes)


def validate(doc, root=ROOT):
    p = []
    if doc.get("schema") != SCHEMA:
        p.append("bad schema")
    lanes = doc.get("lanes", [])
    ids = [l.get("id") for l in lanes]
    if ids != list(LANE_IDS):
        p.append("lane ids must be exactly %s, got %r" % (list(LANE_IDS), ids))
    if len(ids) < 10:
        p.append("fewer than 10 lanes")
    for l in lanes:
        lid = l.get("id")
        if tuple(sorted(l)) != LANE_KEYS:
            p.append("lane %s keys %r" % (lid, sorted(l)))
        if l.get("status") not in STATUSES:
            p.append("lane %s bad status %r" % (lid, l.get("status")))
        if l.get("execution_state") != "NOT_EXECUTED":
            p.append("lane %s must be NOT_EXECUTED" % lid)
        for k in ("evidence_class", "acceptance_predicate", "expected_observable_evidence", "rollback_disposal", "dimension"):
            if not l.get(k):
                p.append("lane %s empty %s" % (lid, k))
        if not l.get("prerequisite_sources"):
            p.append("lane %s no prerequisite sources" % lid)
        for s in l.get("prerequisite_sources", []):
            if not os.path.isfile(os.path.join(root, s)):
                p.append("lane %s source path missing: %s" % (lid, s))
        loc = l.get("proposed_probe_location", "")
        if loc != "%s/%s" % (PROBE_ROOT, lid):
            p.append("lane %s probe location %r" % (lid, loc))
        if os.path.exists(os.path.join(root, loc)):
            p.append("lane %s probe location already exists (implies execution): %s" % (lid, loc))
        cmd = l.get("command_contract", {})
        if tuple(sorted(cmd)) != COMMAND_KEYS or cmd.get("not_executed_by_this_package") is not True:
            p.append("lane %s command contract malformed" % lid)
        elif not str(cmd.get("writes_only_under", "")).startswith(PLAN_DIR + "/"):
            p.append("lane %s command writes outside plan dir" % lid)
        fc = l.get("failure_classification", {})
        if not fc or any(k not in FAILURE_CLASSES for k in fc):
            p.append("lane %s bad failure classes" % lid)
        if not l.get("gates") or any(g not in GATES for g in l.get("gates", [])):
            p.append("lane %s bad gates" % lid)
        if not l.get("candidates") or any(c not in CANDIDATES for c in l.get("candidates", [])):
            p.append("lane %s bad candidates" % lid)
        if any(b not in BLOCKER_IDS for b in l.get("blocked_by", [])):
            p.append("lane %s unknown blocker" % lid)
        if not l.get("blocked_by"):
            p.append("lane %s has no blockers" % lid)
    if sorted(doc.get("gate_to_lanes", {})) != sorted(GATES):
        p.append("gate ids wrong")
    for g, want in GATE_MAP.items():
        if doc.get("gate_to_lanes", {}).get(g) != want:
            p.append("gate %s mapping %r != %r" % (g, doc.get("gate_to_lanes", {}).get(g), want))
    if sorted(doc.get("candidate_lanes", {})) != sorted(CANDIDATES):
        p.append("candidate ids wrong")
    bids = [b.get("id") for b in doc.get("blockers", [])]
    if bids != list(BLOCKER_IDS):
        p.append("blocker ids %r" % bids)
    for b in doc.get("blockers", []):
        for r in b.get("evidence_refs", []):
            if not os.path.isfile(os.path.join(root, r)):
                p.append("blocker %s ref missing: %s" % (b.get("id"), r))
    g = doc.get("gate_order_graph", {})
    edges = [tuple(e) for e in g.get("edges", [])]
    nodes = g.get("nodes", [])
    for e in REQUIRED_EDGES:
        if e not in edges:
            p.append("missing gate-order edge %r" % (e,))
    for a, b in edges:
        if a not in nodes or b not in nodes:
            p.append("edge references unknown node %r" % ((a, b),))
    if not p and not _acyclic(nodes, edges):
        p.append("gate-order graph has a cycle")
    if g.get("edges") != sorted(g.get("edges", [])):
        p.append("edges not sorted")
    if doc.get("disposition") != DISPOSITION:
        p.append("disposition non-claims altered")
    if doc.get("evidence_class") != PLAN_EVIDENCE_CLASS:
        p.append("evidence class altered")
    for kind, path, val in _walk(doc):
        if kind == "key" and any(part in val.lower() for part in FORBIDDEN_KEY_PARTS):
            p.append("forbidden key %s" % path)
        if kind == "str" and val in FORBIDDEN_STATUS_TOKENS:
            p.append("forbidden status token %s at %s" % (val, path))
    return p
