"""Comparative runner: identical scenarios against M13/M14/M15, JSON output."""
import json

from . import EVIDENCE_CLASSES
from .contract import MemoryFailure
from .corpus import CORPUS
from .policies import PROFILES, make_policy

MODELS = ("M13", "M14", "M15")
BASELINE_HEAD = "323c8798ef1ee005d6741c2731de2d97c50fe00d"
NON_CLAIMS = (
    "no model is selected, scored, ranked, or declared passing",
    "not native Logicodex execution; not production code",
    "category names are prototype-local, not registered diagnostic identities",
    "STATIC_ANALOG phase is a host simulation, not a real static analysis",
)


def run_scenario(model, scenario):
    policy = make_policy(model)
    for i, (op, *args) in enumerate(scenario.steps):
        try:
            if op == "expect":
                real_op, *rest, want = args
                got = getattr(policy, real_op)(*rest)
                if got != want:
                    return {"status": "ASSERTION_FAILED", "step": i, "category": None,
                            "phase": None, "detail": f"{real_op}{tuple(rest)} -> {got!r}, want {want!r}"}
            else:
                getattr(policy, op)(*args)
        except MemoryFailure as f:
            return {"status": "FAILED", "step": i, "category": f.category.value,
                    "phase": f.phase.value, "detail": f.detail}
    return {"status": "OK", "step": None, "category": None, "phase": None, "detail": ""}


def _matches(result, expected):
    if expected is None:
        return result["status"] == "OK"
    step, cat = expected
    return (result["status"] == "FAILED" and result["step"] == step
            and result["category"] == cat.value)


def run_all(corpus=CORPUS):
    scenarios, unexpected = [], []
    for sc in corpus:
        results = {}
        for m in MODELS:
            res = run_scenario(m, sc)
            exp = sc.expect[m]
            res["expected"] = None if exp is None else {"step": exp[0], "category": exp[1].value}
            res["matches_expectation"] = _matches(res, exp)
            if not res["matches_expectation"]:
                unexpected.append({"scenario": sc.id, "model": m, "result": dict(res)})
            results[m] = res
        sigs = {(r["status"], r["step"], r["category"]) for r in results.values()}
        scenarios.append({"id": sc.id, "title": sc.title, "criteria": list(sc.criteria),
                          "models_differ": len(sigs) > 1, "results": results})
    return {
        "schema": "logicodex.memory_models.comparison/1",
        "evidence_classes": list(EVIDENCE_CLASSES),
        "baseline_head": BASELINE_HEAD,
        "non_claims": list(NON_CLAIMS),
        "models": {m: {"capabilities": make_policy(m).capabilities()} for m in MODELS},
        "scenarios": scenarios,
        "summary": {
            "scenario_count": len(scenarios),
            "differing_scenarios": [s["id"] for s in scenarios if s["models_differ"]],
            "unexpected_count": len(unexpected),
        },
        "unexpected": unexpected,
    }


def dumps(report):
    return json.dumps(report, indent=2, sort_keys=True) + "\n"
