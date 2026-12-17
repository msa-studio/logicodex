#!/usr/bin/env python3
"""Enforce canonical Logicodex version-reference hygiene."""

from __future__ import annotations

from collections import Counter
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re
import sys

from version_reference_hygiene_runtime import (
    APPROVED_LLVM_MAJOR,
    APPROVED_RUST_MINOR,
    RuntimeVersionValidationError,
    validate_active_runtime_labels,
    validate_toolchain_references,
)


PRIMARY_SURFACES = (
    ".github/SECURITY.md",
    "src/main.rs",
    "docs/VS_CODE_EXTENSION.md",
    "docs/examples/REFLEX_ENGINE_EXAMPLES.md",
    "docs/guide/src/title.md",
    "docs/wiki/README.md",
    "extensions/vscode-logicodex/README.md",
    "extensions/vscode-logicodex/package.json",
    "extensions/vscode-logicodex/src/previewNormalizer.ts",
)

HOOK_FILES = (
    "scripts/dev/verify_quick_integrity.sh",
    "scripts/dev/verify_full_integrity.sh",
)

HISTORICAL_ZONE_REQUIREMENTS = (
    (
        "docs/archive/.zone-status.md",
        "HistoricalProvenance",
    ),
    (
        "scripts/_archive/.zone-status.md",
        "ArchivedZone",
    ),
    (
        "spec/v1.11-alpha/.zone-status.md",
        "HistoricalProvenance",
    ),
    (
        "spec/v1.21-alpha/.zone-status.md",
        "HistoricalProvenance",
    ),
    (
        "spec/v1.30.0-alpha/.zone-status.md",
        "HistoricalProvenance",
    ),
)

FORBIDDEN_CURRENT_CLAIMS = (
    re.compile(
        r"current Logicodex v1\.(?:21|30|45)",
        re.IGNORECASE,
    ),
    re.compile(
        r"current logicodex v 1\.21",
        re.IGNORECASE,
    ),
    re.compile(
        r"v1\.30\.0-alpha \(current engine\)",
        re.IGNORECASE,
    ),
    re.compile(
        r"LOGICODEX COMPILER v1\.30\.0-alpha",
    ),
    re.compile(
        r"logicodex 1\.30\.0-alpha",
    ),
    re.compile(
        r'version\s*=\s*"1\.30\.0-alpha"',
    ),
)


RELEASE_WORKFLOW = ".github/workflows/release.yml"

RELEASE_BUILD_JOBS = {
    "build-linux": "ubuntu-24.04",
    "build-macos-x86": "macos-15-intel",
    "build-macos-aarch64": "macos-15",
}

RELEASE_PUBLISH_CONDITION = (
    "${{ (github.event_name == 'push' && "
    "startsWith(github.ref, 'refs/tags/v')) || "
    "(github.event_name == 'workflow_dispatch' && "
    "inputs.publish == true) }}"
)

RUST_TOOLCHAIN_ACTION = "dtolnay/rust-toolchain@1.100.0"
RELEASE_BUILD_COMMAND = "cargo build --release --locked"

# Exact executable shell lines (comments excluded) per job.
RELEASE_VERIFY_LINES = (
    "[[ \"$(rustc --version | awk '{print $2}')\" == '1.100.0' ]]",
    "[[ \"$(cargo --version | awk '{print $2}')\" == '1.100.0' ]]",
)

# TC-2 (A-TC2-1/A-TC2-2): Linux LLVM comes from the official archive
# pinned in toolchain/llvm.lock.json and installed by
# scripts/dev/install_llvm_pinned.sh. The workflows carry no LLVM
# version, URL, SHA-256 or apt repository text of their own.
LLVM_LOCK = "toolchain/llvm.lock.json"
LLVM_INSTALL_SCRIPT = "scripts/dev/install_llvm_pinned.sh"
LLVM_RELEASE_URL_PREFIX = (
    "https://github.com/llvm/llvm-project/releases/download/"
)
LLVM_ARCHIVE_CACHE_PATH = "${{ runner.temp }}/llvm-cache"
LLVM_ARCHIVE_CACHE_KEY = (
    "llvm-archive-${{ hashFiles('toolchain/llvm.lock.json') }}"
)
LLVM_CARGO_CACHE_MARKER = (
    "llvm-${{ hashFiles('toolchain/llvm.lock.json') }}"
)

_LLVM_VERSION_FROM_LOCK = (
    "python3 -c \"import json; "
    "print(json.load(open('toolchain/llvm.lock.json'))"
    "['llvm_version'])\""
)

# Executable lines of the pinned install step (comments excluded).
LINUX_LLVM_INSTALL_LINES = (
    'exports="$(bash scripts/dev/install_llvm_pinned.sh '
    '--prefix "$RUNNER_TEMP/llvm")"',
    "printf '%s=%s\\n' \"$key\" \"$value\" >> \"$GITHUB_ENV\"",
    f'expected="$({_LLVM_VERSION_FROM_LOCK})"',
    '[[ "$("$llvm_config" --version)" == "$expected" ]]',
)

# Executable lines of the later toolchain verification step.
LINUX_LLVM_VERIFY_LINES = (
    f'expected="$({_LLVM_VERSION_FROM_LOCK})"',
    '[[ "$("$LLVM_CONFIG_PATH" --version)" == "$expected" ]]',
)

# Live install-path text that must not return to the Linux LLVM setup.
# Parsed workflow strings exclude comments, so a historical comment that
# explains the TC-2 change is not live install text.
LINUX_LLVM_FORBIDDEN_LIVE_TEXT = (
    "apt.llvm.org",
    "llvm-snapshot",
    "llvm-toolchain-noble",
    "/usr/lib/llvm-23",
    "llvm-23-dev",
    "libclang-23-dev",
    "libpolly-23-dev",
    "dpkg-query",
)
LINUX_LLVM_PATCH_LITERAL = re.compile(r"23\.1\.[0-9]+")

CI_LLVM_JOBS = (
    "check",
    "test",
    "release-build",
    "freestanding",
    "fuzz-smoke",
)

RELEASE_MACOS_INSTALL_LINES = (
    "set -euo pipefail",
    "brew update",
    "brew install llvm",
)

RELEASE_MACOS_ENV_LINES = (
    'prefix="$(brew --prefix llvm)"',
    'echo "LLVM_SYS_231_PREFIX=$prefix" >> "$GITHUB_ENV"',
    'echo "LDFLAGS=-L$prefix/lib" >> "$GITHUB_ENV"',
    'echo "CPPFLAGS=-I$prefix/include" >> "$GITHUB_ENV"',
    'echo "$prefix/bin" >> "$GITHUB_PATH"',
)

RELEASE_MACPORTS_PKG_URL = (
    "https://distfiles.macports.org/MacPorts/"
    "MacPorts-2.11.5-15-Sequoia.pkg"
)

RELEASE_MACPORTS_INSTALL_LINES = (
    "set -euo pipefail",
    "pkg=/tmp/MacPorts-2.11.5-15-Sequoia.pkg",
    f'curl -fsSL -o "$pkg" {RELEASE_MACPORTS_PKG_URL}',
    'echo "9239720455f9ce593e3cda3d73a58fb769976cb415b5189cebbd05764e52d79b '
    '$pkg" | shasum -a 256 -c -',
    'sudo installer -pkg "$pkg" -target /',
    "sudo /opt/local/bin/port selfupdate",
    "sudo /opt/local/bin/port -N install llvm-23",
    'port_version="$(sudo /opt/local/bin/port info --version llvm-23 | '
    'awk \'$1 == "version:" {print $2}\')"',
    "[[ \"$port_version\" == '23.1.6' ]] || {",
)

RELEASE_MACPORTS_ENV_LINES = (
    "prefix=/opt/local/libexec/llvm-23",
    "llvm_config=/opt/local/bin/llvm-config-mp-23",
    'llvm_version="$("$llvm_config" --version)"',
    "[[ \"$llvm_version\" == '23.1.6' ]] || {",
    'echo "LLVM_SYS_231_PREFIX=$prefix" >> "$GITHUB_ENV"',
    'echo "LLVM_CONFIG_PATH=$llvm_config" >> "$GITHUB_ENV"',
    'echo "$prefix/bin" >> "$GITHUB_PATH"',
)

RELEASE_MACOS_VERIFY_LINE = "[[ \"${llvm_version%%.*}\" == '23' ]]"

RELEASE_CACHE_KEY_MARKERS = {
    "build-linux": (
        "-ubuntu24.04-" + LLVM_CARGO_CACHE_MARKER
        + "-rust1.100.0-cargo-release-"
    ),
    "build-macos-x86": "-llvm23-rust1.100.0-cargo-release-",
    "build-macos-aarch64": "-llvm23-rust1.100.0-cargo-release-",
}

RELEASE_TRIPLES = {
    "build-linux": "x86_64-unknown-linux-gnu",
    "build-macos-x86": "x86_64-apple-darwin",
    "build-macos-aarch64": "aarch64-apple-darwin",
}

RELEASE_BINARY_ARCH = {
    "build-linux": "x86-64",
    "build-macos-x86": "x86_64",
    "build-macos-aarch64": "arm64",
}

RELEASE_ACTION_PREFIX = "softprops/action-gh-release@"

PUBLISH_ONLY_MARKERS = (
    "contents: write",
    RELEASE_ACTION_PREFIX,
    "secrets.",
    "environment:",
)


class ValidationError(RuntimeError):
    """Raised when version-reference hygiene fails."""

    def __init__(self, errors: list[str]) -> None:
        self.errors = errors
        super().__init__("\n".join(errors))


@dataclass(frozen=True)
class ValidationSummary:
    cargo_version: str
    checked_surfaces: int
    compatibility_selectors: int
    active_runtime_surfaces: int
    generated_version_authorities: int
    historical_zone_markers: int
    toolchain_scanned_paths: int
    toolchain_staged_blobs: int
    toolchain_historical_exceptions: int
    toolchain_base_sha: str | None
    release_workflow_jobs: int


def read_text(root: Path, relative: str) -> str:
    path = root / relative

    if not path.is_file():
        raise ValidationError(
            [f"required file is missing: {relative}"]
        )

    return path.read_text(
        encoding="utf-8",
        errors="strict",
    )


def cargo_version(root: Path) -> str:
    text = read_text(root, "Cargo.toml")

    match = re.search(
        r'(?m)^version\s*=\s*"([^"]+)"\s*$',
        text,
    )

    if not match:
        raise ValidationError(
            ["Cargo.toml package version is missing"]
        )

    return match.group(1)


class WorkflowParseError(ValueError):
    """Raised when a workflow leaves the supported block-YAML subset."""


_YAML_KEY_RE = re.compile(
    r"^(?P<key>[A-Za-z0-9_][A-Za-z0-9_.-]*|'[^']*'|\"[^\"]*\")"
    r":(?:[ ]+(?P<rest>.*))?$"
)


def _strip_yaml_comment(text: str) -> str:
    """Drop a trailing ``#`` comment from a plain or quoted scalar."""

    if text.startswith(("'", '"')):
        quote = text[0]
        index = 1

        while index < len(text):
            if text[index] == quote:
                if quote == "'" and text[index + 1 : index + 2] == "'":
                    index += 2
                    continue
                break

            if quote == '"' and text[index] == "\\":
                index += 1

            index += 1
        else:
            raise WorkflowParseError(f"unterminated quoted scalar: {text!r}")

        tail = text[index + 1 :]

        if tail.strip() and not tail.lstrip().startswith("#"):
            raise WorkflowParseError(f"text after quoted scalar: {text!r}")

        return text[: index + 1]

    if text.startswith("#"):
        return ""

    match = re.search(r"\s#", text)
    return (text[: match.start()] if match else text).rstrip()


def _yaml_scalar(text: str) -> str:
    if not text:
        return ""

    if text[0] in "[{&*!|>%@`":
        raise WorkflowParseError(f"unsupported YAML construct: {text!r}")

    if text.startswith("'"):
        return text[1:-1].replace("''", "'")

    if text.startswith('"'):
        if "\\" in text:
            raise WorkflowParseError(f"unsupported escape in: {text!r}")
        return text[1:-1]

    return text


class _BlockYaml:
    """Strict parser for the block-style YAML subset used by workflows.

    Supports nested mappings, ``-`` sequences, plain/quoted scalars and
    ``|``/``>`` block scalars. Comments are discarded; anything else
    (flow collections, anchors, tags, tabs, duplicate keys) fails
    closed rather than being guessed at.
    """

    def __init__(self, text: str) -> None:
        self.lines = text.split("\n")
        self.index = 0

    def _skip_blank(self) -> None:
        while self.index < len(self.lines):
            stripped = self.lines[self.index].strip()

            if stripped and not stripped.startswith("#"):
                return

            self.index += 1

    def _peek(self) -> tuple[int, str] | None:
        self._skip_blank()

        if self.index >= len(self.lines):
            return None

        raw = self.lines[self.index]
        content = raw.lstrip(" ")

        if content.startswith("\t"):
            raise WorkflowParseError(
                f"line {self.index + 1}: tab indentation"
            )

        return len(raw) - len(content), content.rstrip()

    def parse(self) -> object:
        first = self._peek()

        if first is None:
            raise WorkflowParseError("empty workflow")

        node = self._node(first[0])

        if self._peek() is not None:
            raise WorkflowParseError(
                f"line {self.index + 1}: unexpected indentation"
            )

        return node

    def _node(self, indent: int) -> object:
        peeked = self._peek()
        assert peeked is not None

        if peeked[1] == "-" or peeked[1].startswith("- "):
            return self._sequence(indent)

        return self._mapping(indent, None)

    def _sequence(self, indent: int) -> list[object]:
        items: list[object] = []

        while (peeked := self._peek()) and peeked[0] == indent:
            content = peeked[1]

            if not (content == "-" or content.startswith("- ")):
                break

            rest = content[1:].lstrip(" ")

            if not rest or rest.startswith("#"):
                self.index += 1
                items.append(self._child(indent))
            elif _YAML_KEY_RE.match(rest):
                items.append(
                    self._mapping(indent + len(content) - len(rest), rest)
                )
            else:
                self.index += 1
                items.append(_yaml_scalar(_strip_yaml_comment(rest)))

        return items

    def _child(self, indent: int) -> object:
        peeked = self._peek()

        if peeked is None:
            return ""

        if peeked[0] > indent:
            return self._node(peeked[0])

        if peeked[0] == indent and (
            peeked[1] == "-" or peeked[1].startswith("- ")
        ):
            return self._sequence(indent)

        return ""

    def _mapping(self, indent: int, first: str | None) -> dict[str, object]:
        mapping: dict[str, object] = {}

        while True:
            if first is None:
                peeked = self._peek()

                if peeked is None or peeked[0] != indent:
                    break

                content = peeked[1]

                if content == "-" or content.startswith("- "):
                    break
            else:
                content, first = first, None

            match = _YAML_KEY_RE.match(content)

            if not match:
                raise WorkflowParseError(
                    f"line {self.index + 1}: expected 'key: value', "
                    f"got {content!r}"
                )

            key = _yaml_scalar(match.group("key"))

            if key in mapping:
                raise WorkflowParseError(
                    f"line {self.index + 1}: duplicate key {key!r}"
                )

            rest = _strip_yaml_comment(match.group("rest") or "")
            self.index += 1

            if not rest:
                mapping[key] = self._child(indent)
            elif rest[0] in "|>":
                if not re.fullmatch(r"[|>][+-]?", rest):
                    raise WorkflowParseError(
                        f"line {self.index}: unsupported block header "
                        f"{rest!r}"
                    )
                mapping[key] = self._block_scalar(indent)
            else:
                mapping[key] = _yaml_scalar(rest)

        return mapping

    def _block_scalar(self, indent: int) -> str:
        body: list[str] = []
        block_indent: int | None = None

        while self.index < len(self.lines):
            raw = self.lines[self.index]

            if not raw.strip():
                body.append("")
                self.index += 1
                continue

            current = len(raw) - len(raw.lstrip(" "))

            if current <= indent:
                break

            if block_indent is None:
                block_indent = current

            if current < block_indent:
                raise WorkflowParseError(
                    f"line {self.index + 1}: block scalar under-indented"
                )

            body.append(raw[block_indent:])
            self.index += 1

        return "\n".join(body).strip("\n")


def parse_workflow(text: str) -> dict[str, object]:
    document = _BlockYaml(text).parse()

    if not isinstance(document, dict):
        raise WorkflowParseError("workflow root must be a mapping")

    return document


def _shell_lines(script: object) -> list[str]:
    """Executable shell lines with comments and spacing normalised."""

    if not isinstance(script, str):
        return []

    return [
        " ".join(line.split())
        for line in script.splitlines()
        if line.strip() and not line.strip().startswith("#")
    ]


def _strings(node: object, prefix: str = "") -> list[str]:
    """Flatten parsed YAML to ``key: value`` lines (comments excluded)."""

    if isinstance(node, dict):
        out: list[str] = []

        for key, value in node.items():
            if isinstance(value, str):
                lines = (
                    _shell_lines(value) if key == "run" else [value]
                )
                out.extend(f"{key}: {line}" for line in lines)
            else:
                out.append(f"{key}:")
                out.extend(_strings(value))

        return out

    if isinstance(node, list):
        return [line for item in node for line in _strings(item)]

    return [str(node)]


def _mapping_at(node: object, *path: str) -> dict[str, object]:
    for key in path:
        node = node.get(key) if isinstance(node, dict) else None

    return node if isinstance(node, dict) else {}


def _step_index(
    steps: list[dict[str, object]],
    predicate,
) -> int | None:
    return next(
        (index for index, step in enumerate(steps) if predicate(step)),
        None,
    )


def _runs_lines(step: dict[str, object], *lines: str) -> bool:
    executable = _shell_lines(step.get("run"))
    return all(line in executable for line in lines)


def _llvm_pin_step_indexes(
    steps: list[dict[str, object]],
) -> tuple[int | None, int | None]:
    """Indexes of the pinned-archive cache step and the install step."""

    cache = _step_index(
        steps,
        lambda step: str(step.get("uses", "")).startswith("actions/cache@")
        and _mapping_at(step, "with").get("path") == LLVM_ARCHIVE_CACHE_PATH
        and _mapping_at(step, "with").get("key") == LLVM_ARCHIVE_CACHE_KEY,
    )
    install = _step_index(
        steps,
        lambda step: _runs_lines(step, *LINUX_LLVM_INSTALL_LINES)
        and _mapping_at(step, "env").get("LOGICODEX_LLVM_CACHE")
        == LLVM_ARCHIVE_CACHE_PATH,
    )
    return cache, install


def _linux_llvm_text_errors(label: str, strings: list[str]) -> list[str]:
    """Reject live apt/hard-coded LLVM text in parsed (comment-free) YAML."""

    flat = "\n".join(strings)
    errors = [
        f"{label} must not contain live LLVM install text {marker!r}; "
        f"Linux LLVM comes from {LLVM_LOCK} via {LLVM_INSTALL_SCRIPT}"
        for marker in LINUX_LLVM_FORBIDDEN_LIVE_TEXT
        if marker in flat
    ]

    if LINUX_LLVM_PATCH_LITERAL.search(flat):
        errors.append(
            f"{label} must not hard-code an LLVM 23.1.x patch version; "
            f"read it from {LLVM_LOCK}"
        )

    return errors


def validate_llvm_lock(root: Path) -> list[str]:
    """Check toolchain/llvm.lock.json and the installer that reads it."""

    prefix = f"{LLVM_LOCK}: "

    try:
        raw = read_text(root, LLVM_LOCK)
    except ValidationError as error:
        return error.errors

    try:
        lock = json.loads(raw)
    except ValueError as error:
        return [prefix + f"invalid JSON: {error}"]

    if not isinstance(lock, dict):
        return [prefix + "root must be an object"]

    errors: list[str] = []

    if lock.get("schema_version") != 1:
        errors.append(prefix + "schema_version must be 1")

    version = lock.get("llvm_version")
    version = version if isinstance(version, str) else ""

    if not re.fullmatch(
        re.escape(APPROVED_LLVM_MAJOR) + r"\.1\.[0-9]+",
        version,
    ):
        errors.append(
            prefix + f"llvm_version must be an official "
            f"{APPROVED_LLVM_MAJOR}.1.x release, got {version!r}"
        )

    if lock.get("release_tag") != f"llvmorg-{version}":
        errors.append(prefix + "release_tag must be llvmorg-<llvm_version>")

    platforms = lock.get("platforms")
    platforms = platforms if isinstance(platforms, dict) else {}
    linux = platforms.get("linux-x64")
    linux = linux if isinstance(linux, dict) else {}
    asset = f"LLVM-{version}-Linux-X64.tar.xz"
    url = f"{LLVM_RELEASE_URL_PREFIX}llvmorg-{version}/{asset}"

    expected = {
        "status": "pinned",
        "asset_name": asset,
        "url": url,
        "attestation_bundle_name": asset + ".jsonl",
        "attestation_bundle_url": url + ".jsonl",
        "attestation_repo": "llvm/llvm-project",
        "archive_root_dir": f"LLVM-{version}-Linux-X64",
    }

    for key, value in expected.items():
        if linux.get(key) != value:
            errors.append(
                prefix + f"platforms.linux-x64.{key} must be {value!r}, "
                f"got {linux.get(key)!r}"
            )

    sha256 = linux.get("sha256")

    if not (
        isinstance(sha256, str)
        and re.fullmatch(r"[0-9a-f]{64}", sha256)
    ):
        errors.append(
            prefix + "platforms.linux-x64.sha256 must be 64 lowercase "
            "hex characters"
        )

    macos = platforms.get("macos")

    if not (isinstance(macos, dict) and isinstance(macos.get("status"), str)):
        errors.append(prefix + "platforms.macos.status is required")

    try:
        installer = read_text(root, LLVM_INSTALL_SCRIPT)
    except ValidationError as error:
        errors.extend(error.errors)
    else:
        if "toolchain/llvm.lock.json" not in installer:
            errors.append(
                f"{LLVM_INSTALL_SCRIPT}: must read {LLVM_LOCK}"
            )

    return errors


def _ci_job_blocks(text: str) -> tuple[list[str], dict[str, list[str]]]:
    """Comment-free lines of ci.yml and the stripped lines of each job.

    ci.yml uses flow sequences the strict release parser rejects, so it
    is checked line-wise; whole-line comments never count.
    """

    lines = [
        line.rstrip()
        for line in text.splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]
    jobs: dict[str, list[str]] = {}
    in_jobs = False
    current: str | None = None

    for line in lines:
        if not line.startswith(" "):
            in_jobs = line == "jobs:"
            current = None
            continue

        match = re.fullmatch(r"  ([A-Za-z0-9_-]+):", line)

        if in_jobs and match:
            current = match.group(1)
            jobs[current] = []
        elif in_jobs and current is not None:
            jobs[current].append(line.strip())

    return lines, jobs


def validate_ci_workflow(root: Path) -> list[str]:
    """Check that every ci.yml job installs the pinned Linux LLVM."""

    relative = ".github/workflows/ci.yml"
    prefix = f"{relative}: "

    try:
        text = read_text(root, relative)
    except ValidationError as error:
        return error.errors

    lines, jobs = _ci_job_blocks(text)
    errors = _linux_llvm_text_errors(relative, lines)

    for line in lines:
        if re.match(r"\s*(LLVM_SYS_[0-9]+_PREFIX|LLVM_CONFIG_PATH):", line):
            errors.append(
                prefix + "must not set LLVM prefix variables statically; "
                f"{LLVM_INSTALL_SCRIPT} exports them through GITHUB_ENV"
            )

    cache_lines = (
        f"key: {LLVM_ARCHIVE_CACHE_KEY}",
        f"path: {LLVM_ARCHIVE_CACHE_PATH}",
    )
    install_lines = (
        f"LOGICODEX_LLVM_CACHE: {LLVM_ARCHIVE_CACHE_PATH}",
        *LINUX_LLVM_INSTALL_LINES,
    )

    for job_name in CI_LLVM_JOBS:
        block = [" ".join(line.split()) for line in jobs.get(job_name, [])]

        if any(line not in block for line in (*cache_lines, *install_lines)):
            errors.append(
                prefix + f"{job_name} must restore the pinned LLVM "
                f"archive cache and install it with {LLVM_INSTALL_SCRIPT}"
            )
            continue

        if block.index(cache_lines[0]) > block.index(install_lines[1]):
            errors.append(
                prefix + f"{job_name} must restore the LLVM archive "
                "cache before installing LLVM"
            )

        if any(line.startswith("- name: Verify LLVM") for line in block) and any(
            line not in block for line in LINUX_LLVM_VERIFY_LINES
        ):
            errors.append(
                prefix + f"{job_name} LLVM verification must compare "
                f"llvm-config against {LLVM_LOCK}"
            )

    return errors


def _validate_build_job(
    job_name: str,
    job: dict[str, object],
    prefix: str,
) -> list[str]:
    errors: list[str] = []
    runner = RELEASE_BUILD_JOBS[job_name]
    linux = job_name == "build-linux"

    if job.get("runs-on") != runner:
        errors.append(prefix + f"{job_name} must run on {runner}")

    if "if" in job:
        errors.append(
            prefix + f"{job_name} must not be conditional; build jobs "
            "always run"
        )

    flat = "\n".join(_strings(job))

    for marker in PUBLISH_ONLY_MARKERS:
        if marker in flat:
            errors.append(
                prefix + f"{job_name} must not reference {marker!r}"
            )

    raw_steps = job.get("steps")
    steps = (
        [step for step in raw_steps if isinstance(step, dict)]
        if isinstance(raw_steps, list)
        else []
    )

    if not steps or len(steps) != len(raw_steps):
        errors.append(prefix + f"{job_name} steps must be a list of mappings")

    def missing(marker: str) -> None:
        errors.append(
            prefix + f"{job_name} missing toolchain marker {marker!r}"
        )

    triple_line = (
        "[[ \"$(rustc -vV | awk '$1 == \"host:\" {print $2}')\" "
        f"== '{RELEASE_TRIPLES[job_name]}' ]]"
    )
    arch_line = (
        "file target/release/logicodex | grep -Fq "
        f"'{RELEASE_BINARY_ARCH[job_name]}'"
    )
    cache_marker = RELEASE_CACHE_KEY_MARKERS[job_name]

    if linux:
        errors.extend(
            _linux_llvm_text_errors(prefix + job_name, _strings(job))
        )

        llvm_cache, llvm_install = _llvm_pin_step_indexes(steps)

        if llvm_cache is None:
            missing(f"actions/cache key: {LLVM_ARCHIVE_CACHE_KEY}")

        if llvm_install is None:
            for line in LINUX_LLVM_INSTALL_LINES:
                missing(line)

        if None not in (llvm_cache, llvm_install) and not (
            llvm_cache < llvm_install
        ):
            errors.append(
                prefix + f"{job_name} must restore the LLVM archive "
                "cache before installing LLVM"
            )

        llvm_verify_lines: tuple[str, ...] = LINUX_LLVM_VERIFY_LINES
    else:
        if job_name == "build-macos-x86":
            install_lines = RELEASE_MACPORTS_INSTALL_LINES
            env_lines = RELEASE_MACPORTS_ENV_LINES
        else:
            install_lines = RELEASE_MACOS_INSTALL_LINES
            env_lines = RELEASE_MACOS_ENV_LINES

        brew = _step_index(
            steps,
            lambda step: _runs_lines(step, *install_lines),
        )
        llvm_env = _step_index(
            steps,
            lambda step: _runs_lines(step, *env_lines),
        )

        if brew is None:
            for line in install_lines:
                missing(line)

        if llvm_env is None:
            for line in env_lines:
                missing(line)

        if None not in (brew, llvm_env) and not brew < llvm_env:
            errors.append(
                prefix + f"{job_name} must install LLVM before "
                "exporting its environment"
            )

        llvm_install = llvm_env
        llvm_verify_lines = (RELEASE_MACOS_VERIFY_LINE,)

    rust_install = _step_index(
        steps,
        lambda step: step.get("uses") == RUST_TOOLCHAIN_ACTION,
    )
    verify = _step_index(
        steps,
        lambda step: _runs_lines(
            step,
            *RELEASE_VERIFY_LINES,
            *llvm_verify_lines,
            triple_line,
        ),
    )
    cache = _step_index(
        steps,
        lambda step: str(step.get("uses", "")).startswith("actions/cache@")
        and cache_marker in str(_mapping_at(step, "with").get("key", ""))
        and cache_marker in str(
            _mapping_at(step, "with").get("restore-keys", "")
        ),
    )
    build = _step_index(
        steps,
        lambda step: _shell_lines(step.get("run")) == [RELEASE_BUILD_COMMAND],
    )
    arch = _step_index(
        steps,
        lambda step: _runs_lines(step, arch_line),
    )

    if rust_install is None:
        missing(f"uses: {RUST_TOOLCHAIN_ACTION}")

    if verify is None:
        for line in (*RELEASE_VERIFY_LINES, *llvm_verify_lines, triple_line):
            missing(line)

    if cache is None:
        missing(cache_marker)

    if build is None:
        missing(f"run: {RELEASE_BUILD_COMMAND}")

    if arch is None:
        missing(arch_line)

    order = [llvm_install, rust_install, verify, build, arch]

    if None not in order and order != sorted(order):
        errors.append(
            prefix + f"{job_name} steps must run LLVM setup, Rust "
            "install, toolchain verification, release build, then "
            "binary verification in order"
        )

    return errors


def validate_release_workflow(root: Path) -> list[str]:
    """Check the release toolchain and fail-closed publication gate.

    The workflow is parsed into its job/step structure, so markers in
    comments, shell comments, or unrelated steps do not satisfy it.
    """

    prefix = f"{RELEASE_WORKFLOW}: "

    try:
        text = read_text(root, RELEASE_WORKFLOW)
    except ValidationError as error:
        return error.errors

    try:
        workflow = parse_workflow(text)
    except WorkflowParseError as error:
        return [prefix + f"unparseable workflow structure: {error}"]

    errors: list[str] = []
    jobs = _mapping_at(workflow, "jobs")

    if not jobs:
        return [prefix + "jobs section missing"]

    if workflow.get("permissions") != {"contents": "read"}:
        errors.append(prefix + "global permissions must be contents: read")

    if "contents: write" in "\n".join(
        _strings({key: value for key, value in workflow.items() if key != "jobs"})
    ):
        errors.append(prefix + "contents: write outside the release job")

    inputs = _mapping_at(workflow, "on", "workflow_dispatch", "inputs")
    tag = _mapping_at(inputs, "tag")
    publish = _mapping_at(inputs, "publish")

    if not (tag.get("required") == "true" and tag.get("type") == "string"):
        errors.append(prefix + "dispatch input tag must be a required string")

    if not (
        publish.get("required") == "true"
        and publish.get("type") == "boolean"
        and publish.get("default") == "false"
    ):
        errors.append(
            prefix
            + "dispatch input publish must be a required boolean "
            "defaulting to false"
        )

    expected_jobs = set(RELEASE_BUILD_JOBS) | {"release"}

    if set(jobs) != expected_jobs:
        errors.append(
            prefix
            + f"jobs must be exactly {sorted(expected_jobs)}, "
            f"found {sorted(jobs)}"
        )

    for job_name in RELEASE_BUILD_JOBS:
        job = jobs.get(job_name)

        if not isinstance(job, dict):
            errors.append(prefix + f"{job_name} job missing")
            continue

        errors.extend(_validate_build_job(job_name, job, prefix))

    release = jobs.get("release")
    release = release if isinstance(release, dict) else {}

    if release.get("if") != RELEASE_PUBLISH_CONDITION:
        errors.append(
            prefix + "release job must carry the exact fail-closed "
            "publication condition"
        )

    needs = release.get("needs")

    if not (
        isinstance(needs, list)
        and sorted(needs) == sorted(RELEASE_BUILD_JOBS)
    ):
        errors.append(prefix + "release job must need every build job")

    if release.get("environment") != "alpha-releases":
        errors.append(prefix + "release job missing 'environment: alpha-releases'")

    if release.get("permissions") != {"contents": "write"}:
        errors.append(
            prefix + "release job missing 'permissions:\\n  contents: write'"
        )

    release_steps = release.get("steps")
    publish_steps = [
        step
        for step in (release_steps if isinstance(release_steps, list) else [])
        if isinstance(step, dict)
        and str(step.get("uses", "")).startswith(RELEASE_ACTION_PREFIX)
    ]

    if len(publish_steps) != 1:
        errors.append(
            prefix + f"release job must publish with exactly one "
            f"{RELEASE_ACTION_PREFIX} step"
        )

    for job_name, job in jobs.items():
        if job_name == "release" or job_name in RELEASE_BUILD_JOBS:
            continue

        flat = "\n".join(_strings(job))

        for marker in PUBLISH_ONLY_MARKERS:
            if marker in flat:
                errors.append(
                    prefix + f"{marker!r} must appear only inside the "
                    "release job"
                )

    return errors


ACTIVE_RELEASE_NAME_DIRS = ("src", "tests", "benches", "fuzz")

# No leading boundary: markers embedded after letters or digits
# (`compileV130Pipeline`, `legacyv130_check`) are release-tagged too.
ACTIVE_RELEASE_NAME_RE = re.compile(
    r"v(?:1[._]?[0-9]{2}|[0-9]{3})(?![0-9])",
    re.IGNORECASE,
)

# OD-MOD-BC-LV1-CLI-MARKERS-01: removed by MOD-LV2; every entry must be deleted there.
# Exact lines (indentation included, matched byte for byte). An entry is
# allowed once per listing; an absent entry is a stale exception and fails.
_PIPELINE_ARG_LINES = (
    '            default_value = "v1.30",',
    '            help = "Compatibility selector: v1.30 (canonical name) '
    "or v1.21 (deprecated alias); both use the single HIR engine"
    '"',
)
RELEASE_NAME_DEFERRED_TO_MOD_LV2: dict[str, tuple[str, ...]] = {
    "src/main.rs": (
        # `compile` and `check` each carry the `--pipeline` argument.
        _PIPELINE_ARG_LINES[0],
        _PIPELINE_ARG_LINES[1],
        _PIPELINE_ARG_LINES[0],
        _PIPELINE_ARG_LINES[1],
        '        name = "v130-check",',
        '        about = "Run the compatibility subsystem self-check '
        '(legacy command name: v130-check)"',
    ),
    "src/parser.rs": (
        '            "v1.30" | "V130" | "130" => Ok(CompilerPipeline::Hir),',
        "            // `v1.21` is a deprecated alias; there is now a "
        "single engine.",
        '            "v1.21" | "V121" | "121" => Ok(CompilerPipeline::Hir),',
    ),
    "tests/fixtures/nr3_m2/render_pins.json": (
        '      "en": "unrecognized pipeline: <pipeline>. '
        'Expected: v1.30"',
    ),
}


def validate_active_release_names(root: Path) -> list[str]:
    """Reject release-tagged identifiers in active code, tests, benches, fuzz."""

    errors: list[str] = []
    used: dict[str, Counter[bytes]] = {
        relative: Counter()
        for relative in RELEASE_NAME_DEFERRED_TO_MOD_LV2
    }

    for directory in ACTIVE_RELEASE_NAME_DIRS:
        base = root / directory

        if not base.is_dir():
            continue

        def walk_failed(error: OSError) -> None:
            errors.append(
                f"{Path(error.filename or base).relative_to(root).as_posix()}: "
                f"release-name scan could not traverse: {error.strerror}"
            )

        for current, dirs, files in os.walk(base, onerror=walk_failed):
            dirs[:] = [name for name in dirs if name != "target"]

            for name in (*dirs, *files):
                if ACTIVE_RELEASE_NAME_RE.search(name):
                    errors.append(
                        f"{(Path(current) / name).relative_to(root).as_posix()}: "
                        "release-tagged path name in active code"
                    )

            for name in files:
                path = Path(current) / name
                relative = path.relative_to(root).as_posix()
                permitted = Counter(
                    line.encode("utf-8")
                    for line in RELEASE_NAME_DEFERRED_TO_MOD_LV2.get(
                        relative,
                        (),
                    )
                )

                try:
                    data = path.read_bytes()
                except OSError as error:
                    errors.append(
                        f"{relative}: release-name scan could not read "
                        f"file: {error.strerror}"
                    )
                    continue

                for number, line in enumerate(
                    data.split(b"\n"),
                    1,
                ):
                    text = line.decode("utf-8", errors="replace")

                    if not ACTIVE_RELEASE_NAME_RE.search(text):
                        continue

                    if permitted[line] > 0:
                        permitted[line] -= 1
                        used[relative][line] += 1
                        continue

                    errors.append(
                        f"{relative}:{number}: release-tagged "
                        f"identifier in active code: {text.strip()!r}"
                    )

    for relative, lines in RELEASE_NAME_DEFERRED_TO_MOD_LV2.items():
        for line, count in Counter(
            entry.encode("utf-8") for entry in lines
        ).items():
            if used[relative][line] != count:
                errors.append(
                    f"{relative}: stale release-name exception "
                    f"(expected {count}, found {used[relative][line]}): "
                    f"{line.decode('utf-8')!r}"
                )

    return errors


def validate_repository(
    root: Path,
    base_sha: str | None = None,
) -> ValidationSummary:
    errors: list[str] = []
    version = cargo_version(root)

    try:
        toolchain_summary = validate_toolchain_references(
            root,
            base_sha,
        )
    except RuntimeVersionValidationError as error:
        errors.extend(error.errors)
        toolchain_summary = None

    errors.extend(validate_release_workflow(root))
    errors.extend(validate_llvm_lock(root))
    errors.extend(validate_ci_workflow(root))
    errors.extend(validate_active_release_names(root))

    try:
        runtime_summary = (
            validate_active_runtime_labels(root)
        )
    except RuntimeVersionValidationError as error:
        errors.extend(error.errors)
        runtime_summary = None

    surfaces: dict[str, str] = {}

    for relative in PRIMARY_SURFACES:
        try:
            surfaces[relative] = read_text(
                root,
                relative,
            )
        except ValidationError as error:
            errors.extend(error.errors)

    for relative, text in surfaces.items():
        for pattern in FORBIDDEN_CURRENT_CLAIMS:
            for match in pattern.finditer(text):
                line = text.count(
                    "\n",
                    0,
                    match.start(),
                ) + 1

                errors.append(
                    f"{relative}:{line}: stale active "
                    f"version claim: {match.group(0)!r}"
                )

    main = surfaces.get("src/main.rs", "")

    if main.count('env!("CARGO_PKG_VERSION")') < 3:
        errors.append(
            "src/main.rs must derive banner, long version, "
            "and Clap version from CARGO_PKG_VERSION"
        )

    compatibility_markers = (
        'default_value = "v1.30"',
        'name = "v130-check"',
        "CompilerPipeline::Hir",
    )

    for marker in compatibility_markers:
        if marker not in main:
            errors.append(
                "src/main.rs compatibility marker missing: "
                + marker
            )

    security = surfaces.get(
        ".github/SECURITY.md",
        "",
    )

    expected_security = (
        f"| v{version} (current Cargo release authority) "
        "| ✅ Current — best-effort alpha security support |"
    )

    if expected_security not in security:
        errors.append(
            ".github/SECURITY.md does not identify the "
            "Cargo version as current authority"
        )

    expected_current_markers = {
        "docs/VS_CODE_EXTENSION.md":
            f"current Logicodex v{version}",
        "docs/wiki/README.md":
            f"Logicodex Documentation — v{version}",
        "extensions/vscode-logicodex/README.md":
            f"current Logicodex v{version}",
        "extensions/vscode-logicodex/package.json":
            f"current Logicodex v{version}",
    }

    for relative, marker in expected_current_markers.items():
        if marker not in surfaces.get(relative, ""):
            errors.append(
                f"{relative}: canonical version marker missing"
            )

    guide = surfaces.get(
        "docs/guide/src/title.md",
        "",
    )

    if (
        "**Historical guide baseline:** v1.45.0-alpha "
        "(non-authoritative)"
        not in guide
    ):
        errors.append(
            "stale guide must label v1.45 as a historical, "
            "non-authoritative baseline"
        )

    reflex = surfaces.get(
        "docs/examples/REFLEX_ENGINE_EXAMPLES.md",
        "",
    )

    if (
        "current single HIR compiler path"
        not in reflex
        or "deprecated compatibility alias"
        not in reflex
    ):
        errors.append(
            "reflex examples must describe the current "
            "single-engine compatibility boundary"
        )

    preview = surfaces.get(
        "extensions/vscode-logicodex/"
        "src/previewNormalizer.ts",
        "",
    )

    if (
        "current single HIR compiler path is authoritative"
        not in preview
    ):
        errors.append(
            "Side View notice must point to the current "
            "single HIR compiler path"
        )

    for relative, expected_classification in (
        HISTORICAL_ZONE_REQUIREMENTS
    ):
        try:
            marker = read_text(root, relative)
        except ValidationError:
            errors.append(
                f"historical zone marker missing: {relative}"
            )
            continue

        expected_marker = (
            "Classification: "
            f"`{expected_classification}`"
        )

        if expected_marker not in marker:
            errors.append(
                "historical zone classification mismatch: "
                f"{relative} must contain {expected_marker!r}"
            )

    for relative in HOOK_FILES:
        try:
            hook = read_text(root, relative)
        except ValidationError as error:
            errors.extend(error.errors)
            continue

        for script in (
            "test_version_reference_hygiene.py",
            "verify_version_reference_hygiene.py",
        ):
            if script not in hook:
                errors.append(
                    f"{relative}: missing gate for {script}"
                )

        if 'BASE_SHA="${BASE_SHA:-}"' not in hook:
            errors.append(
                f"{relative}: version hygiene gate must forward BASE_SHA"
            )

    ci = read_text(
        root,
        ".github/workflows/ci.yml",
    )

    for hook in HOOK_FILES:
        for script in (
            "test_version_reference_hygiene.py",
            "verify_version_reference_hygiene.py",
        ):
            expected = (
                f"grep -Fq '{script}' {hook}"
            )

            if expected not in ci:
                errors.append(
                    ".github/workflows/ci.yml: "
                    f"missing hook assertion: {expected}"
                )

        expected = f"grep -Fq 'BASE_SHA=\"${{BASE_SHA:-}}\"' {hook}"

        if expected not in ci:
            errors.append(
                ".github/workflows/ci.yml: "
                f"missing hook assertion: {expected}"
            )

    for script in (
        "test_version_reference_hygiene.py",
        "verify_version_reference_hygiene.py",
    ):
        expected = f"python3 -B scripts/dev/{script}"

        if expected not in ci:
            errors.append(
                ".github/workflows/ci.yml: "
                f"must execute {expected}"
            )

    if errors:
        raise ValidationError(errors)

    assert runtime_summary is not None
    assert toolchain_summary is not None

    return ValidationSummary(
        cargo_version=version,
        checked_surfaces=len(surfaces),
        compatibility_selectors=3,
        active_runtime_surfaces=(
            runtime_summary.checked_surfaces
        ),
        generated_version_authorities=(
            runtime_summary.generated_version_authorities
        ),
        historical_zone_markers=len(
            HISTORICAL_ZONE_REQUIREMENTS
        ),
        toolchain_scanned_paths=(
            toolchain_summary.scanned_paths
        ),
        toolchain_staged_blobs=(
            toolchain_summary.staged_blobs
        ),
        toolchain_historical_exceptions=(
            toolchain_summary.historical_exceptions
        ),
        toolchain_base_sha=toolchain_summary.base_sha,
        release_workflow_jobs=len(RELEASE_BUILD_JOBS) + 1,
    )


def main() -> int:
    root = Path(
        sys.argv[1]
        if len(sys.argv) > 1
        else "."
    ).resolve()

    base_sha = os.environ.get("BASE_SHA", "").strip() or None

    try:
        summary = validate_repository(root, base_sha)
    except ValidationError as error:
        for message in error.errors:
            print(
                f"version_reference_hygiene_error={message}",
                file=sys.stderr,
            )

        return 1

    print(
        "version_reference_hygiene=PASS"
    )
    print(
        f"cargo_version={summary.cargo_version}"
    )
    print(
        f"checked_surfaces={summary.checked_surfaces}"
    )
    print(
        "compatibility_selectors_preserved="
        f"{summary.compatibility_selectors}"
    )
    print(
        "active_runtime_surfaces="
        f"{summary.active_runtime_surfaces}"
    )
    print(
        "generated_version_authorities="
        f"{summary.generated_version_authorities}"
    )
    print(
        "historical_zone_markers="
        f"{summary.historical_zone_markers}"
    )
    print(
        "toolchain_scanned_paths="
        f"{summary.toolchain_scanned_paths}"
    )
    print(
        "toolchain_policy="
        f"llvm{APPROVED_LLVM_MAJOR},rust{APPROVED_RUST_MINOR}"
    )
    print(
        "toolchain_staged_blobs="
        f"{summary.toolchain_staged_blobs}"
    )
    print(
        "toolchain_historical_exceptions="
        f"{summary.toolchain_historical_exceptions}"
    )
    print(
        "toolchain_base_sha="
        f"{summary.toolchain_base_sha or 'unset'}"
    )
    print(
        "release_workflow_contract=PASS "
        f"jobs={summary.release_workflow_jobs}"
    )

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
