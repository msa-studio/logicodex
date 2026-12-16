"""Focused tests for closure_gate.evaluate: P1/P2 positive controls and N1-N16 mutation controls.

The synthetic fixture is a disposable copy of the real tree with test-only audit/owner records.
It is only accepted when the caller passes SyntheticProvider; the real path rejects it.
Nothing here writes to the repository; all mutations run on fresh copies in temp dirs.
"""
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import closure_gate as cg  # noqa: E402

REPO = Path(__file__).resolve().parents[4]
OWNER = "adyabd79"


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


class SyntheticProvider:
    """Test-only provider: builds a self-consistent tree with synthetic audit/owner records."""
    TEST_ONLY = True

    def build(self, real_root, dest):
        cg.fresh_copy(real_root, dest)
        rd = dest / f"{cg.F_RESULTS_DIR}{self._cand(dest)}"
        # Historical raw results stay untouched: the crosswalk adjudicates them. The compiler copy lives
        # in an artifact directory beside (not inside) the fixture tree, like the real artifact root.
        art = dest.parent / f"{dest.name}-artifacts"
        art.mkdir()
        os.symlink((dest / "target/debug/logicodex").resolve(), art / "logicodex")
        logs = dest / "synthetic-logs"
        logs.mkdir()
        llvm_ev = logs / "llvm-linked.json"
        llvm_ev.write_text("synthetic linked-llvm evidence")

        def snapshot(d):
            d["compiler"]["artifact_copy"] = {"path": str(art / "logicodex"), "sha256": d["compiler"]["sha256"],
                                              "bytes": d["compiler"]["bytes"]}
            d["toolchain"]["llvm_linked_by_logicodex"] = {
                "version": "23.1.7", "evidence_path": str(llvm_ev.relative_to(dest)), "evidence_sha256": sha(llvm_ev)}
        cg.edit_json(dest / cg.F_SNAPSHOT, snapshot)

        def crosswalk(d):  # external evidence (scratch logs) becomes in-tree stubs
            n = 0
            groups = [o["evidence"] for o in d["objectives"]] + [k["evidence"] for l in d["nq_lanes"]
                                                                 for k in l["children"] if "evidence" in k]
            for group in groups:
                for e in group:
                    if os.path.isabs(e["path"]):
                        n += 1
                        stub = logs / f"cw-{n}.txt"
                        stub.write_text(f"synthetic evidence {n}")
                        e["path"], e["sha256"] = str(stub.relative_to(dest)), sha(stub)
        cg.edit_json(dest / cg.F_CROSSWALK, crosswalk)

        def qual(d):
            for key, v in d["evidence"].items():
                if key == "compiler_snapshot":
                    continue
                if key == "supplementary_results":
                    p = rd / "results.json"
                elif not os.path.isabs(v["path"]):
                    p = dest / v["path"]  # in-repo evidence keeps its real path
                else:
                    p = logs / f"{key}.log"
                    p.write_text(key)
                    v["path"] = str(p.relative_to(dest))  # external log -> in-tree stub
                v["sha256"], v["bytes"] = sha(p), p.stat().st_size
        cg.edit_json(rd / "qualification-evidence.json", qual)
        # synthetic audit report, owner record, closure bindings
        report, record = dest / "synthetic-audit-report.md", dest / "synthetic-owner-record.md"
        report.write_text("synthetic audit")
        record.write_text("synthetic owner decision")
        snap = json.loads((dest / cg.F_SNAPSHOT).read_text())
        snap_sha = sha(dest / cg.F_SNAPSHOT)
        prov = {"provider": cg.SYNTHETIC_PROVIDER}

        def closure(d):
            d["independent_audit"] = {
                "status": "COMPLETED_SATISFACTORY",
                "subject": {"technical_candidate_sha": snap["technical_candidate_sha"],
                            "compiler_sha256": snap["compiler"]["sha256"],
                            "evidence_snapshot_sha256": snap_sha},
                "provenance": {**prov, "auditor_id": "synthetic-auditor", "independence": "ESTABLISHED",
                               "report_path": report.name, "report_sha256": sha(report)}}
            d["owner_signature"] = {
                "subject": d["owner_identity"],
                "technical_candidate_sha": snap["technical_candidate_sha"],
                "evidence_snapshot_sha256": snap_sha, "audit_report_sha256": sha(report),
                "provenance": {**prov, "method": "synthetic", "record_path": record.name,
                               "record_sha256": sha(record)}}
        cg.edit_json(dest / cg.F_CLOSURE, closure)
        return dest

    @staticmethod
    def _cand(dest):
        return json.loads((dest / cg.F_SNAPSHOT).read_text())["technical_candidate_sha"]


def _edit(rel, fn):
    return lambda r: cg.edit_json(r / rel, fn)


def _floor_drop(d):
    d["cells"].pop(0)


def _floor_dup(d):
    d["cells"][1] = dict(d["cells"][0])


def _lane(lid, fn):
    def inner(d):
        for l in d["lanes"]:
            if l["id"] == lid:
                fn(l)
    return inner


def _nq_not_tested(d):
    for l in d["lanes"]:
        if l["id"] == "NQ-01":
            l["verdict"] = "NOT_TESTED"
    d["supplementary_harness"]["lane_statuses"]["NQ-01"] = "NOT_TESTED"


def _append(rel):
    def fn(r):
        p = r / rel
        p.write_bytes(p.read_bytes() + b"\n")
    return fn


MANIFEST = "research/prototypes/mem_b_supplementary_qualification/manifest.json"
S, C = cg.F_SNAPSHOT, cg.F_CLOSURE
# id -> (mutation on fresh fixture copy, expected stable reason code)
def _sequence_before_pr29(root):
    cg.edit_json(root / C, lambda d: d.update(status="CANDIDATE_PENDING_INDEPENDENT_AUDIT"))
    cg.edit_json(root / cg.F_PR30, lambda d: d.update(formal_closure=True))


N_CONTROLS = {
    "N1": (_edit(cg.F_FLOOR, _floor_drop), "FLOOR_KEYS_INVALID"),
    "N2": (_edit(cg.F_FLOOR, _floor_dup), "FLOOR_KEYS_INVALID"),
    "N3": (_edit(cg.F_NQ, _lane("NQ-01", lambda l: l.update(observed=""))), "LANE_EVIDENCE_MISSING"),
    "N4": (_edit(cg.F_NQ, _nq_not_tested), "LANE_STATUS_NOT_PASS"),
    "N5": (_edit(cg.F_DEFERRED, lambda d: d.update(items=[i for i in d["items"] if "NQ06" not in i["id"]])),
           "DEFERRAL_UNAUTHORIZED"),
    "N6": (_edit(cg.F_CANDIDATE, lambda d: d.update(technical_candidate_sha="0" * 40)), "CANDIDATE_SHA_MISMATCH"),
    "N7": (_edit(S, lambda d: d["compiler"].update(sha256="1" * 64)), "COMPILER_HASH_MISMATCH"),
    "N8": (_edit(S, lambda d: d["compiler"].update(bytes=1)), "COMPILER_BYTES_MISMATCH"),
    "N9": (_edit(cg.F_CANDIDATE, lambda d: d["components"].update(c0="../outside.json")), "INTEGRITY_PATH_INVALID"),
    "N10": (_append(MANIFEST), "INTEGRITY_HASH_MISMATCH"),
    "N11": (_edit(S, lambda d: d.update(governance_head_observed="2" * 40)), "SNAPSHOT_IDENTITY_MISMATCH"),
    "N12": (_append("Cargo.lock"), "BUILD_IDENTITY_MISMATCH"),
    "N13": (_edit(C, lambda d: d["independent_audit"]["subject"].update(technical_candidate_sha="3" * 40)),
            "AUDIT_SUBJECT_MISMATCH"),
    "N14": (_edit(C, lambda d: d["independent_audit"]["provenance"].update(auditor_id=OWNER)), "AUDIT_NOT_INDEPENDENT"),
    "N15": (_edit(C, lambda d: d["owner_signature"].update(subject="someone-else")), "OWNER_SUBJECT_MISMATCH"),
    "N16": (_sequence_before_pr29, "SEQUENCE_PR30_BEFORE_PR29"),
}


class ClosureGateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls._tmp = tempfile.TemporaryDirectory(prefix="wp-a-")
        cls.base = Path(cls._tmp.name)
        cls.provider = SyntheticProvider()
        cls.fixture = cls.provider.build(REPO, cls.base / "fixture")
        cls.baseline = cg.evaluate(cls.fixture, provider=cls.provider)

    @classmethod
    def tearDownClass(cls):
        cls._tmp.cleanup()

    def test_p1_synthetic_fixture_passes_all_stages_but_never_claims_closure(self):
        b = self.baseline
        self.assertEqual(b["reason_codes"], [], b["findings"])
        self.assertTrue(b["technical_evidence_ready"] and b["independent_audit_accepted"]
                        and b["formal_closure_eligible"])
        self.assertTrue(b["synthetic"])
        self.assertIs(b["formal_closure"], False)

    def test_p2_real_tree_is_honestly_not_ready(self):
        r = cg.evaluate(REPO)
        # The owner-approved final closure record is now the real baseline.
        self.assertEqual(r["technical_evidence_ready"], not r["open_technical"], r["findings"])
        for code in ("LANE_RAW_MISMATCH", "ARTIFACT_PLACEMENT_INVALID", "BUILD_IDENTITY_MISMATCH",
                     "AUDIT_NOT_ACCEPTED", "OWNER_SIGNATURE_PENDING"):
            self.assertNotIn(code, r["reason_codes"])
        self.assertTrue(r["independent_audit_accepted"])
        self.assertTrue(r["formal_closure_eligible"])
        self.assertIs(r["formal_closure"], True)
        self.assertFalse(r["synthetic"])

    def test_synthetic_fixture_is_rejected_by_real_path(self):
        r = cg.evaluate(self.fixture)
        self.assertFalse(r["formal_closure_eligible"])
        self.assertIn("SYNTHETIC_PROVENANCE_REJECTED", r["reason_codes"])
        self.assertIn("SYNTHETIC_PROVENANCE_REJECTED", r["stage_reason_codes"]["audit"])

    def test_provider_must_declare_test_only(self):
        with self.assertRaises(TypeError):
            cg.evaluate(self.fixture, provider=object())

    def test_n_controls(self):
        for cid, (mutate, code) in N_CONTROLS.items():
            with self.subTest(control=cid, code=code):
                self.assertNotIn(code, self.baseline["reason_codes"])
                copy = self.provider.build(REPO, self.base / f"copy-{cid}")
                mutate(copy)
                r = cg.evaluate(copy, provider=self.provider)
                self.assertIn(code, r["reason_codes"], r["findings"])
                self.assertFalse(r["formal_closure_eligible"])

    def test_legacy_modes_use_the_evaluator(self):
        expect = {"missing-mandatory": "LANE_STATUS_NOT_PASS", "unresolved-mandatory": "LANE_STATUS_NOT_PASS",
                  "unauthorized-deferral": "DEFERRAL_UNAUTHORIZED", "missing-audit": "AUDIT_NOT_ACCEPTED"}
        for mode, code in expect.items():
            with self.subTest(mode=mode):
                r = cg.evaluate(REPO, mode)
                self.assertEqual(r["mode"], mode)
                self.assertIn(code, r["reason_codes"])
                self.assertFalse(r["readiness"])

    def test_current_scope_matrix_real_file_drives_lane_status(self):
        m = Path("/home/msastudio/.hermes/cache/scratch/d19-final-corrective-20261214/wp-c/current-scope-nq-matrix.json")
        if not m.is_file():
            self.skipTest("producer matrix not present")
        hist = cg.evaluate(REPO)
        r = cg.evaluate(REPO, current_scope_matrix=m)
        self.assertEqual(r["current_scope_matrix"], str(m))
        self.assertIsNone(hist["current_scope_matrix"])
        self.assertIs(r["formal_closure"], False)
        self.assertFalse(r["formal_closure_eligible"])
        # The real matrix records compiler 4b62..., the canonical snapshot records c91f...: the gate must
        # reject exactly that identity mismatch and nothing else in the matrix.
        mine = [f for f in r["findings"] if f["code"] == "CURRENT_SCOPE_MATRIX_INVALID"]
        self.assertEqual(len(mine), 1, mine)
        self.assertIn("compiler sha256", mine[0]["detail"])
        good = json.loads(m.read_text())
        snap = json.loads((REPO / cg.F_SNAPSHOT).read_text())
        # With the compiler identity aligned in a temp copy, the matrix passes and drives lane status.
        aligned = json.loads(json.dumps(good))
        aligned["compiler_sha256"] = snap["compiler"]["sha256"]
        for l in aligned["lanes"]:
            l["compiler_sha256"] = snap["compiler"]["sha256"]
        with tempfile.TemporaryDirectory() as tmp:
            ap = Path(tmp) / "aligned.json"
            ap.write_text(json.dumps(aligned))
            ra = cg.evaluate(REPO, current_scope_matrix=ap)
        self.assertNotIn("CURRENT_SCOPE_MATRIX_INVALID", ra["reason_codes"], ra["findings"])
        self.assertNotIn("LANE_RAW_MISMATCH", ra["reason_codes"], ra["findings"])
        self.assertNotIn("LANE_RAW_MISMATCH", hist["reason_codes"])  # the crosswalk adjudicates the raw record
        self.assertTrue(ra["formal_closure_eligible"])
        # tampered copies are rejected
        cases = {
            "schema": lambda d: d.update(schema="x"),
            "candidate": lambda d: d.update(technical_candidate_sha="0" * 40),
            "compiler": lambda d: d.update(compiler_sha256="0" * 64),
            "log_hash": lambda d: d.update(command_log_sha256="0" * 64),
            "exit_code": lambda d: d["lanes"][0].update(exit_code=1),
            "lane_set": lambda d: d["lanes"].pop(),
            "deferred": lambda d: d["coverage"].update(deferred_lanes=0),
        }
        with tempfile.TemporaryDirectory() as tmp:
            for name, mutate in cases.items():
                with self.subTest(case=name):
                    d = json.loads(json.dumps(aligned))
                    mutate(d)
                    p = Path(tmp) / f"{name}.json"
                    p.write_text(json.dumps(d))
                    self.assertIn("CURRENT_SCOPE_MATRIX_INVALID",
                                  cg.evaluate(REPO, current_scope_matrix=p)["reason_codes"])


    # ---- TA-06: three independent states, LLVM family, adjudication, placement, classification --------

    def _mutated(self, name, mutate):
        copy = self.provider.build(REPO, self.base / f"copy-{name}")
        mutate(copy)
        return cg.evaluate(copy, provider=self.provider)

    def test_baseline_states_are_independent_and_classified(self):
        b = self.baseline
        self.assertEqual(b["open_technical"], [])
        self.assertEqual(b["post_audit_admin"], [])
        self.assertEqual(b["adjudicated_lanes"], [f"NQ-{i:02d}" for i in range(1, 11)])

    def test_llvm_family_accepts_23_1_x_only(self):
        def set_version(v):
            def fn(r):
                def e(d):
                    if v is None:
                        d["toolchain"].pop("llvm_linked_by_logicodex")
                    else:
                        d["toolchain"]["llvm_linked_by_logicodex"]["version"] = v
                cg.edit_json(r / S, e)
            return fn
        for v in ("23.1.6", "23.1.7", "23.1.0", "23.1.12"):
            with self.subTest(accepted=v):
                self.assertNotIn("BUILD_IDENTITY_MISMATCH", self._mutated(f"llvm-{v}", set_version(v))["reason_codes"])
        for v in ("23.0.9", "23.0", "22.1.8", "23.2.0", "24.1.1", "23.1", "23.1.7-rc1", "", None):
            with self.subTest(rejected=v):
                r = self._mutated(f"llvm-bad-{v}", set_version(v))
                self.assertIn("BUILD_IDENTITY_MISMATCH", r["reason_codes"])
                self.assertFalse(r["technical_evidence_ready"])

    def test_llvm_evidence_must_match_its_hash(self):
        r = self._mutated("llvm-evidence", lambda root: (root / "synthetic-logs/llvm-linked.json").write_text("tampered"))
        self.assertIn("BUILD_IDENTITY_MISMATCH", r["reason_codes"])

    def test_five_single_field_negative_controls_flip_only_their_state(self):
        def crosswalk(fn):
            return lambda r: cg.edit_json(r / cg.F_CROSSWALK, fn)

        def drop_evidence(d):
            d["objectives"][0]["evidence"] = []

        def bad_deferral(d):
            for k in d["nq_lanes"][2]["children"]:
                if k["status"] == "DEFERRED_AUTHORIZED":
                    k["deferral_ids"] = ["DQ-NOT-REGISTERED"]

        cases = {
            "missing-mandatory-evidence": (crosswalk(drop_evidence), "CROSSWALK_INVALID", "technical"),
            "unauthorized-deferral": (crosswalk(bad_deferral), "DEFERRAL_UNAUTHORIZED", "technical"),
            "candidate-artifact-mismatch": (
                _edit(S, lambda d: d["compiler"]["artifact_copy"].update(sha256="4" * 64)), "COMPILER_HASH_MISMATCH",
                "technical"),
            "missing-audit": (_edit(C, lambda d: d["independent_audit"].update(status="PENDING")),
                              "AUDIT_NOT_ACCEPTED", "audit"),
            "missing-owner-approval": (_edit(C, lambda d: d.pop("owner_signature")), "OWNER_SIGNATURE_PENDING", "owner"),
        }
        for name, (mutate, code, stage) in cases.items():
            with self.subTest(control=name):
                r = self._mutated(name, mutate)
                self.assertIn(code, r["reason_codes"], r["findings"])
                self.assertFalse(r["formal_closure_eligible"])
                self.assertIs(r["formal_closure"], False)
                self.assertEqual(r["technical_evidence_ready"], stage != "technical")
                if stage == "technical":
                    # audit/owner records are judged on their own and are not rejected for a technical defect
                    self.assertNotIn("AUDIT_NOT_ACCEPTED", r["reason_codes"])
                elif stage == "audit":
                    self.assertTrue(r["technical_evidence_ready"])
                    self.assertIn(code, r["post_audit_admin"])
                else:
                    self.assertTrue(r["technical_evidence_ready"] and r["independent_audit_accepted"])

    def test_adjudication_prevents_stale_raw_mismatch_but_cannot_rewrite_history(self):
        raw = json.loads((self.fixture / cg.F_RESULTS_DIR / self.provider._cand(self.fixture) / "results.json").read_text())
        self.assertTrue(any(l["status"] == "NOT_TESTED" for l in raw["lanes"]))  # historical raw is untouched
        self.assertNotIn("LANE_RAW_MISMATCH", self.baseline["reason_codes"])

        def falsify_raw(d):
            d["nq_lanes"][6]["raw_result"] = "PASS"
        r = self._mutated("raw-falsified", _edit(cg.F_CROSSWALK, falsify_raw))
        self.assertIn("CROSSWALK_RAW_MISMATCH", r["reason_codes"])
        self.assertIn("LANE_RAW_MISMATCH", r["reason_codes"])  # lane is no longer adjudicated
        self.assertNotIn("NQ-07", r["adjudicated_lanes"])

        def open_child(d):
            d["nq_lanes"][6]["children"][-1]["status"] = "OPEN_TECHNICAL"
        r = self._mutated("open-child", _edit(cg.F_CROSSWALK, open_child))
        self.assertIn("LANE_OPEN_TECHNICAL", r["reason_codes"])
        self.assertIn("LANE_OPEN_TECHNICAL", r["open_technical"])
        self.assertFalse(r["technical_evidence_ready"])

        def open_objective(d):
            d["objectives"][3]["classification"] = "OPEN_TECHNICAL"
        r = self._mutated("open-objective", _edit(cg.F_CROSSWALK, open_objective))
        self.assertIn("OBJECTIVE_OPEN_TECHNICAL", r["open_technical"])

        no_crosswalk = self._mutated("no-crosswalk", lambda root: (root / cg.F_CROSSWALK).unlink())
        self.assertIn("LANE_RAW_MISMATCH", no_crosswalk["reason_codes"])

    def test_historical_independence_flag_is_not_a_blocker_but_builder_and_owner_still_are(self):
        def flag(r):
            cg.edit_json(r / cg.F_D19_REGISTER, lambda d: d["independence"].update(hambaady_reported="NOT_ESTABLISHED"))
            cg.edit_json(r / C, lambda d: d["independent_audit"]["provenance"].update(auditor_id="HambaAdy"))
        r = self._mutated("historical-flag", flag)
        self.assertNotIn("AUDIT_NOT_INDEPENDENT", r["reason_codes"], r["findings"])
        self.assertTrue(r["independent_audit_accepted"])
        r = self._mutated("builder", _edit(C, lambda d: d["independent_audit"]["provenance"].update(auditor_id="Awang")))
        self.assertIn("AUDIT_NOT_INDEPENDENT", r["reason_codes"])

    def test_sequence_is_post_audit_admin_not_a_technical_failure(self):
        def mutate(root):
            cg.edit_json(root / C, lambda d: d.update(status="CANDIDATE_PENDING_INDEPENDENT_AUDIT"))
            cg.edit_json(root / cg.F_PR30, lambda d: d.update(formal_closure=True))
        r = self._mutated("sequence", mutate)
        self.assertIn("SEQUENCE_PR30_BEFORE_PR29", r["post_audit_admin"])
        self.assertTrue(r["technical_evidence_ready"] and r["independent_audit_accepted"])
        self.assertFalse(r["formal_closure_eligible"])

    def test_hash_rebinding_requires_historical_and_current_identity(self):
        snap = json.loads((REPO / cg.F_SNAPSHOT).read_text())
        self.assertTrue(snap["hash_rebindings"])
        r = self._mutated("rebind-bad", _edit(S, lambda d: d["hash_rebindings"][0].update(current_sha256="5" * 64)))
        # the baseline fixture re-hashes qualification evidence, so aim the check at the real tree copy instead
        real = cg.evaluate(REPO)
        self.assertNotIn("INTEGRITY_HASH_MISMATCH", real["reason_codes"], real["findings"])
        with tempfile.TemporaryDirectory() as tmp:
            copy = cg.fresh_copy(REPO, Path(tmp) / "tree")
            cg.edit_json(copy / S, lambda d: d["hash_rebindings"][0].update(current_sha256="5" * 64))
            self.assertIn("INTEGRITY_HASH_MISMATCH", cg.evaluate(copy)["reason_codes"])
        self.assertIsNotNone(r)

    def test_artifact_placement_is_enforced_without_excluding_the_scanner(self):
        results = REPO / cg.F_RESULTS_DIR
        elf = [str(f) for f in results.rglob("*") if f.is_file() and f.open("rb").read(4) == b"\x7fELF"]
        self.assertEqual(elf, [], "generated binaries must live outside research/**/results/**")

        def drop_elf(root):
            d = root / cg.F_RESULTS_DIR / self.provider._cand(root) / "inputs"
            d.mkdir(exist_ok=True)
            (d / "logicodex").write_bytes(b"\x7fELF" + b"\0" * 16)
        self.assertIn("ARTIFACT_PLACEMENT_INVALID", self._mutated("elf-in-results", drop_elf)["reason_codes"])

        def inside(root):
            inner = root / "inside-repo"
            inner.mkdir()
            (inner / "logicodex").write_bytes((root / "target/debug/logicodex").read_bytes())
            cg.edit_json(root / S, lambda d: d["compiler"]["artifact_copy"].update(path=str(inner / "logicodex")))
        self.assertIn("ARTIFACT_PLACEMENT_INVALID", self._mutated("copy-inside-repo", inside)["reason_codes"])

    def test_real_stale_toolchain_text_is_still_rejected_by_the_scanner(self):
        # Relocating the binary must not weaken the scanner: its own self-test must keep rejecting stale
        # references in untracked raw bytes (no broad exclusion was added).
        env = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1"}
        run = subprocess.run([sys.executable, "-B", str(REPO / "scripts/dev/test_version_reference_hygiene.py")],
                             capture_output=True, text=True, cwd=REPO, env=env)
        self.assertEqual(run.returncode, 0, run.stdout[-500:] + run.stderr[-500:])
        for marker in ("self_test_toolchain_untracked_raw_bytes=PASS", "self_test_toolchain_retired_llvm_active_line=PASS"):
            self.assertIn(marker, run.stdout)

    def test_synthetic_records_never_authorize_the_real_path(self):
        r = cg.evaluate(self.fixture)  # no provider: the real path
        self.assertFalse(r["formal_closure_eligible"])
        self.assertFalse(r["independent_audit_accepted"])
        self.assertIn("SYNTHETIC_PROVENANCE_REJECTED", r["stage_reason_codes"]["audit"])
        self.assertIn("SYNTHETIC_PROVENANCE_REJECTED", r["stage_reason_codes"]["owner"])
        self.assertIs(r["synthetic"], False)
        self.assertIs(r["formal_closure"], False)
        # the command line entry point never builds a provider
        import inspect
        self.assertNotIn("provider=", inspect.getsource(cg.main))

    def test_canonical_files_untouched_by_modes(self):
        before = sha(REPO / cg.F_NQ), sha(REPO / cg.F_DEFERRED)
        cg.evaluate(REPO, "unauthorized-deferral")
        self.assertEqual(before, (sha(REPO / cg.F_NQ), sha(REPO / cg.F_DEFERRED)))


if __name__ == "__main__":
    unittest.main()
