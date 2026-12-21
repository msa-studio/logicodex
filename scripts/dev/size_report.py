#!/usr/bin/env python3
"""MOD-13 advisory size report (OD-MOD-BC-13-BOUNDARY-01 Q4, LMAMS 9.1/9.2).

Writes Markdown to $GITHUB_STEP_SUMMARY (stdout when unset). Findings never
change the exit code: 0 on findings, 1 only on a script error. Standard
library only; items and braces come from verify_move_only's tokenizer.
"""
from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from verify_move_only import braced, mask, split_items  # noqa: E402

BANDS = ((2000, "> 2,000"), (1000, "1,000-2,000"), (600, "600-1,000"))
COORDINATOR_MAX = 300
FUNCTION_MAX = 150
CONTAINERS = {"impl", "mod", "trait"}

# Visibility-pass items left `pub` only because narrowing would add a
# dead_code warning (Q1). Entries: (path, item, rationale). Only owner-approved
# entries may be listed here; do not add guesses.
UNUSED_CANDIDATES: tuple[tuple[str, str, str], ...] = (
    ("src/hir.rs", "monomorphize (re-export)", "Kept pub: narrowing would create an unused-import warning."),
    ("src/semantic_gate.rs", "validate_module_with_reporting", "Kept pub: narrowing would create a dead_code warning."),
    ("src/codegen/context.rs", "LlvmCompiler.variables", "Kept at current visibility: narrowing caused a dead_code warning."),
    ("src/codegen/memory.rs", "MemoryIntegrityPlan fields", "Kept pub: narrowing caused dead_code warnings."),
    ("src/codegen/memory.rs", "PhysicalMemoryAccessPlan fields", "Kept pub: narrowing caused dead_code warnings."),
    ("src/types/layout.rs", "Endian", "Kept pub: narrowing caused a dead_code warning."),
)


def band(lines: int) -> str | None:
    return next((label for floor, label in BANDS if lines >= floor), None)


def is_coordinator(path: Path) -> bool:
    """A facade `name.rs` that owns a sibling `name/` directory."""
    return path.with_suffix("").is_dir()


def label(header: str) -> str:
    return " ".join(mask(header).split())[:80]


def fn_name(header: str) -> str:
    m = re.search(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)", mask(header))
    return m.group(1) if m else "?"


def long_functions(text: str, base: int = 1, scope: str = ""):
    """Yield (qualified name, first line, length) for fns over FUNCTION_MAX."""
    items, _ = split_items(text, raw=True)
    for kind, _norm, line, raw in items:
        if kind == "fn":
            hb = braced(raw)
            if hb is None:
                continue
            lines = raw.splitlines()
            skip = 0
            while skip < len(lines) and re.match(r"\s*(//|#\[)", lines[skip]):
                skip += 1
            length = len(lines) - skip
            if length > FUNCTION_MAX:
                yield f"{scope}{fn_name(hb[0])}", base + line - 1 + skip, length
        elif kind in CONTAINERS:
            hb = braced(raw)
            if hb is None:
                continue
            open_line = base + line - 1 + raw[: len(hb[0]) + 1].count("\n")
            yield from long_functions(hb[1], open_line, f"{scope}{label(hb[0])}::")


def table(head: tuple[str, ...], rows: list[tuple]) -> list[str]:
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    out += ["| " + " | ".join(str(c) for c in r) + " |" for r in rows]
    return out


def build_report(root: Path) -> tuple[str, list[str]]:
    errors: list[str] = []
    sizes, coordinators, functions = [], [], []
    files = sorted((root / "src").rglob("*.rs"))
    for path in files:
        rel = path.relative_to(root).as_posix()
        try:
            text = path.read_text(encoding="utf-8")
            count = len(text.splitlines())
            if band(count):
                sizes.append((rel, count, band(count)))
            if is_coordinator(path) and count > COORDINATOR_MAX:
                coordinators.append((rel, count))
            functions += [(rel, n, ln, length) for n, ln, length in long_functions(text)]
        except (OSError, ValueError) as err:
            errors.append(f"{rel}: {err}")

    md = ["# MOD-13 size report (advisory, non-blocking)", "",
          f"Scanned {len(files)} files under `src/`. Findings never fail this job.", ""]
    md += ["## File sizes (LMAMS 9.2)", ""]
    sizes.sort(key=lambda r: -r[1])
    md += table(("File", "Lines", "Band"), [(f"`{p}`", n, b) for p, n, b in sizes]) if sizes else ["None."]
    md += ["", f"## Coordinators over {COORDINATOR_MAX} lines (LMAMS 9.1)", ""]
    coordinators.sort(key=lambda r: -r[1])
    md += table(("File", "Lines"), [(f"`{p}`", n) for p, n in coordinators]) if coordinators else ["None."]
    md += ["", f"## Functions over {FUNCTION_MAX} lines", ""]
    functions.sort(key=lambda r: -r[3])
    md += table(("Function", "File:line", "Lines"),
                [(f"`{n}`", f"`{p}:{ln}`", length) for p, n, ln, length in functions]) if functions else ["None."]
    md += ["", "## Unused candidates (visibility pass, Q1)", ""]
    if UNUSED_CANDIDATES:
        md += table(("Path", "Item", "Rationale"), [(f"`{p}`", f"`{i}`", r) for p, i, r in UNUSED_CANDIDATES])
    else:
        md += ["No owner-approved candidates are recorded in `scripts/dev/size_report.py`."]
    if errors:
        md += ["", "## Script errors", ""] + [f"- {e}" for e in errors]
    return "\n".join(md) + "\n", errors


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    args = ap.parse_args()
    try:
        report, errors = build_report(args.root)
        summary = os.environ.get("GITHUB_STEP_SUMMARY")
        if summary:
            with open(summary, "a", encoding="utf-8") as fh:
                fh.write(report)
        else:
            sys.stdout.write(report)
    except Exception as err:  # script error: the only nonzero exit
        print(f"size_report: error: {err}", file=sys.stderr)
        return 1
    if errors:
        print("size_report: errors: " + "; ".join(errors), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
