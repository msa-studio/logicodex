"""Raw evidence index for R5, built from merged R2/R3/R4 host-reference outputs.

HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION. The sibling runners
are executed as subprocesses and their JSON stdout is used only as a snapshot;
nothing is imported from them and nothing is re-interpreted as native evidence.
"""
import ast
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(HERE)
ROOT = os.path.dirname(os.path.dirname(PROTO))
REL = "research/prototypes/"

R2 = REL + "common_controls/"
MM = REL + "memory_models/"
R3 = REL + "falsification_m13_m14_m15/"
R4 = REL + "compatibility_matrix/"

SOURCES = {
    "R2_common_controls": (R2, "runner.py", "tests/test_common_controls.py"),
    "memory_models_prototype": (MM, "run_comparison.py", "tests/test_memory_models.py"),
    "R3_falsification": (R3, "falsify_runner.py", "tests/test_falsification.py"),
    "R4_compatibility_matrix": (R4, "runner.py", "tests/test_compat_matrix.py"),
}
R2_DOMAIN_FILE = {"bounds": "bounds.py", "failure": "failure.py",
                  "initialization": "initialization.py", "layout": "target_layout.py"}
R3_EXPERIMENT_FILE = {"F1": "f1_mvs_copy.py", "F2": "f2_affine.py", "F3": "f3_refs.py",
                      "F5": "f5_generations.py", "F6": "f6_refcount.py", "F8": "f8_boundaries.py"}


def run_snapshot(rel_dir, runner):
    path = os.path.join(ROOT, rel_dir, runner)
    proc = subprocess.run([sys.executable, "-B", path], capture_output=True, text=True,
                          cwd=ROOT, check=False)
    if proc.returncode != 0:
        raise RuntimeError("%s exited %d" % (rel_dir + runner, proc.returncode))
    return json.loads(proc.stdout)


def count_tests(rel_path):
    with open(os.path.join(ROOT, rel_path), encoding="utf-8") as fh:
        tree = ast.parse(fh.read())
    return sum(1 for cls in ast.walk(tree) if isinstance(cls, ast.ClassDef)
               for fn in cls.body
               if isinstance(fn, ast.FunctionDef) and fn.name.startswith("test"))


def _src(name, extra):
    rel_dir, runner, tests = SOURCES[name]
    base = {"runner_path": rel_dir + runner, "test_file": rel_dir + tests,
            "test_count": count_tests(rel_dir + tests), "test_count_method": "static count of test* methods in TestCase classes"}
    base.update(extra)
    return base


def build_index(snapshots=None):
    """Return (index, catalog); catalog maps every scenario/row id to its source path."""
    if snapshots is None:
        snapshots = {n: run_snapshot(v[0], v[1]) for n, v in SOURCES.items()}
    catalog = {}

    r2 = snapshots["R2_common_controls"]
    r2_rows = []
    by_domain = {}
    for r in r2["results"]:
        path = R2 + R2_DOMAIN_FILE[r["domain"]]
        catalog[r["scenario"]] = path
        by_domain[r["domain"]] = by_domain.get(r["domain"], 0) + 1
        r2_rows.append({"id": r["scenario"], "domain": r["domain"], "match": r["match"],
                        "source_path": path, "criteria": sorted(r["criteria"]),
                        "target": r["target"]})
    r2_rows.sort(key=lambda x: (x["id"], x["target"]))

    mm = snapshots["memory_models_prototype"]
    mm_rows = []
    for s in mm["scenarios"]:
        catalog[s["id"]] = MM + "mmproto/corpus.py"
        mm_rows.append({"id": s["id"], "criteria": sorted(s["criteria"]),
                        "models_differ": s["models_differ"], "source_path": MM + "mmproto/corpus.py",
                        "categories": {m: s["results"][m]["category"] for m in sorted(s["results"])},
                        "matches_expectation": {m: s["results"][m]["matches_expectation"]
                                                for m in sorted(s["results"])}})
    mm_rows.sort(key=lambda x: x["id"])

    r3 = snapshots["R3_falsification"]
    r3_rows = []
    for r in r3["results"]:
        path = R3 + R3_EXPERIMENT_FILE[r["experiment"]]
        catalog[r["scenario"]] = path
        r3_rows.append({"id": r["scenario"], "experiment": r["experiment"], "outcome": r["outcome"],
                        "match": r["match"], "source_path": path, "criteria": sorted(r["criteria"])})
    r3_rows.sort(key=lambda x: x["id"])

    r4 = snapshots["R4_compatibility_matrix"]
    r4_rows = []
    for r in r4["rows"]:
        catalog[r["id"]] = R4 + "matrix.py"
        r4_rows.append({"id": r["id"], "observed_host_status": r["observed_host_status"],
                        "mechanisms": sorted(r["mechanisms"]), "source_path": R4 + "matrix.py",
                        "observed_scenario_ids": sorted(o["scenario"] for o in r["observed_scenarios"]),
                        "evidence_source": sorted(r["evidence_source"])})
    r4_rows.sort(key=lambda x: x["id"])

    index = {
        "R2_common_controls": _src("R2_common_controls", {
            "scenario_count": len(r2_rows), "scenario_count_by_domain": by_domain,
            "matched": r2["summary"]["matched"], "mismatched_count": len(r2["summary"]["mismatched"]),
            "failure_model": r2["failure_model"], "open_decisions": r2["open_decisions"],
            "not_claimed": sorted(r2["not_claimed"]), "scenarios": r2_rows}),
        "memory_models_prototype": _src("memory_models_prototype", {
            "scenario_count": mm["summary"]["scenario_count"], "unexpected_count": mm["summary"]["unexpected_count"],
            "differing_scenarios": sorted(mm["summary"]["differing_scenarios"]),
            "non_claims": sorted(mm["non_claims"]), "scenarios": mm_rows}),
        "R3_falsification": _src("R3_falsification", {
            "scenario_count": r3["scenario_counts"]["total"],
            "scenario_count_by_experiment": r3["scenario_counts"]["by_experiment"],
            "matched": r3["summary"]["matched"], "mismatched_count": len(r3["summary"]["mismatched"]),
            "falsification_status": {k: {"finding": v["finding"], "status": v["status"]}
                                     for k, v in r3["falsification_status"].items()},
            "outcome_classifications": r3["outcome_classifications"],
            "not_tested": sorted(r3["not_tested"]), "not_claimed": sorted(r3["not_claimed"]),
            "scenarios": r3_rows}),
        "R4_compatibility_matrix": _src("R4_compatibility_matrix", {
            "baseline": r4["baseline"], "row_count": len(r4_rows),
            "status_counts": r4["status_counts"], "not_claimed": sorted(r4["not_claimed"]),
            "rows": r4_rows}),
    }
    return index, catalog
