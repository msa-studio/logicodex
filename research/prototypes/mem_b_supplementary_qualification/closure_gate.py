#!/usr/bin/env python3
"""Fail-closed Stage B closure/readiness evaluator (the only closure gate).

`evaluate` returns three structured stages plus stable reason codes:

* technical_evidence_ready   - floor, lanes, deferrals, candidate/compiler/snapshot/build identity,
                               TA-01..TA-06 crosswalk; needs neither audit PASS nor owner signature
* independent_audit_accepted - audit status, subject binding and declared independence (OD-STAGE-B-
                               TECHNICAL-ACCEPTANCE-RESET-01 sec. 7); needs no owner signature
* formal_closure_eligible    - both of the above, owner subject/provenance, PR-29 before PR-30
Each stage is evaluated independently with stable reasons. Findings are classified OPEN_TECHNICAL
(technical stage) or POST_AUDIT_ADMIN (audit, owner, sequence); the crosswalk additionally uses
SATISFIED and DEFERRED_AUTHORIZED.

Eligibility and formal closure are separate states: eligibility proves prerequisites, while formal closure is true only for the accepted non-synthetic CLOSED record.
Audit and owner records are read only from the canonical closure matrix
(`independent_audit`, `owner_identity`, `owner_signature`); nothing here grants
authority. Records whose provenance names the synthetic test provider are
rejected unless the caller passes a provider object that declares TEST_ONLY.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import tempfile
from pathlib import Path

GOV = "docs/governance/"
F_NQ = GOV + "stage-b-mem-b-nq-qualification-20261213.json"
F_FLOOR = GOV + "stage-b-mem-b-guarantee-floor-matrix-20261213.json"
F_DEFERRED = GOV + "stage-b-deferred-qualification-register-20261214.json"
F_CANDIDATE = GOV + "stage-b-mem-b-consolidated-closure-candidate-20261213.json"
F_CLOSURE = GOV + "stage-b-memory-track-closure.json"
F_SNAPSHOT = GOV + "stage-b-immutable-evidence-snapshot-20261214.json"
F_PR30 = GOV + "stage-b-pr30-evidence-package-20261214.json"
F_PR30_MATRIX = GOV + "stage-b-pr30-cpb3-evidence-matrix-20261214.json"
F_D19_DECISION = GOV + "stage-b-d19-consolidated-corrective-decision-20261214.json"
F_D19_SNAPSHOT = GOV + "stage-b-d19-corrective-evidence-snapshot-20261214.json"
F_D19_REGISTER = GOV + "stage-b-d19-corrective-action-register-20261214.json"
F_CROSSWALK = GOV + "stage-b-ta-crosswalk-and-current-scope-matrix-20261215.json"
F_RESULTS_DIR = "research/prototypes/mem_b_supplementary_qualification/results/"

LANE_PASS = {"PASS", "PASS_WITH_DEFERRED_EVIDENCE", "PASS_WITH_DEFERRED_NOT_IMPLEMENTED",
             "PASS_WITH_AUTHORIZED_LIMITATIONS"}
SATISFIED, DEFERRED_AUTHORIZED, OPEN_TECHNICAL, POST_AUDIT_ADMIN = (
    "SATISFIED", "DEFERRED_AUTHORIZED", "OPEN_TECHNICAL", "POST_AUDIT_ADMIN")
CLASSIFICATIONS = {SATISFIED, DEFERRED_AUTHORIZED, OPEN_TECHNICAL, POST_AUDIT_ADMIN}
STAGE_CLASS = {"technical": OPEN_TECHNICAL, "audit": POST_AUDIT_ADMIN, "owner": POST_AUDIT_ADMIN,
               "sequence": POST_AUDIT_ADMIN}
CROSSWALK_SCHEMA = "logicodex.stage_b.ta_crosswalk_current_scope.v1"
TA_IDS = [f"TA-0{i}" for i in range(1, 7)]
# Stage B qualification accepts the LLVM 23.1.x family; the default pin in toolchain/llvm.lock.json is
# a reproducibility choice and is deliberately not compared here.
LLVM_FAMILY = re.compile(r"^23\.1\.\d+$")
ELF_MAGIC = b"\x7fELF"
FLOOR_CLASSES = [
    "array_slice_out_of_bounds", "text_capacity_range_boundary_byte",
    "use_after_free_language_managed_storage", "double_free",
    "leak_language_managed_storage", "uninitialized_read",
    "aliased_mutation_same_storage", "data_race", "unsafe_ffi_boundary",
    "stack_exhaustion",
]
FLOOR_PROFILES = ["freestanding", "hosted_core", "opt_in_runtime"]
FLOOR_KEYS = {(c, p) for c in FLOOR_CLASSES for p in FLOOR_PROFILES}
FLOOR_PASS = {"PASS", "PASS_STRUCTURAL", "PASS_APPLICABILITY"}
DEFERRED_CELL = "DEFERRED_NOT_IMPLEMENTED"
AUDIT_OK = {"COMPLETED_SATISFACTORY", "PASS"}
SYNTHETIC_PROVIDER = "TEST_ONLY_SYNTHETIC"
BUILDER_IDS = {"awang"}
SHA_CHARS = set("0123456789abcdef")

LEGACY_MODES = ["normal", "missing-mandatory", "unresolved-mandatory",
                "unauthorized-deferral", "missing-audit"]


def load(path):
    return json.loads(Path(path).read_text())


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def is_sha1(v):
    return isinstance(v, str) and len(v) == 40 and set(v) <= SHA_CHARS


def is_sha256(v):
    return isinstance(v, str) and len(v) == 64 and set(v) <= SHA_CHARS


class Findings:
    def __init__(self):
        self.items = []

    def add(self, stage, code, detail):
        self.items.append({"stage": stage, "code": code, "detail": detail,
                           "classification": STAGE_CLASS[stage]})

    def codes(self, stage=None):
        return sorted({i["code"] for i in self.items if stage in (None, i["stage"])})


def rel_path(root, p, worktree=None, allow_external=False):
    """Resolve a recorded path to a Path, or None when it is not acceptable."""
    if not isinstance(p, str) or not p:
        return None
    if os.path.isabs(p):
        if worktree and p.startswith(worktree.rstrip("/") + "/"):
            p = p[len(worktree.rstrip("/")) + 1:]
        elif allow_external:
            return Path(p)
        else:
            return None
    if ".." in Path(p).parts:
        return None
    return root / p


def check_floor(root, F, floor, deferred):
    cells = floor.get("cells")
    if not isinstance(cells, list):
        F.add("technical", "FLOOR_KEYS_INVALID", "cells missing")
        return
    keys = [(c.get("class"), c.get("profile")) for c in cells]
    if len(keys) != 30 or set(keys) != FLOOR_KEYS or len(set(keys)) != 30:
        F.add("technical", "FLOOR_KEYS_INVALID",
              f"{len(keys)} cells, {len(set(keys))} distinct, "
              f"missing={sorted(FLOOR_KEYS - set(keys))[:3]}")
    deferred_cells = 0
    for c in cells:
        v = c.get("verdict")
        where = f"{c.get('class')}/{c.get('profile')}"
        if v == DEFERRED_CELL:
            deferred_cells += 1
            if c.get("profile") != "opt_in_runtime" or c.get("evidence"):
                F.add("technical", "FLOOR_CELL_UNSUPPORTED", f"{where} deferral shape")
        elif v in FLOOR_PASS:
            if v != "PASS_APPLICABILITY" and not c.get("evidence"):
                F.add("technical", "FLOOR_CELL_UNSUPPORTED", f"{where} {v} without evidence")
        else:
            F.add("technical", "FLOOR_CELL_UNSUPPORTED", f"{where} verdict {v}")
    cov = floor.get("coverage", {})
    if (cov.get("expected_cells") != 30 or cov.get("recorded_cells") != 30
            or cov.get("uncovered_cells") != 0
            or cov.get("deferred_not_implemented_cells") != deferred_cells):
        F.add("technical", "FLOOR_COVERAGE_INCONSISTENT", f"coverage={cov} actual_deferred={deferred_cells}")
    integ = deferred.get("integrity", {})
    if deferred_cells and integ.get("opt_in_runtime_cell_count") != deferred_cells:
        F.add("technical", "DEFERRAL_UNAUTHORIZED",
              f"register covers {integ.get('opt_in_runtime_cell_count')} opt-in cells, floor defers {deferred_cells}")
    if deferred_cells and not any(i.get("id") == "DQ-HG3-OPTIN-RUNTIME" for i in deferred.get("items", [])):
        F.add("technical", "DEFERRAL_UNAUTHORIZED", "no register entry for opt-in runtime cells")


MATRIX_SCHEMA = "logicodex.d19.current_scope_nq_matrix.v1"


def check_current_scope_matrix(F, matrix, docs):
    """Validate a current-scope NQ matrix; return {lane id: status} on success, else None."""
    def bad(detail):
        F.add("technical", "CURRENT_SCOPE_MATRIX_INVALID", detail)
        return None
    if not isinstance(matrix, dict) or matrix.get("schema") != MATRIX_SCHEMA:
        return bad(f"schema {matrix.get('schema')!r}" if isinstance(matrix, dict) else "not an object")
    snap = docs["snapshot"]
    if not is_sha1(matrix.get("technical_candidate_sha")) \
            or matrix["technical_candidate_sha"] != snap.get("technical_candidate_sha"):
        return bad(f"candidate sha {matrix.get('technical_candidate_sha')!r}")
    csha = snap.get("compiler", {}).get("sha256")
    if not is_sha256(matrix.get("compiler_sha256")) or matrix["compiler_sha256"] != csha:
        return bad(f"compiler sha256 {matrix.get('compiler_sha256')!r}")
    log = matrix.get("command_log")
    lp = Path(log) if isinstance(log, str) and os.path.isabs(log) else None
    if not (lp and lp.is_file() and is_sha256(matrix.get("command_log_sha256"))
            and sha256_file(lp) == matrix["command_log_sha256"]):
        return bad("command_log missing or hash differs")
    lanes = matrix.get("lanes")
    want = {f"NQ-{i:02d}" for i in range(1, 11)}
    if not isinstance(lanes, list) or len(lanes) != 10 or {l.get("id") for l in lanes} != want:
        return bad("lanes are not exactly NQ-01..NQ-10")
    for l in lanes:
        if l.get("exit_code") != 0 or type(l.get("exit_code")) is not int:
            bad(f"{l['id']} exit_code={l.get('exit_code')!r}")
        if l.get("compiler_sha256") != csha or l.get("source_sha") != snap.get("technical_candidate_sha"):
            bad(f"{l['id']} compiler/source identity differs")
        if l.get("observed_command_log") != log:
            bad(f"{l['id']} observed_command_log differs from command_log")
    deferred = sum(1 for l in lanes if l.get("status") == "PASS_WITH_DEFERRED_EVIDENCE")
    if matrix.get("coverage", {}).get("deferred_lanes") != deferred:
        bad(f"deferred_lanes={matrix.get('coverage', {}).get('deferred_lanes')!r} actual={deferred}")
    return {l["id"]: l.get("status") for l in lanes}


def check_lanes(root, F, nq, deferred, results, current=None, adjudicated=frozenset()):
    lanes = nq.get("lanes")
    want = {f"NQ-{i:02d}" for i in range(1, 11)}
    if not isinstance(lanes, list) or {l.get("id") for l in lanes} != want or len(lanes) != 10:
        F.add("technical", "LANE_SET_INVALID", "lanes are not exactly NQ-01..NQ-10")
        return
    statuses = nq.get("supplementary_harness", {}).get("lane_statuses", {})
    # Historical results stay on disk; a validated current-scope matrix supersedes them for lane status.
    raw = current if current is not None else {l.get("id"): l.get("status") for l in (results or {}).get("lanes", [])}
    reg_ids = {i.get("id", "") for i in deferred.get("items", [])}
    deferred_lanes = 0
    for lane in lanes:
        lid, verdict = lane["id"], lane.get("verdict")
        if current is not None:
            # Current-scope matrix status is authoritative; the stale historical nq verdict need not match.
            verdict = raw.get(lid)
        if verdict not in LANE_PASS or (current is None and statuses.get(lid) != verdict):
            F.add("technical", "LANE_STATUS_NOT_PASS", f"{lid} verdict={verdict} summary={statuses.get(lid)}")
        if not (lane.get("observed") and lane.get("fixtures") and lane.get("command_contract")):
            F.add("technical", "LANE_EVIDENCE_MISSING", f"{lid} lacks command/fixtures/observed")
        if verdict == "PASS_WITH_DEFERRED_EVIDENCE":
            deferred_lanes += 1
            tag = "DQ-" + lid.replace("-", "")
            if not lane.get("deferred_evidence") or not any(i.startswith(tag) for i in reg_ids):
                F.add("technical", "DEFERRAL_UNAUTHORIZED", f"{lid} deferral not registered")
        # A raw/claimed difference is explained only by a validated current-scope adjudication record;
        # the historical raw result itself is never rewritten.
        if raw.get(lid) != verdict and not lane.get("adjudication") and lid not in adjudicated:
            F.add("technical", "LANE_RAW_MISMATCH", f"{lid} raw={raw.get(lid)} claimed={verdict}, no adjudication")
    for item in deferred.get("items", []):
        if not (item.get("requirement") and item.get("risk") and item.get("activation_prerequisites")
                and item.get("current_classification")):
            F.add("technical", "DEFERRAL_UNAUTHORIZED", f"{item.get('id')} incomplete register entry")
    if current is None and nq.get("coverage", {}).get("deferred_lanes") != deferred_lanes:
        F.add("technical", "DEFERRAL_UNAUTHORIZED", "deferred lane count disagrees with lanes")


def _evidence_ok(root, F, label, entries, worktree):
    """Every crosswalk evidence entry is {path, sha256}; the file must exist and hash-match."""
    if not isinstance(entries, list) or not entries:
        F.add("technical", "CROSSWALK_INVALID", f"{label} has no evidence")
        return False
    ok = True
    for e in entries:
        full = rel_path(root, e.get("path") if isinstance(e, dict) else None, worktree, allow_external=True)
        if not (full and full.is_file() and is_sha256(e.get("sha256")) and sha256_file(full) == e["sha256"]):
            F.add("technical", "CROSSWALK_EVIDENCE_INVALID", f"{label} evidence {e!r} missing or hash differs")
            ok = False
    return ok


def check_crosswalk(root, F, docs):
    """Validate the TA-01..TA-06 crosswalk / current-scope matrix; return the adjudicated lane ids."""
    cw = docs.get("crosswalk") or {}
    snap, res = docs["snapshot"], docs.get("results") or {}
    if cw.get("schema") != CROSSWALK_SCHEMA:
        F.add("technical", "CROSSWALK_INVALID", f"schema {cw.get('schema')!r}")
        return set()
    if cw.get("technical_candidate_sha") != snap.get("technical_candidate_sha"):
        F.add("technical", "CROSSWALK_INVALID", f"candidate sha {cw.get('technical_candidate_sha')!r}")
        return set()
    wt = snap.get("worktree")
    objs = cw.get("objectives")
    if not isinstance(objs, list) or [o.get("id") for o in objs] != TA_IDS:
        F.add("technical", "CROSSWALK_INVALID", "objectives are not exactly TA-01..TA-06")
        objs = []
    for o in objs:
        cls = o.get("classification")
        if cls not in CLASSIFICATIONS:
            F.add("technical", "CROSSWALK_INVALID", f"{o['id']} classification {cls!r}")
        elif cls == OPEN_TECHNICAL:
            F.add("technical", "OBJECTIVE_OPEN_TECHNICAL", f"{o['id']}: {o.get('closure_impact')}")
        elif cls == SATISFIED:
            _evidence_ok(root, F, o["id"], o.get("evidence"), wt)
        if not (o.get("rationale") and o.get("closure_impact") and o.get("maps_to")):
            F.add("technical", "CROSSWALK_INVALID", f"{o['id']} lacks rationale/closure_impact/maps_to")
    reg_ids = {i.get("id") for i in docs["deferred"].get("items", [])}
    raw_lanes = {l.get("id"): l for l in res.get("lanes", [])}
    lanes = cw.get("nq_lanes")
    want = [f"NQ-{i:02d}" for i in range(1, 11)]
    if not isinstance(lanes, list) or [l.get("id") for l in lanes] != want:
        F.add("technical", "CROSSWALK_INVALID", "nq_lanes are not exactly NQ-01..NQ-10")
        return set()
    adjudicated = set()
    for lane in lanes:
        lid, good = lane["id"], True
        rl = raw_lanes.get(lid, {})
        if lane.get("raw_result") != rl.get("status"):
            F.add("technical", "CROSSWALK_RAW_MISMATCH",
                  f"{lid} raw_result {lane.get('raw_result')!r} != historical {rl.get('status')!r}")
            good = False
        raw_kids = {c.get("id"): c.get("status") for c in rl.get("children", [])}
        kids = lane.get("children") or []
        if {k.get("id") for k in kids} != set(raw_kids) or len(kids) != len(raw_kids):
            F.add("technical", "CROSSWALK_INVALID", f"{lid} children differ from the historical child set")
            good = False
        states = []
        for k in kids:
            where = f"{lid}/{k.get('id')}"
            st = k.get("status")
            states.append(st)
            if k.get("raw") != raw_kids.get(k.get("id")):
                F.add("technical", "CROSSWALK_RAW_MISMATCH", f"{where} raw {k.get('raw')!r} != {raw_kids.get(k.get('id'))!r}")
                good = False
            if st not in (SATISFIED, DEFERRED_AUTHORIZED, OPEN_TECHNICAL):
                F.add("technical", "CROSSWALK_INVALID", f"{where} status {st!r}")
                good = False
            if not (k.get("applicability") and k.get("rationale") and k.get("closure_impact")):
                F.add("technical", "CROSSWALK_INVALID", f"{where} lacks applicability/rationale/closure_impact")
                good = False
            if st == OPEN_TECHNICAL:
                F.add("technical", "LANE_OPEN_TECHNICAL", f"{where}: {k.get('closure_impact')}")
                good = False
            elif st == DEFERRED_AUTHORIZED:
                ids = k.get("deferral_ids") or []
                if k.get("raw") != "NOT_TESTED" or not ids or not set(ids) <= reg_ids:
                    F.add("technical", "DEFERRAL_UNAUTHORIZED", f"{where} deferral {ids!r} raw={k.get('raw')!r}")
                    good = False
            elif st == SATISFIED:
                good = _evidence_ok(root, F, where, k.get("evidence"), wt) and good
        expect_cls = (OPEN_TECHNICAL if OPEN_TECHNICAL in states else
                      DEFERRED_AUTHORIZED if DEFERRED_AUTHORIZED in states else SATISFIED)
        expect_status = {OPEN_TECHNICAL: None, DEFERRED_AUTHORIZED: "PASS_WITH_AUTHORIZED_LIMITATIONS",
                         SATISFIED: "PASS"}[expect_cls]
        if lane.get("classification") != expect_cls or (expect_status and lane.get("status") != expect_status):
            F.add("technical", "CROSSWALK_INVALID",
                  f"{lid} classification/status {lane.get('classification')!r}/{lane.get('status')!r} "
                  f"inconsistent with children ({expect_cls})")
            good = False
        if good:
            adjudicated.add(lid)
    fl = cw.get("guarantee_floor") or {}
    cells = docs["floor"].get("cells", [])
    counts = {"deferred_not_implemented": sum(1 for c in cells if c.get("verdict") == DEFERRED_CELL),
              "applicability": sum(1 for c in cells if c.get("verdict") == "PASS_APPLICABILITY")}
    for k, v in counts.items():
        if fl.get(k) != v:
            F.add("technical", "CROSSWALK_INVALID", f"guarantee_floor.{k}={fl.get(k)!r} but floor has {v}")
    if cw.get("deferred_register", {}).get("path") != F_DEFERRED:
        F.add("technical", "CROSSWALK_INVALID", "deferred_register must reference the single register")
    return adjudicated


def check_identity(root, F, docs):
    shas = {
        "nq": docs["nq"].get("technical_candidate_sha"),
        "floor": docs["floor"].get("technical_candidate_sha"),
        "candidate": docs["candidate"].get("technical_candidate_sha"),
        "closure": docs["closure"].get("candidate", {}).get("technical_sha"),
        "snapshot": docs["snapshot"].get("technical_candidate_sha"),
        "pr30": docs["pr30"].get("technical_candidate_sha"),
        "manifest": docs["manifest"].get("technical_candidate_sha"),
        "results": docs["results"].get("candidate", {}).get("technical_candidate_sha"),
        "qual_evidence": docs["qual"].get("technical_candidate_sha"),
    }
    ref = shas["snapshot"]
    if not is_sha1(ref):
        F.add("technical", "CANDIDATE_SHA_INVALID", f"snapshot candidate {ref!r}")
    for name, v in shas.items():
        if v != ref:
            F.add("technical", "CANDIDATE_SHA_MISMATCH", f"{name}={v!r} snapshot={ref!r}")
    heads = {"candidate": docs["candidate"].get("governance_head"),
             "pr30": docs["pr30"].get("governance_head"),
             "qual_evidence": docs["qual"].get("governance_head")}
    sh = docs["snapshot"].get("governance_head_observed")
    for name, v in heads.items():
        if v != sh:
            F.add("technical", "SNAPSHOT_IDENTITY_MISMATCH", f"governance head {name}={v!r} snapshot={sh!r}")


def check_compiler(root, F, docs):
    snap = docs["snapshot"]["compiler"] if "compiler" in docs["snapshot"] else {}
    sha, size = snap.get("sha256"), snap.get("bytes")
    if not is_sha256(sha):
        F.add("technical", "COMPILER_HASH_MISMATCH", "snapshot compiler sha256 invalid")
    declared = {
        "pr30": docs["pr30"].get("environment", {}).get("compiler_sha256"),
        "results": docs["results"].get("candidate", {}).get("compiler_sha256"),
        "results_after_run": docs["results"].get("candidate", {}).get("compiler_sha256_after_run"),
        "qual_provenance": docs["qual"].get("compiler_provenance", {}).get("sha256"),
        "qual_snapshot": docs["qual"].get("evidence", {}).get("compiler_snapshot", {}).get("sha256"),
    }
    for name, v in declared.items():
        if v != sha:
            F.add("technical", "COMPILER_HASH_MISMATCH", f"{name}={v!r} snapshot={sha!r}")
    qb = docs["qual"].get("evidence", {}).get("compiler_snapshot", {}).get("bytes")
    if qb != size:
        F.add("technical", "COMPILER_BYTES_MISMATCH", f"qualification evidence bytes={qb!r} snapshot={size!r}")

    def verify(label, path):
        if path is None or not path.is_file():
            return False
        if path.stat().st_size != size:
            F.add("technical", "COMPILER_BYTES_MISMATCH", f"{label} size {path.stat().st_size} != {size}")
        if sha256_file(path) != sha:
            F.add("technical", "COMPILER_HASH_MISMATCH", f"{label} content hash differs")
        return True

    binary = docs["nq"].get("compiler_binary")
    if not verify("compiler binary", rel_path(root, binary)):
        F.add("technical", "COMPILER_MISSING", f"binary {binary!r}")
    # The historical qualification record still names results/<sha>/inputs/logicodex; the generated binary
    # now lives in an artifact root outside the scanned tree, bound by the snapshot's artifact_copy record
    # to the same sha256/bytes. Both are verified against the identical recorded identity.
    art = snap.get("artifact_copy") or {}
    art_path = rel_path(root, art.get("path"), docs["snapshot"].get("worktree"), allow_external=True)
    if art.get("sha256") != sha or art.get("bytes") != size:
        F.add("technical", "COMPILER_HASH_MISMATCH", "artifact_copy identity differs from snapshot compiler")
    if not verify("compiler artifact copy", art_path):
        F.add("technical", "COMPILER_SNAPSHOT_MISSING", "compiler artifact copy not present")
    elif Path(os.path.abspath(art_path)).is_relative_to(Path(os.path.abspath(root))):
        F.add("technical", "ARTIFACT_PLACEMENT_INVALID", f"compiler artifact copy is inside the repo: {art_path}")
    check_results_tree_placement(root, F)


def check_results_tree_placement(root, F):
    """No generated binary may live in the scanned results tree (version-reference scanner reads raw bytes)."""
    base = root / F_RESULTS_DIR
    if not base.is_dir():
        return
    for f in base.rglob("*"):
        if f.is_file() and not f.is_symlink():
            with open(f, "rb") as fh:
                if fh.read(4) == ELF_MAGIC:
                    F.add("technical", "ARTIFACT_PLACEMENT_INVALID", f"binary inside scanned tree: {f.relative_to(root)}")


def _rebound(docs, path, hist_sha, hist_bytes, full):
    """A recorded hash may be superseded only by an explicit snapshot rebinding that keeps the historical
    hash and matches the file as it is now."""
    for r in docs["snapshot"].get("hash_rebindings", []):
        if (r.get("path") == path and r.get("historical_sha256") == hist_sha
                and r.get("historical_bytes") == hist_bytes and r.get("current_sha256") == sha256_file(full)
                and r.get("current_bytes") == full.stat().st_size and r.get("reason")):
            return True
    return False


def check_paths_and_hashes(root, F, docs):
    wt = docs["snapshot"].get("worktree")
    path_sets = {
        "candidate.components": docs["candidate"].get("components", {}),
        "pr30.documents": docs["pr30"].get("documents", {}),
        "snapshot.evidence_artifacts": docs["snapshot"].get("evidence_artifacts", {}),
    }
    for label, mapping in path_sets.items():
        for key, p in mapping.items():
            full = rel_path(root, p, wt)
            if full is None or not full.is_file():
                F.add("technical", "INTEGRITY_PATH_INVALID", f"{label}.{key}={p!r}")
    hashed = []
    for key, v in docs["qual"].get("evidence", {}).items():
        if key != "compiler_snapshot":
            hashed.append((f"qualification_evidence.{key}", v.get("path"), v.get("sha256"), v.get("bytes"), True))
    for group in ("fixtures", "build_inputs"):
        for p, v in docs["snapshot"].get(group, {}).items():
            hashed.append((f"snapshot.{group}", p, v.get("sha256"), v.get("bytes"), False))
    for label, p, sha, size, external in hashed:
        full = rel_path(root, p, wt, allow_external=external)
        if full is None or not full.is_file():
            F.add("technical", "INTEGRITY_PATH_INVALID", f"{label} {p!r}")
        elif (sha256_file(full) != sha or full.stat().st_size != size) and not _rebound(docs, p, sha, size, full):
            code = "BUILD_IDENTITY_MISMATCH" if label == "snapshot.build_inputs" else "INTEGRITY_HASH_MISMATCH"
            F.add("technical", code, f"{label} {p!r} differs from recorded hash/bytes")


def check_build_identity(root, F, docs):
    """TA-01: the LLVM actually linked by Logicodex must be in the accepted 23.1.x family and be backed by a
    hash-bound evidence record. The pin in toolchain/llvm.lock.json is not compared."""
    tc = docs["snapshot"].get("toolchain", {})
    linked = tc.get("llvm_linked_by_logicodex")
    version = linked.get("version") if isinstance(linked, dict) else None
    if not isinstance(version, str) or not LLVM_FAMILY.match(version):
        F.add("technical", "BUILD_IDENTITY_MISMATCH",
              f"linked LLVM {version!r} is missing or outside the accepted 23.1.x family")
        return
    ev = rel_path(root, linked.get("evidence_path"), docs["snapshot"].get("worktree"), allow_external=True)
    if not (ev and ev.is_file() and is_sha256(linked.get("evidence_sha256"))
            and sha256_file(ev) == linked["evidence_sha256"]):
        F.add("technical", "BUILD_IDENTITY_MISMATCH", "linked-LLVM evidence missing or hash differs")


def check_audit(root, F, docs, allow_synthetic):
    audit = docs["closure"].get("independent_audit", {})
    owner = docs["closure"].get("owner_identity")
    if audit.get("status") not in AUDIT_OK:
        F.add("audit", "AUDIT_NOT_ACCEPTED", f"audit status {audit.get('status')!r}")
        return
    prov = audit.get("provenance") or {}
    if prov.get("provider") == SYNTHETIC_PROVIDER and not allow_synthetic:
        F.add("audit", "SYNTHETIC_PROVENANCE_REJECTED", "synthetic audit record on the real path")
        return
    subj = audit.get("subject")
    if not isinstance(subj, dict):
        F.add("audit", "AUDIT_SUBJECT_MISSING", "no subject binding")
    else:
        want = {"technical_candidate_sha": docs["snapshot"].get("technical_candidate_sha"),
                "compiler_sha256": docs["snapshot"].get("compiler", {}).get("sha256"),
                "evidence_snapshot_sha256": docs["snapshot_sha256"]}
        for k, v in want.items():
            if subj.get(k) != v:
                F.add("audit", "AUDIT_SUBJECT_MISMATCH", f"{k}={subj.get(k)!r}")
    auditor = str(prov.get("auditor_id", "")).casefold()
    barred = {owner.casefold()} if owner else set()
    barred |= BUILDER_IDS
    # Historical *_reported independence flags in the D19 register are preserved evidence, not a current
    # procedural bar (OD-STAGE-B-TECHNICAL-ACCEPTANCE-RESET-01 sec. 7); the audit record's own declaration
    # and the owner/builder bar remain.
    if not auditor or prov.get("independence") != "ESTABLISHED":
        F.add("audit", "AUDIT_PROVENANCE_INVALID", "auditor or independence missing")
    elif auditor in barred:
        F.add("audit", "AUDIT_NOT_INDEPENDENT", f"auditor {auditor!r} is the owner or the builder")
    report = rel_path(root, prov.get("report_path"), docs["snapshot"].get("worktree"), allow_external=True)
    if not (report and report.is_file() and sha256_file(report) == prov.get("report_sha256")):
        F.add("audit", "AUDIT_PROVENANCE_INVALID", "audit report missing or hash differs")


def check_owner(root, F, docs, allow_synthetic):
    sig = docs["closure"].get("owner_signature")
    owner = docs["closure"].get("owner_identity")
    if sig in (None, "", "PENDING") or docs["closure"].get("owner_signature_status") == "PENDING" and not isinstance(sig, dict):
        F.add("owner", "OWNER_SIGNATURE_PENDING", "owner signature is pending")
        return
    if not isinstance(sig, dict):
        F.add("owner", "OWNER_PROVENANCE_INVALID", "owner signature is not a structured record")
        return
    prov = sig.get("provenance") or {}
    if prov.get("provider") == SYNTHETIC_PROVIDER and not allow_synthetic:
        F.add("owner", "SYNTHETIC_PROVENANCE_REJECTED", "synthetic owner record on the real path")
        return
    if not owner or sig.get("subject") != owner:
        F.add("owner", "OWNER_SUBJECT_MISMATCH", f"signed by {sig.get('subject')!r}, owner is {owner!r}")
    audit_report = (docs["closure"].get("independent_audit", {}).get("provenance") or {}).get("report_sha256")
    want = {"technical_candidate_sha": docs["snapshot"].get("technical_candidate_sha"),
            "evidence_snapshot_sha256": docs["snapshot_sha256"], "audit_report_sha256": audit_report}
    for k, v in want.items():
        if v is None or sig.get(k) != v:
            F.add("owner", "OWNER_BINDING_MISMATCH", f"{k}={sig.get(k)!r}")
    rec = rel_path(root, prov.get("record_path"), docs["snapshot"].get("worktree"))
    if not (prov.get("method") and rec and rec.is_file() and sha256_file(rec) == prov.get("record_sha256")):
        F.add("owner", "OWNER_PROVENANCE_INVALID", "owner decision record missing or hash differs")


def check_sequence(F, docs):
    pr29_closed = docs["closure"].get("status") == "CLOSED"
    claims = (docs["pr30"].get("formal_closure") is not False
              or docs["pr30_matrix"].get("formal_closure") is not False
              or str(docs["candidate"].get("pr_readiness", {}).get("PR-30", {}).get("verdict", "")).startswith("READY"))
    if claims and not pr29_closed:
        F.add("sequence", "SEQUENCE_PR30_BEFORE_PR29", "PR-30 closure/readiness claimed while PR-29 is not closed")


def evaluate(root: Path, mode: str = "normal", provider=None, current_scope_matrix=None):
    """Evaluate the tree at `root`. Legacy `mode` values apply their mutation to a fresh copy first."""
    if mode not in LEGACY_MODES:
        raise ValueError(f"unknown mode {mode!r}")
    if provider is not None and getattr(provider, "TEST_ONLY", False) is not True:
        raise TypeError("provider must declare TEST_ONLY = True")
    root = Path(root)
    if mode == "normal":
        return _evaluate(root, mode, provider, current_scope_matrix)
    with tempfile.TemporaryDirectory(prefix="closure-gate-") as tmp:
        copy = fresh_copy(root, Path(tmp) / "tree")
        LEGACY_MUTATIONS[mode](copy)
        return _evaluate(copy, mode, provider, current_scope_matrix)


def _evaluate(root, mode, provider, current_scope_matrix=None):
    F = Findings()
    docs = {}
    names = {"nq": F_NQ, "floor": F_FLOOR, "deferred": F_DEFERRED, "candidate": F_CANDIDATE,
             "closure": F_CLOSURE, "snapshot": F_SNAPSHOT, "pr30": F_PR30, "pr30_matrix": F_PR30_MATRIX,
             "manifest": "research/prototypes/mem_b_supplementary_qualification/manifest.json"}
    optional = {"crosswalk": F_CROSSWALK, "d19_decision": F_D19_DECISION, "d19_snapshot": F_D19_SNAPSHOT, "d19_register": F_D19_REGISTER}
    sha = None
    for key, rel in {**names, **optional}.items():
        try:
            docs[key] = load(root / rel)
        except (OSError, ValueError) as e:
            docs[key] = {}
            if key in names:
                F.add("technical", "RECORD_UNREADABLE", f"{rel}: {e.__class__.__name__}")
    sha = docs["snapshot"].get("technical_candidate_sha") or ""
    for key, rel in {"results": f"{F_RESULTS_DIR}{sha}/results.json",
                     "qual": f"{F_RESULTS_DIR}{sha}/qualification-evidence.json"}.items():
        try:
            docs[key] = load(root / rel)
        except (OSError, ValueError, TypeError) as e:
            docs[key] = {}
            F.add("technical", "RECORD_UNREADABLE", f"{rel}: {e.__class__.__name__}")
    try:
        docs["snapshot_sha256"] = sha256_file(root / F_SNAPSHOT)
    except OSError:
        docs["snapshot_sha256"] = None

    check_floor(root, F, docs["floor"], docs["deferred"])
    current = None
    if current_scope_matrix is not None:
        try:
            current = check_current_scope_matrix(F, load(current_scope_matrix), docs)
        except (OSError, ValueError) as e:
            F.add("technical", "CURRENT_SCOPE_MATRIX_INVALID", f"unreadable: {e.__class__.__name__}")
        if current is not None:
            for lid, st in current.items():
                if st not in LANE_PASS:
                    F.add("technical", "LANE_STATUS_NOT_PASS", f"{lid} current-scope status={st!r}")
    adjudicated = check_crosswalk(root, F, docs)
    check_lanes(root, F, docs["nq"], docs["deferred"], docs["results"], current, adjudicated)
    check_identity(root, F, docs)
    check_compiler(root, F, docs)
    check_paths_and_hashes(root, F, docs)
    check_build_identity(root, F, docs)
    check_audit(root, F, docs, provider is not None)
    check_owner(root, F, docs, provider is not None)
    check_sequence(F, docs)

    tech = not F.codes("technical")
    audit_ok = not F.codes("audit")
    eligible = tech and audit_ok and not F.codes("owner") and not F.codes("sequence")
    # Formal closure is a recorded post-approval state, not merely eligibility.
    # Synthetic providers may exercise the positive controls but can never close the real path.
    formal = (eligible and provider is None
              and docs["closure"].get("status") == "CLOSED"
              and docs["pr30"].get("formal_closure") is True)
    stages = {s: sorted(F.codes(s)) for s in ("technical", "audit", "owner", "sequence")}
    admin = sorted({i["code"] for i in F.items if i["classification"] == POST_AUDIT_ADMIN})
    return {
        "mode": mode,
        "technical_evidence_ready": tech,
        "independent_audit_accepted": audit_ok,
        "formal_closure_eligible": eligible,
        "formal_closure": formal,
        "synthetic": provider is not None,
        "current_scope_matrix": str(current_scope_matrix) if current_scope_matrix is not None else None,
        "reason_codes": F.codes(),
        "stage_reason_codes": stages,
        "open_technical": sorted({i["code"] for i in F.items if i["classification"] == OPEN_TECHNICAL}),
        "post_audit_admin": admin,
        "adjudicated_lanes": sorted(adjudicated),
        "findings": F.items,
        # legacy keys
        "readiness": eligible,
        "failures": [f"{i['code']}: {i['detail']}" for i in F.items],
        "candidate_status": docs["candidate"].get("status"),
        "audit_status": docs["closure"].get("independent_audit", {}).get("status"),
        "deferred_register_items": len(docs["deferred"].get("items", [])),
        "guarantee_floor_cells": docs["floor"].get("coverage", {}).get("recorded_cells"),
    }


# --- fresh copies and legacy-mode mutations -------------------------------------------------

COPY_TREES = ["docs", "research/prototypes/mem_b_supplementary_qualification",
              "research/prototypes/c0_corpus", "research/prototypes/m13_slice_evidence",
              "dict", "toolchain"]
COPY_FILES = ["Cargo.toml", "Cargo.lock", "examples/01c_boolean.ldx",
              "tests/cpb3_api_freeze.rs", "tests/papar_text.rs", "tests/layout_checked_arithmetic_inventory.rs"]
LINK_FILES = ["target/debug/logicodex"]  # large; symlinked, mutators must unlink before writing


def fresh_copy(root: Path, dest: Path) -> Path:
    """Copy the files the gate reads into `dest`; the compiler binary is symlinked, not copied."""
    root, dest = Path(root), Path(dest)
    for t in COPY_TREES:
        if (root / t).is_dir():
            shutil.copytree(root / t, dest / t, ignore=shutil.ignore_patterns("__pycache__", "tests"))
    for f in COPY_FILES:
        if (root / f).is_file():
            (dest / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(root / f, dest / f)
    for f in LINK_FILES:
        if (root / f).is_file():
            (dest / f).parent.mkdir(parents=True, exist_ok=True)
            os.symlink((root / f).resolve(), dest / f)
    return dest


def edit_json(path: Path, fn):
    data = json.loads(path.read_text())
    fn(data)
    path.write_text(json.dumps(data, indent=2) + "\n")


def _lane_status(lane, status):
    def fn(d):
        for l in d["lanes"]:
            if l["id"] == lane:
                l["verdict"] = status
        d["supplementary_harness"]["lane_statuses"][lane] = status
    return fn


LEGACY_MUTATIONS = {
    "normal": lambda r: None,
    "missing-mandatory": lambda r: edit_json(r / F_NQ, _lane_status("NQ-01", "NOT_TESTED")),
    "unresolved-mandatory": lambda r: edit_json(r / F_NQ, _lane_status("NQ-04", "BLOCKED")),
    "unauthorized-deferral": lambda r: edit_json(r / F_DEFERRED, lambda d: d.update(items=[])),
    "missing-audit": lambda r: edit_json(r / F_CLOSURE, lambda d: d["independent_audit"].update(status="PENDING")),
}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo-root", type=Path, default=Path(__file__).resolve().parents[3])
    ap.add_argument("--mode", choices=LEGACY_MODES, default="normal")
    ap.add_argument("--json-out", type=Path)
    ap.add_argument("--current-scope-matrix", type=Path,
                    help="validated current-scope NQ matrix; supersedes historical supplementary lane results")
    args = ap.parse_args()
    result = evaluate(args.repo_root.resolve(), args.mode, current_scope_matrix=args.current_scope_matrix)
    text = json.dumps(result, indent=2, sort_keys=True) + "\n"
    if args.json_out:
        args.json_out.write_text(text)
    print(text, end="")
    # Normal reports the real state. Negative controls must reject eligibility and closure.
    if args.mode == "normal":
        return 0
    return 1 if not result["formal_closure_eligible"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
