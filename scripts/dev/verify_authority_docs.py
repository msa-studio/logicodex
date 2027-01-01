#!/usr/bin/env python3
"""Fail closed when Logicodex current-authority documentation drifts."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

AUTHORITY = Path("docs/architecture/current-authority.md")
AUTHORITY_REF = AUTHORITY.as_posix()
SEQUENCE_HEADING = "## Active owner-locked sequence"
SEQUENCE_STATES = ("ACTIVE", "NEXT", "DOCUMENTS")
SEQUENCE_LINE = re.compile(
    r"^(\d+)\. (`[^`|]+`(?:, `[^`|]+`)*) \| ([^|]+?) \| ([^|`]+?) \| `([^`|]+)`$"
)
CARD_ID = re.compile(r"[A-Z]+-?\d+")
SEQUENCE_ITEM = re.compile(r"^(?:\d|[-*+]\s)|\|")
WAITING_LINE = re.compile(r"^Waiting for the Owner: \S")
DECISION_DECLARATION = re.compile(r"^\*\*Decision ID:\*\* `([^`]+)`", re.MULTILINE)
GOVERNANCE = Path("docs/governance")
POINTERS = {
    Path("AGENTS.md"): AUTHORITY_REF,
    Path("README.md"): AUTHORITY_REF,
    Path("ROADMAP_v2.md"): AUTHORITY_REF,
    Path(".github/ROADMAP_POLICY.md"): AUTHORITY_REF,
    Path(".github/workflows/gatekeeper.yml"): AUTHORITY_REF,
    Path(".github/AUDIT_TEMPLATE.md"): AUTHORITY_REF,
    Path("docs/DOCUMENTATION_POLICY.md"): "architecture/current-authority.md",
    Path("docs/architecture/code-lifecycle-inventory.md"): AUTHORITY.name,
    Path("docs/architecture/semantic-lifecycle-status.md"): AUTHORITY.name,
    Path("docs/architecture/version-reference-classification.md"): AUTHORITY.name,
    Path("docs/architecture/CONTRACT_EXTENSION_ARCHITECTURE.md"): AUTHORITY.name,
    Path("docs/architecture/cpb-next-roadmap-blockers.md"): AUTHORITY.name,
}
EVIDENCE = (
    Path("docs/architecture/code-lifecycle-inventory.md"),
    Path("docs/architecture/semantic-lifecycle-status.md"),
    Path("docs/architecture/version-reference-classification.md"),
)
STALE_BANNER_FILES = (
    Path("SPECIFICATION.md"),
    Path("docs/GAPS_ASSESSMENT.md"),
    Path("docs/guide/src/title.md"),
    Path("docs/white-paper/src/title.md"),
)
GENERIC_AUTHORITY = (
    "Authoritative current references: `README.md`, `examples/`, and "
    "`docs/architecture/`."
)


def read(root: Path, relative: Path, errors: list[str]) -> str:
    path = root / relative
    if not path.is_file():
        errors.append(f"missing required file: {relative.as_posix()}")
        return ""
    return path.read_text(encoding="utf-8")


def active_markdown(root: Path):
    for path in root.rglob("*.md"):
        relative = path.relative_to(root)
        parts = set(relative.parts)
        if parts & {".git", "target", "node_modules"}:
            continue
        if "archive" in parts or "_archive" in parts:
            continue
        if relative.parts[:1] == ("spec",):
            continue
        yield relative, path.read_text(encoding="utf-8")


def decision_files(root: Path) -> dict[str, list[Path]]:
    declared: dict[str, list[Path]] = {}
    for path in sorted((root / GOVERNANCE).rglob("*.md")):
        text = path.read_text(encoding="utf-8")
        for identifier in DECISION_DECLARATION.findall(text):
            declared.setdefault(identifier, []).append(path)
    return declared


def sequence_errors(root: Path, authority: str) -> list[str]:
    """Check the form and authority of the active sequence, never its wording."""
    errors: list[str] = []
    heading = re.compile(rf"^{re.escape(SEQUENCE_HEADING)}\s*$", re.MULTILINE)
    starts = list(heading.finditer(authority))
    if not starts:
        return ["sequence section missing in current-authority.md"]
    if len(starts) > 1:
        errors.append("sequence section duplicated in current-authority.md")
    section = re.match(r"\s*\n(.*?)(?=^## |\Z)", authority[starts[0].end() :], re.M | re.S)
    lines = [line.strip() for line in (section.group(1) if section else "").splitlines()]
    items = [line for line in lines if SEQUENCE_ITEM.search(line)]
    waiting = any(WAITING_LINE.match(line) for line in lines)
    if not items:
        errors.append("sequence section empty: no card lines")
        return errors

    declared = decision_files(root)
    parsed = []
    for position, line in enumerate(items, start=1):
        match = SEQUENCE_LINE.match(line)
        if not match:
            errors.append(f"sequence form: line {position} does not match the form: {line}")
            continue
        number, cards, state, _work, decision = match.groups()
        if int(number) != position:
            errors.append(f"sequence form: line {position} is numbered {number}; numbers must be 1, 2, 3, ...")
        if state not in SEQUENCE_STATES:
            errors.append(f"sequence state: line {position} has state {state!r}; allowed: {', '.join(SEQUENCE_STATES)}")
        parsed.append((position, re.findall(r"`([^`]+)`", cards), state, decision))

    seen: dict[str, int] = {}
    for position, cards, _state, decision in parsed:
        for card in cards:
            if not CARD_ID.fullmatch(card):
                errors.append(f"sequence form: line {position}: {card!r} is not a card ID such as `D3` or `F-09`")
            if card in seen:
                errors.append(f"sequence duplicate card: {card} in lines {seen[card]} and {position}")
            seen.setdefault(card, position)
        files = declared.get(decision, [])
        if len(files) != 1:
            errors.append(
                f"sequence decision: {decision} is declared in {len(files)} files below "
                f"{GOVERNANCE.as_posix()}; it must be declared in exactly one"
            )
            continue
        text = files[0].read_text(encoding="utf-8")
        for card in cards:
            if not re.search(rf"(?<![\w-]){re.escape(card)}(?![\w-])", text):
                errors.append(
                    f"sequence card: {card} does not appear as a whole word in "
                    f"{files[0].relative_to(root).as_posix()} ({decision})"
                )

    active = [position for position, _c, state, _d in parsed if state == "ACTIVE"]
    if active:
        if active != [1]:
            errors.append(
                "sequence ACTIVE: exactly one line may be ACTIVE and it must be the first "
                f"(ACTIVE lines: {active})"
            )
        if waiting:
            errors.append("sequence ACTIVE: an ACTIVE line and a 'Waiting for the Owner' line exclude each other")
    elif not waiting:
        errors.append(
            "sequence ACTIVE: no ACTIVE line and no 'Waiting for the Owner: <reason>' line"
        )
    return errors


def validate(root: Path) -> list[str]:
    errors: list[str] = []
    authority = read(root, AUTHORITY, errors)
    for required in (
        "Status: Active",
        "## Authority order",
        "## Change-size and architecture boundary",
        "## Locked current facts",
        "## SSM-D4 transition gate",
        SEQUENCE_HEADING,
        "## Residual debt disposition",
        "## Subordinate evidence records",
        "## Update rule",
        "`phase-1`",
        "above 500 changed lines carries `size-exception`",
        "Documentation updates have no upper line cap",
        "Architecture-altering work is outside standing authority",
    ):
        if authority and required not in authority:
            errors.append(f"authority entrypoint missing: {required}")

    if authority:
        errors.extend(sequence_errors(root, authority))

    for relative, reference in POINTERS.items():
        text = read(root, relative, errors)
        if text and reference not in text:
            errors.append(
                f"authority pointer missing: {relative.as_posix()} -> {reference}"
            )

    for relative in EVIDENCE:
        read(root, relative, errors)

    heading_owners = [
        relative.as_posix()
        for relative, text in active_markdown(root)
        if SEQUENCE_HEADING in text
    ]
    if heading_owners != [AUTHORITY_REF]:
        errors.append(
            "active sequence must have exactly one owner: "
            + (", ".join(heading_owners) or "none")
        )

    lifecycle = read(root, EVIDENCE[0], errors)
    if "add a lifecycle validator in SSM-D3".lower() in lifecycle.lower():
        errors.append("stale SSM-D3 lifecycle-validator claim")
    blockers = read(root, Path("docs/architecture/cpb-next-roadmap-blockers.md"), errors)
    if "merge stdlib-core foundation to main".lower() in blockers.lower():
        errors.append("stale stdlib-core merge claim")
    contracts = read(
        root, Path("docs/architecture/CONTRACT_EXTENSION_ARCHITECTURE.md"), errors
    )
    if "Recommended order:" in contracts:
        errors.append("stale contract implementation order")

    policy = read(root, Path(".github/ROADMAP_POLICY.md"), errors)
    if re.search(r"(?<![_A-Za-z0-9])ROADMAP\.md", policy):
        errors.append("unqualified ROADMAP.md authority pointer")

    audit_template = read(root, Path(".github/AUDIT_TEMPLATE.md"), errors)
    stale_audit_tokens = ("ROADMAP.md", "v1.21", "v1.30", "v1.45", "v1.50")
    for token in stale_audit_tokens:
        if token in audit_template:
            errors.append(f"stale audit-template authority: {token}")

    control = read(
        root, Path("docs/governance/architecture-change-control.md"), errors
    )
    normalized_control = " ".join(control.split())
    for required in (
        "Documentation updates have no upper line cap.",
        "above 500 changed lines uses `size-exception`",
        "does not make it an architecture change.",
    ):
        if control and required not in normalized_control:
            errors.append(f"governance size policy missing: {required}")

    for relative in STALE_BANNER_FILES:
        text = read(root, relative, errors)
        if GENERIC_AUTHORITY in text:
            errors.append(f"generic architecture authority banner: {relative.as_posix()}")
        if text and AUTHORITY_REF not in text:
            errors.append(f"authority pointer missing from banner: {relative.as_posix()}")

    return errors


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    root = parser.parse_args().root.resolve()
    errors = validate(root)
    if errors:
        for error in errors:
            print(f"authority_docs_error={error}", file=sys.stderr)
        print(f"authority_docs_validation=FAIL errors={len(errors)}", file=sys.stderr)
        return 1
    print(f"authority_entrypoint={AUTHORITY_REF}")
    print(f"authority_pointer_files={len(POINTERS)}")
    print(f"authority_evidence_files={len(EVIDENCE)}")
    print("authority_docs_validation=PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
