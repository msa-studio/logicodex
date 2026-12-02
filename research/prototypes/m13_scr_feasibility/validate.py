#!/usr/bin/env python3
"""Validate the M13 SCR feasibility manifest and README (standard library only)."""
import json, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SCHEMA = "m13-scr-feasibility/1"
STATUS = "BLOCKED_PENDING_REFERENCE_SYNTAX_AND_HIR"
REQUIRED_BLOCKERS = {
    "B1_NO_REFERENCE_SURFACE_SYNTAX",
    "B2_NO_REFERENCE_TYPE_IN_AST_HIR",
    "B3_ADDRESS_OF_DEREF_NOT_PARSER_REACHABLE",
    "B4_POINTER_KIND_SHARED_WITH_FFI_AND_USER_PTR",
    "B5_NO_ESCAPE_STORAGE_OR_RETURN_METADATA",
    "B6_SCR_NOT_IMPLEMENTABLE_WITHOUT_PARSER_AND_HIR_CHANGES",
}
DEFERRED = [f"C0-D-0{i}" for i in range(4, 9)]
SECRET_RE = re.compile(
    r"AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----|gh[pousr]_[A-Za-z0-9]{20,}"
    r"|sk-[A-Za-z0-9]{20,}|(?i:(password|secret|api[_-]?key|token)\s*[:=]\s*\S+)")
PERF_KEYS = re.compile(r"(?i)speedup|latency|throughput|benchmark|ops_per|ns_per|runtime_ms|perf_result")
PERF_TEXT = re.compile(
    r"(?i)\b\d+(\.\d+)?\s*(x|×|%)\s*(faster|slower|speedup)|\b\d+(\.\d+)?\s*(ns|us|µs|ms|ops/s|MB/s)\b")
NEG_CLAIM = re.compile(r"(?i)\bnative[- ]performance\b")


def walk(o, path=""):
    if isinstance(o, dict):
        for k, v in o.items():
            yield f"{path}/{k}", k, v
            yield from walk(v, f"{path}/{k}")
    elif isinstance(o, list):
        for i, v in enumerate(o):
            yield from walk(v, f"{path}[{i}]")


def count_matches(path, pattern, word):
    rx = re.compile(rf"\b{re.escape(pattern)}\b" if word else re.escape(pattern), re.I if word else 0)
    files = [path] if path.is_file() else sorted(p for p in path.rglob("*") if p.is_file())
    n = 0
    for f in files:
        try:
            n += len(rx.findall(f.read_text(errors="ignore")))
        except OSError:
            pass
    return n


def main():
    errs = []
    mpath, rpath = HERE / "manifest.json", HERE / "README.md"
    try:
        m = json.loads(mpath.read_text())
    except (OSError, ValueError) as e:
        print(f"FAIL: cannot load manifest: {e}")
        return 1
    if m.get("schema") != SCHEMA:
        errs.append(f"schema != {SCHEMA}")
    if m.get("status") != STATUS:
        errs.append(f"status != {STATUS}")
    if m.get("implementation_ready") is not False:
        errs.append("implementation_ready must be literal false (fabricated readiness)")
    if m.get("native_performance_claim") is not False:
        errs.append("native_performance_claim must be literal false")
    if m.get("acceptance_result") is not None:
        errs.append("acceptance_result must be null (no invented result)")
    for p, k, v in walk(m):
        if PERF_KEYS.search(k):
            errs.append(f"performance-like key {p}")
        if isinstance(v, str) and PERF_TEXT.search(v):
            errs.append(f"performance-like value at {p}")
    # blockers
    got = {b.get("id") for b in m.get("blockers", [])}
    if got != REQUIRED_BLOCKERS:
        errs.append(f"blockers mismatch: missing={sorted(REQUIRED_BLOCKERS-got)} extra={sorted(got-REQUIRED_BLOCKERS)}")
    # anchors vs live source
    anchors = {a.get("id"): a for a in m.get("observed_anchors", [])}
    if len(anchors) < 20:
        errs.append("too few observed anchors")
    for a in anchors.values():
        f = ROOT / str(a.get("file", ""))
        try:
            lines = f.read_text(errors="ignore").splitlines()
            ok = isinstance(a.get("line"), int) and a["pattern"] in lines[a["line"] - 1]
        except (OSError, IndexError, KeyError, TypeError):
            ok = False
        if not ok:
            errs.append(f"anchor {a.get('id')} not found at {a.get('file')}:{a.get('line')}")
    for b in m.get("blockers", []):
        for aid in b.get("anchors", []):
            if aid not in anchors:
                errs.append(f"blocker {b.get('id')} cites unknown anchor {aid}")
        if not b.get("anchors"):
            errs.append(f"blocker {b.get('id')} has no anchors")
    for x in m.get("observed_absences", []):
        p = ROOT / str(x.get("path", ""))
        if not p.exists() or count_matches(p, x.get("pattern", ""), p.is_dir()) != x.get("expected_matches"):
            errs.append(f"absence {x.get('id')} no longer holds")
    # exclusions exist, deferred probes unevaluated
    for e in m.get("exclusions", []):
        if not (ROOT / e).exists():
            errs.append(f"exclusion path missing: {e}")
    d = m.get("deferred_probes", [])
    if [p.get("id") for p in d] != DEFERRED or any(p.get("status") != "NOT_EVALUATED" for p in d):
        errs.append("deferred_probes must be C0-D-04..08 all NOT_EVALUATED")
    # README
    try:
        r = rpath.read_text()
    except OSError:
        r = ""
        errs.append("README.md missing")
    if STATUS not in r:
        errs.append("README missing status")
    for pid in DEFERRED:
        if pid not in r:
            errs.append(f"README missing {pid}")
    if "implementation_ready=true" in r.replace(" ", "").lower() and "never" not in r.lower():
        errs.append("README claims implementation_ready=true")
    if PERF_TEXT.search(r):
        errs.append("README contains performance-like numbers")
    for line in r.splitlines():
        if NEG_CLAIM.search(line) and not re.search(r"(?i)\bno\b|not|without|never", line):
            errs.append(f"README native-performance claim without negation: {line.strip()[:60]}")
    # secrets
    for name, text in (("manifest.json", mpath.read_text()), ("README.md", r)):
        if SECRET_RE.search(text):
            errs.append(f"secret-like content in {name}")
    if errs:
        print("FAIL")
        for e in errs:
            print(" -", e)
        return 1
    print(f"PASS: {SCHEMA} status={STATUS} anchors={len(anchors)} blockers={len(got)} implementation_ready=false")
    return 0


if __name__ == "__main__":
    sys.exit(main())
