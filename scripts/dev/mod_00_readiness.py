#!/usr/bin/env python3
"""Deterministic MOD-00 readiness measurements for the current checkout."""
from __future__ import annotations

import json
import re
import subprocess
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "src"
OUT = ROOT / "docs" / "architecture" / "module-inventory.json"

FN_RE = re.compile(r"\b(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)")
PUB_RE = re.compile(r"\bpub(?:\([^)]*\))?\s+(?:async\s+)?(?:fn|struct|enum|trait|type|const|static|mod|use)\b")
EDGE_RE = re.compile(r"(?:crate|logicodex)::([A-Za-z_][A-Za-z0-9_]*)")
TEST_RE = re.compile(r"#\s*\[test\]")
MOD_NOTE_RE = re.compile(r"(?im)^\s*(?:[-*]\s*)?MOD-NOTE:\s*(.+?)\s*$")


def lines(text: str) -> int:
    return text.count("\n") + (1 if text and not text.endswith("\n") else 0)


def brace_function_lengths(text: str):
    found = []
    for m in FN_RE.finditer(text):
        start = text.find("{", m.end())
        semi = text.find(";", m.end(), start if start >= 0 else len(text))
        if start < 0 or (semi >= 0 and semi < start):
            continue
        depth = 0
        end = None
        for i in range(start, len(text)):
            if text[i] == "{":
                depth += 1
            elif text[i] == "}":
                depth -= 1
                if depth == 0:
                    end = i
                    break
        if end is not None:
            found.append({"name": m.group(1), "start_line": text.count("\n", 0, m.start()) + 1,
                          "lines": text.count("\n", m.start(), end) + 1})
    return sorted(found, key=lambda x: (-x["lines"], x["name"]))


def inline_test_lines(text: str) -> int:
    starts = [m.start() for m in re.finditer(r"#\s*\[cfg\(test\)\]", text)]
    total = 0
    for start in starts:
        brace = text.find("{", start)
        if brace < 0:
            continue
        depth = 0
        end = None
        for i in range(brace, len(text)):
            if text[i] == "{": depth += 1
            elif text[i] == "}":
                depth -= 1
                if depth == 0:
                    end = i; break
        if end is not None:
            total += text.count("\n", start, end) + 1
    return total


def top_module(path: Path) -> str:
    rel = path.relative_to(SRC)
    return rel.parts[0].removesuffix(".rs")


def collect_edges(files):
    edges = defaultdict(set)
    modules = {top_module(p) for p in files}
    for path in files:
        src = path.read_text(encoding="utf-8", errors="replace")
        mod = top_module(path)
        for target in EDGE_RE.findall(src):
            if target in modules and target != mod:
                edges[mod].add(target)
    return {k: sorted(v) for k, v in sorted(edges.items())}


def cycles(edges):
    """Return strongly connected components, which are the dependency cycles."""
    nodes = sorted(set(edges) | {x for vs in edges.values() for x in vs})
    index = 0
    stack = []
    on_stack = set()
    indices = {}
    low = {}
    components = []

    def strongconnect(node):
        nonlocal index
        indices[node] = low[node] = index
        index += 1
        stack.append(node)
        on_stack.add(node)
        for nxt in edges.get(node, []):
            if nxt not in indices:
                strongconnect(nxt)
                low[node] = min(low[node], low[nxt])
            elif nxt in on_stack:
                low[node] = min(low[node], indices[nxt])
        if low[node] == indices[node]:
            component = []
            while True:
                item = stack.pop()
                on_stack.remove(item)
                component.append(item)
                if item == node:
                    break
            if len(component) > 1 or node in edges.get(node, []):
                components.append(sorted(component))

    for node in nodes:
        if node not in indices:
            strongconnect(node)
    return sorted(components)


def git(cmd):
    return subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True, check=False).stdout.strip()


def github_mod_notes():
    result = subprocess.run(
        ["gh", "pr", "list", "--state", "all", "--limit", "300", "--json", "number,title,body"],
        cwd=ROOT, text=True, capture_output=True, check=False,
    )
    if result.returncode != 0:
        return {"status": "unavailable", "error": result.stderr.strip()}
    notes = []
    for pr in json.loads(result.stdout or "[]"):
        for match in MOD_NOTE_RE.finditer(pr.get("body") or ""):
            notes.append({"pr": pr["number"], "title": pr["title"], "note": match.group(1).strip()})
    return {"status": "ok", "count": len(notes), "items": notes}


def load_json(path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return {"error": str(exc)}


def main():
    files = sorted(SRC.rglob("*.rs"))
    file_rows = []
    for path in files:
        text = path.read_text(encoding="utf-8", errors="replace")
        funcs = brace_function_lengths(text)
        file_rows.append({
            "path": str(path.relative_to(ROOT)), "lines": lines(text),
            "inline_test_lines": inline_test_lines(text), "functions": len(funcs),
            "longest_functions": funcs[:20], "public_items": len(PUB_RE.findall(text)),
        })
    test_files = sorted((ROOT / "tests").rglob("*.rs")) if (ROOT / "tests").exists() else []
    bench_files = sorted((ROOT / "benches").rglob("*.rs")) if (ROOT / "benches").exists() else []
    example_files = sorted((ROOT / "examples").rglob("*.rs")) if (ROOT / "examples").exists() else []
    test_rows = []
    for group, paths in (("tests", test_files), ("benches", bench_files), ("examples", example_files)):
        for p in paths:
            text = p.read_text(encoding="utf-8", errors="replace")
            test_rows.append({"path": str(p.relative_to(ROOT)), "group": group, "lines": lines(text), "tests": len(TEST_RE.findall(text))})
    edges = collect_edges(files)
    reciprocal = []
    for left, targets in edges.items():
        for right in targets:
            if left < right and left in edges.get(right, []):
                reciprocal.append([left, right])
    closure = ROOT / "docs/governance/stage-b-memory-track-closure.json"
    known = ROOT / "docs/governance/stage-b-known-lowering-gaps.json"
    review = list(ROOT.rglob("ms.review.json"))
    inventory = {
        "schema": "mod-bc-mod-00-v1", "repository": "msa-studio/logicodex",
        "head": git(["git", "rev-parse", "HEAD"]), "branch": git(["git", "branch", "--show-current"]),
        "source": {"files": len(files), "lines": sum(x["lines"] for x in file_rows), "files_detail": file_rows},
        "tests": {"files": len(test_files), "test_functions": sum(x["tests"] for x in test_rows if x["group"] == "tests"), "files_detail": test_rows},
        "module_edges": edges, "reciprocal_edges": sorted(reciprocal), "cycles": cycles(edges),
        "reachability_candidates": {
            "src/net": {"files": len(list((SRC / "net").rglob("*.rs"))) if (SRC / "net").exists() else 0, "lines": sum(lines(p.read_text(encoding="utf-8", errors="replace")) for p in (SRC / "net").rglob("*.rs")) if (SRC / "net").exists() else 0},
            "src/os/interrupts.rs": (SRC / "os/interrupts.rs").exists(),
            "src/os/source_provider.rs": (SRC / "os/source_provider.rs").exists(),
            "semantic": (SRC / "semantic.rs").exists() or (SRC / "semantic").exists(),
            "tier2": (SRC / "tier2").exists(),
        },
        "cpb3_freeze": {"path": "docs/architecture/compiler-api-freeze.md", "exists": (ROOT / "docs/architecture/compiler-api-freeze.md").exists()},
        "entry_gate": {
            "stage_b_memory_track_closure": {"path": str(closure.relative_to(ROOT)), "exists": closure.exists(), "record": load_json(closure) if closure.exists() else None},
            "stage_b_d19_folder": {"path": "docs/governance/stage-b-d19-final-audit-20261216", "exists": (ROOT / "docs/governance/stage-b-d19-final-audit-20261216").exists()},
            "owner_acceptance": {"path": "docs/governance/stage-b-owner-decision-od-stage-b-final-acceptance-01.md", "exists": (ROOT / "docs/governance/stage-b-owner-decision-od-stage-b-final-acceptance-01.md").exists()},
            "known_lowering_gaps": {"path": str(known.relative_to(ROOT)), "exists": known.exists(), "record": load_json(known) if known.exists() else None},
            "ms_review": [{"path": str(p.relative_to(ROOT))} for p in review],
        },
        "mod_notes": github_mod_notes(),
        "git_status": git(["git", "status", "--short"]),
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(inventory, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps({"output": str(OUT.relative_to(ROOT)), "head": inventory["head"], "source_files": len(files), "source_lines": inventory["source"]["lines"], "test_files": len(test_files), "test_functions": inventory["tests"]["test_functions"], "cycles": len(inventory["cycles"])}, indent=2))


if __name__ == "__main__":
    main()
