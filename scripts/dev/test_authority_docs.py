#!/usr/bin/env python3
"""Regression self-test for verify_authority_docs.py."""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
VERIFIER = REPO / "scripts/dev/verify_authority_docs.py"
AUTHORITY = "docs/architecture/current-authority.md"
ACTIVE = Path("docs/architecture/current-authority.md")


def put(root: Path, relative: str | Path, text: str) -> None:
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


SEQUENCE_HEADING = "## Active owner-locked sequence\n"
VALID_LINES = (
    "1. `ZQ1` | ACTIVE | invented first work | `OD-TEST-ONE-01`\n"
    "2. `ZQ2`, `ZQ3` | NEXT | invented later work | `OD-TEST-ONE-01`\n"
    "3. `YQ-7` | DOCUMENTS | invented documents | `OD-TEST-TWO-01`\n"
)


def decision(identifier: str, body: str) -> str:
    return f"# Invented decision\n\n**Decision ID:** `{identifier}`\n\n{body}\n"


def fixture(root: Path, lines: str = VALID_LINES, heading: bool = True) -> None:
    sequence = (SEQUENCE_HEADING + lines) if heading else ""
    authority = f"""# Logicodex Current Authority
Status: Active
## Authority order
## Change-size and architecture boundary
- Any pull request above 500 changed lines carries `size-exception`.
- Documentation updates have no upper line cap.
- Architecture-altering work is outside standing authority.
## Locked current facts
- `phase-1`
## SSM-D4 transition gate
{sequence}## Residual debt disposition
## Subordinate evidence records
## Update rule
"""
    put(root, ACTIVE, authority)
    put(root, "AGENTS.md", AUTHORITY)
    put(root, "README.md", AUTHORITY)
    put(root, "ROADMAP_v2.md", AUTHORITY)
    put(root, ".github/workflows/gatekeeper.yml", AUTHORITY)
    put(root, ".github/AUDIT_TEMPLATE.md", AUTHORITY)
    put(root, "docs/DOCUMENTATION_POLICY.md", "architecture/current-authority.md")
    put(
        root,
        "docs/governance/architecture-change-control.md",
        "Documentation updates have no upper line cap.\n"
        "above 500 changed lines uses `size-exception`.\n"
        "does not make it an architecture change.\n",
    )
    put(
        root,
        "docs/governance/invented-one.md",
        decision("OD-TEST-ONE-01", "Cards ZQ1, ZQ2 and ZQ3 are named here."),
    )
    put(
        root,
        "docs/governance/invented-two.md",
        decision("OD-TEST-TWO-01", "Card YQ-7 is named here."),
    )
    put(
        root,
        ".github/ROADMAP_POLICY.md",
        f"Current work-sequence authority is `{AUTHORITY}`.\n",
    )
    put(root, "docs/architecture/cpb-next-roadmap-blockers.md", ACTIVE.name)
    put(root, "docs/architecture/code-lifecycle-inventory.md", "current-authority.md\nvalidator active\n")
    put(root, "docs/architecture/semantic-lifecycle-status.md", "current-authority.md\nsemantic evidence\n")
    put(root, "docs/architecture/version-reference-classification.md", "current-authority.md\nversion evidence\n")
    put(root, "docs/architecture/CONTRACT_EXTENSION_ARCHITECTURE.md", "current-authority.md\nhistorical implementation record\n")
    for relative in (
        "SPECIFICATION.md",
        "docs/GAPS_ASSESSMENT.md",
        "docs/guide/src/title.md",
        "docs/white-paper/src/title.md",
    ):
        put(root, relative, f"Start with `{AUTHORITY}`.\n")


def run(root: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-B", str(VERIFIER), "--root", str(root)],
        capture_output=True,
        text=True,
        check=False,
    )


FAILED: list[str] = []


def report(name: str, problem: str | None) -> None:
    if problem is None:
        print(f"self_test_{name}=PASS")
    else:
        FAILED.append(name)
        print(f"self_test_{name}=FAIL\n{problem}")


def passes(name: str, root: Path) -> None:
    result = run(root)
    problem = None
    if result.returncode:
        problem = f"{name}: expected PASS\n{result.stdout}{result.stderr}"
    report(name, problem)


def fails(name: str, root: Path, expected: str) -> None:
    result = run(root)
    output = result.stdout + result.stderr
    problem = None
    if result.returncode == 0:
        problem = f"{name}: unexpectedly passed"
    elif expected not in output:
        problem = f"{name}: missing {expected!r}\n{output}"
    report(name, problem)


def fails_each(name: str, cases: list[tuple[str, dict]], expected: str) -> None:
    """Run every case in a fresh folder; the self-test passes only if all fail as expected."""
    problems = []
    for label, options in cases:
        with tempfile.TemporaryDirectory(prefix="logicodex-authority-seq-") as directory:
            root = Path(directory)
            fixture(root, **options.get("fixture", {}))
            for relative, text in options.get("put", {}).items():
                put(root, relative, text)
            result = run(root)
            output = result.stdout + result.stderr
            want = options.get("expected", expected)
            if result.returncode == 0:
                problems.append(f"{name}/{label}: unexpectedly passed")
            elif want not in output:
                problems.append(f"{name}/{label}: missing {want!r}\n{output}")
    report(name, "\n".join(problems) or None)


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="logicodex-authority-") as directory:
        root = Path(directory)

        fixture(root)
        passes("valid_fixture", root)

        fixture(root)
        (root / ACTIVE).unlink()
        fails("missing_authority", root, "missing required file")

        fixture(root)
        put(root, "AGENTS.md", "no pointer\n")
        fails("missing_agent_pointer", root, "authority pointer missing")

        fixture(root)
        blocker = root / "docs/architecture/cpb-next-roadmap-blockers.md"
        blocker.write_text(blocker.read_text() + "\n## Active owner-locked sequence\n")
        fails("duplicate_sequence", root, "exactly one owner")

        fixture(root)
        put(root, "docs/architecture/semantic-lifecycle-status.md", "semantic evidence\n")
        fails("missing_evidence_pointer", root, "authority pointer missing")

        fixture(root)
        put(root, "docs/governance/architecture-change-control.md", "old size policy\n")
        fails("missing_documentation_size_policy", root, "governance size policy missing")

        fixture(root)
        put(root, "docs/architecture/code-lifecycle-inventory.md", "Add a lifecycle validator in SSM-D3\n")
        fails("stale_ssm_d3", root, "stale SSM-D3")

        fixture(root)
        put(root, "docs/architecture/cpb-next-roadmap-blockers.md", "merge stdlib-core foundation to main\ncurrent-authority.md\n")
        fails("stale_stdlib_merge", root, "stale stdlib-core")

        fixture(root)
        put(
            root,
            "docs/architecture/CONTRACT_EXTENSION_ARCHITECTURE.md",
            "current-authority.md\nRecommended order:\n",
        )
        fails("stale_contract_order", root, "stale contract implementation order")

        fixture(root)
        policy = root / ".github/ROADMAP_POLICY.md"
        policy.write_text(policy.read_text() + "Check ROADMAP.md.\n")
        fails("unqualified_roadmap", root, "unqualified ROADMAP.md")

        fixture(root)
        put(root, ".github/AUDIT_TEMPLATE.md", f"{AUTHORITY}\nCopy from ROADMAP.md.\n")
        fails("stale_audit_roadmap", root, "stale audit-template authority")

        fixture(root)
        put(root, ".github/AUDIT_TEMPLATE.md", f"{AUTHORITY}\nold v1.45 example\n")
        fails("stale_audit_version", root, "stale audit-template authority")

        fixture(root)
        put(root, "SPECIFICATION.md", "Authoritative current references: `README.md`, `examples/`, and `docs/architecture/`.\n")
        fails("generic_architecture_authority", root, "generic architecture authority")

    # R1: the sequence in current-authority.md is the only text source; the gate
    # checks form and authority, never the words of a card.
    one = "`OD-TEST-ONE-01`"
    lines = VALID_LINES.splitlines(keepends=True)
    waiting = "Waiting for the Owner: invented reason\n"

    with tempfile.TemporaryDirectory(prefix="logicodex-authority-") as directory:
        root = Path(directory)
        fixture(root, lines=lines[1].replace("2.", "1.", 1) + waiting)
        passes("waiting_for_owner_without_active", root)

    fails_each(
        "check1_form_and_numbers",
        [
            ("no_pipes", {"fixture": {"lines": "1. `ZQ1` ACTIVE invented work\n"}}),
            ("not_a_card_id", {"fixture": {"lines": lines[0].replace("`ZQ1`", "`Cards`")}}),
            ("no_backticks", {"fixture": {"lines": "1. ZQ1 | ACTIVE | w | " + one + "\n"}}),
            (
                "numbers_skip",
                {"fixture": {"lines": lines[0] + lines[1].replace("2.", "3.", 1)}},
            ),
            (
                "numbers_start_at_two",
                {"fixture": {"lines": lines[0].replace("1.", "2.", 1)}},
            ),
        ],
        "sequence form",
    )
    fails_each(
        "check2_state",
        [
            ("lowercase", {"fixture": {"lines": lines[0].replace("ACTIVE", "active")}}),
            ("unknown", {"fixture": {"lines": lines[0] + lines[1].replace("NEXT", "DONE")}}),
        ],
        "sequence state",
    )
    fails_each(
        "check3_one_active_first",
        [
            ("none_without_waiting", {"fixture": {"lines": lines[1]}}),
            ("two_active", {"fixture": {"lines": lines[0] + lines[1].replace("NEXT", "ACTIVE")}}),
            ("active_not_first", {"fixture": {"lines": lines[1].replace("2.", "1.", 1) + lines[0].replace("1.", "2.", 1)}}),
            ("active_and_waiting", {"fixture": {"lines": lines[0] + waiting}}),
            ("waiting_line_without_reason", {"fixture": {"lines": "Waiting for the Owner:\n" + lines[1].replace("2.", "1.", 1)}}),
        ],
        "sequence ACTIVE",
    )
    fails_each(
        "check4_duplicate_card",
        [
            ("two_lines", {"fixture": {"lines": lines[0] + lines[1].replace("`ZQ2`", "`ZQ1`")}}),
            ("one_line_twice", {"fixture": {"lines": lines[0].replace("`ZQ1`", "`ZQ1`, `ZQ1`")}}),
        ],
        "sequence duplicate card",
    )
    fails_each(
        "check5_decision_declared_once",
        [
            ("undeclared", {"fixture": {"lines": lines[0].replace("OD-TEST-ONE-01", "OD-TEST-NONE-01")}}),
            (
                "declared_twice",
                {"put": {"docs/governance/invented-copy.md": decision("OD-TEST-ONE-01", "ZQ1 ZQ2 ZQ3")}},
            ),
            (
                "declared_outside_governance",
                {
                    "fixture": {"lines": lines[0].replace("OD-TEST-ONE-01", "OD-TEST-OUT-01")},
                    "put": {"docs/elsewhere/invented.md": decision("OD-TEST-OUT-01", "ZQ1")},
                },
            ),
        ],
        "sequence decision",
    )
    fails_each(
        "check6_card_whole_word_in_decision",
        [
            ("absent", {"put": {"docs/governance/invented-one.md": decision("OD-TEST-ONE-01", "ZQ1 and ZQ2 only.")}}),
            ("prefix_of_longer_word", {"put": {"docs/governance/invented-one.md": decision("OD-TEST-ONE-01", "ZQ1 ZQ2 ZQ30.")}}),
            ("part_of_hyphenated_name", {"put": {"docs/governance/invented-one.md": decision("OD-TEST-ONE-01", "ZQ1 ZQ2 ZQ3-A.")}}),
            ("named_in_other_decision", {"fixture": {"lines": lines[0] + lines[1].replace("`ZQ2`, `ZQ3`", "`ZQ2`, `YQ-7`")}}),
        ],
        "sequence card",
    )
    fails_each(
        "check7_section_present_once",
        [
            ("missing", {"fixture": {"heading": False}}),
            ("empty", {"fixture": {"lines": "Only prose here.\n"}}),
            ("duplicated_in_file", {"fixture": {"lines": VALID_LINES + "## Active owner-locked sequence\n" + VALID_LINES}}),
            (
                "second_document",
                {
                    "put": {"docs/architecture/cpb-next-roadmap-blockers.md": "current-authority.md\n## Active owner-locked sequence\n"},
                    "expected": "exactly one owner",
                },
            ),
        ],
        "sequence section",
    )

    if FAILED:
        print(f"authority_docs_self_test=FAIL failed={len(FAILED)}")
        return 1

    print("authority_docs_self_test=PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
