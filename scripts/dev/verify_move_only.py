#!/usr/bin/env python3
"""MOD-01 move-only checker.

Strict mode proves a range only relocates complete top-level Rust items (or
identical structural `mod`/`use` lines) between allowlisted files. Bootstrap
mode permits only the enumerated new MOD-01 files. Exit 0 pass, 1 policy
mismatch, 2 usage/git error.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

SCHEMA = "mod-bc-move-allowlist-v1"
ITEM_KINDS = {"fn", "struct", "enum", "type", "impl", "mod", "const", "static", "trait", "union"}
MODIFIERS = {"unsafe", "async", "default"}
WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")


class GitError(Exception):
    pass


# ---------------------------------------------------------------- scanner
def mask(text: str) -> str:
    """Blank comments, strings and char literals; keep length and newlines."""
    out = list(text)
    n = len(text)

    def blank(a: int, b: int) -> None:
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "

    i = 0
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            blank(i, j)
            i = j
        elif text.startswith("/*", i):
            depth, j = 1, i + 2
            while depth and j < n:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(i, j)
            i = j
        elif c in "rb" and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")) and re.match(r'b?r#*"', text[i:i + 12]):
            m = re.match(r'b?r(#*)"', text[i:])
            end = text.find('"' + m.group(1), i + m.end())
            j = n if end < 0 else end + 1 + len(m.group(1))
            blank(i, j)
            i = j
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            blank(i, min(j + 1, n))
            i = j + 1
        elif c == "'":
            m = re.match(r"'(\\.[^']*|[^\\'])'", text[i:])
            if m:
                blank(i, i + m.end())
                i += m.end()
            else:
                i += 1
        else:
            i += 1
    return "".join(out)


def norm(text: str) -> str:
    """Whitespace-only normalization: trim lines, drop blank lines."""
    return "\n".join(line.strip() for line in text.splitlines() if line.strip())


def classify(seg: str) -> str:
    i, n = 0, len(seg)
    while True:
        while i < n and seg[i].isspace():
            i += 1
        if seg.startswith("#", i):
            i += 1
            if seg.startswith("!", i):
                i += 1
            while seg[i].isspace():
                i += 1
            depth = 0
            while i < n:
                depth += (seg[i] == "[") - (seg[i] == "]")
                i += 1
                if depth == 0:
                    break
            continue
        break
    rest = seg[i:]
    m = re.match(r"pub\b\s*(\([^)]*\))?", rest)
    if m:
        rest = rest[m.end():]
    words = WORD.findall(rest[:200])
    k = 0
    while k < len(words) and (words[k] in MODIFIERS or (words[k] == "const" and k + 1 < len(words) and words[k + 1] in MODIFIERS | {"fn", "extern"})):
        k += 1
    if k < len(words) and words[k] == "extern" and k + 1 < len(words) and words[k + 1] == "fn":
        k += 1
    word = words[k] if k < len(words) else ""
    if word == "use":
        return "use"
    if word == "mod" and seg.rstrip().endswith(";"):
        return "modline"
    if word == "macro_rules":
        return "macro"
    return word if word in ITEM_KINDS else "unknown"


def split_items(text: str):
    """Return (items, residual). item = (kind, normalized text, line)."""
    masked = mask(text)
    n = len(text)
    items, residual = [], []
    i, prev_end = 0, 0
    while i < n:
        if masked[i].isspace():
            i += 1
            continue
        start, depth, j = i, 0, i
        while j < n:
            ch = masked[j]
            if ch in "([{":
                depth += 1
            elif ch in ")]}":
                depth -= 1
                if depth == 0 and ch == "}":
                    k = j + 1
                    while k < n and masked[k].isspace():
                        k += 1
                    if k < n and masked[k] == ";":
                        j = k
                    j += 1
                    break
                if depth < 0:
                    raise ValueError(f"unbalanced delimiter at line {text.count(chr(10), 0, j) + 1}")
            elif ch == ";" and depth == 0:
                j += 1
                break
            j += 1
        else:
            raise ValueError(f"unterminated item at line {text.count(chr(10), 0, start) + 1}")
        seg_start = start
        while True:  # attach directly adjacent `//` / `///` comment lines
            ls = text.rfind("\n", 0, seg_start - 1) + 1 if seg_start > 0 else 0
            prev = text[ls:seg_start - 1] if seg_start > 0 else ""
            if seg_start > prev_end and ls >= prev_end and prev.strip().startswith("//") and not prev.strip().startswith("//!"):
                seg_start = ls
            else:
                break
        body = text[seg_start:j]
        items.append((classify(masked[start:j]), norm(body), text.count("\n", 0, seg_start) + 1))
        gap = text[prev_end:seg_start]
        residual.extend(l.strip() for l in gap.splitlines() if l.strip())
        prev_end, i = j, j
    residual.extend(l.strip() for l in text[prev_end:].splitlines() if l.strip())
    return items, residual


def strip_vis(item_text: str) -> str:
    return re.sub(r"\bpub\b(\s*\([^)]*\))?\s*", "", item_text, count=1)


# --------------------------------------------------------------- matching
def check_move(files: dict) -> list:
    """files: path -> (base_text|None, head_text|None). Returns mismatch strings."""
    problems = []
    removed, added = [], []
    base_total, head_total = Counter(), Counter()
    # Byte-identical whole-file renames: exempt only a unique 1:1 delete/add pair.
    dels = Counter(b for b, h in files.values() if h is None and b is not None)
    adds = Counter(h for b, h in files.values() if b is None and h is not None)
    exempt = {p for p, (b, h) in files.items()
              if (h is None and dels[b] == 1 and adds[b] == 1) or (b is None and adds[h] == 1 and dels[h] == 1)}
    for path, (base, head) in sorted(files.items()):
        if path in exempt:
            continue
        try:
            bi, br = split_items(base or "")
            hi, hr = split_items(head or "")
        except ValueError as e:
            problems.append(f"{path}:1: unparsable ({e})")
            continue
        if base is not None and head is not None and br != hr:
            problems.append(f"{path}:1: non-item text (comments/attributes) changed")
        elif base is None or head is None:
            for res in (br if head is None else hr):
                problems.append(f"{path}:1: non-item text cannot move: {res}")
        base_total.update(t for _, t, _ in bi)
        head_total.update(t for _, t, _ in hi)
        cb, ch = Counter(t for _, t, _ in bi), Counter(t for _, t, _ in hi)
        common = cb & ch
        def retained(items):
            left, out = Counter(common), []
            for _, t, _ in items:
                if left[t] > 0:
                    left[t] -= 1
                    out.append(t)
            return out

        if retained(bi) != retained(hi):
            problems.append(f"{path}:1: reordering of retained items")
        for kind, t, line in bi:
            if cb[t] > common[t]:
                cb[t] -= 1
                removed.append((path, line, kind, t))
        for kind, t, line in hi:
            if ch[t] > common[t]:
                ch[t] -= 1
                added.append((path, line, kind, t))
    pool = Counter(t for *_, t in added)
    gone = Counter(t for *_, t in removed)
    for path, line, kind, t in removed + added:
        first = t.splitlines()[0][:100]
        if kind == "unknown":
            problems.append(f"{path}:{line}: unrecognized item cannot move: {first}")
        elif kind in ("use", "modline") and (re.search(r"\bpub\b", t) or "*" in t or re.search(r"\bas\b", t)):
            problems.append(f"{path}:{line}: alias/glob/re-export line cannot move: {first}")
        elif pool[t] != 1 or gone[t] != 1 or base_total[t] != 1 or head_total[t] != 1:
            if pool[t] and gone[t] and (pool[t] > 1 or gone[t] > 1 or base_total[t] > 1 or head_total[t] > 1):
                problems.append(f"{path}:{line}: ambiguous duplicate item: {first}")
            else:
                hint = ""
                other = added if (path, line, kind, t) in removed else removed
                if any(strip_vis(t) == strip_vis(o[3]) for o in other):
                    hint = " (visibility change)"
                problems.append(f"{path}:{line}: unmatched {'deletion' if (path, line, kind, t) in removed else 'addition'}{hint}: {first}")
    return problems


# -------------------------------------------------------------------- git
def git(repo: Path, *args: str) -> str:
    p = subprocess.run(["git", "-C", str(repo), *args], capture_output=True)  # bytes: no newline translation
    if p.returncode != 0:
        raise GitError(f"git {' '.join(args)}: {p.stderr.decode(errors='replace').strip()}")
    return p.stdout.decode("utf-8", errors="surrogateescape")


def blob(repo: Path, rev: str, path: str):
    try:
        return git(repo, "show", f"{rev}:{path}")
    except GitError:
        return None


def load_allowlist(path: Path) -> dict:
    data = json.loads(path.read_text())
    if data.get("schema") != SCHEMA:
        raise ValueError(f"allowlist schema must be {SCHEMA}")
    return data


def changes(repo: Path, a: str, b: str):
    status = git(repo, "diff", "--no-renames", "--name-status", "-z", a, b).split("\0")
    entries = [(status[i], status[i + 1]) for i in range(0, len(status) - 1, 2)]
    binary = [
        p for p in (l.split("\t", 2) for l in git(repo, "diff", "--no-renames", "--numstat", a, b).splitlines())
        if len(p) == 3 and p[0] == "-" and p[1] == "-"
    ]
    return entries, [p[2] for p in binary]


def verify(repo: Path, base: str, rng: str, allow: dict, bootstrap: bool) -> list:
    a, _, b = rng.partition("..")
    if not b:
        raise GitError("range must be A..B")
    a = a or base
    if base and git(repo, "rev-parse", base).strip() != git(repo, "rev-parse", a).strip():
        raise GitError("--base and --range start differ")
    problems = []
    if git(repo, "rev-list", "--merges", f"{a}..{b}").strip():
        problems.append("range:1: merge commits are rejected")
    entries, binary = changes(repo, a, b)
    problems += [f"{p}:1: binary change rejected" for p in binary]
    strict = allow.get("strict", {})
    if bootstrap:
        permitted = set(allow["bootstrap_paths"])
    else:
        permitted = set(strict.get("move_paths", [])) | set(strict.get("policy_paths", []))
    files = {}
    for st, path in entries:
        if path not in permitted:
            problems.append(f"{path}:1: path not approved by allowlist")
        elif bootstrap:
            if st != "A":
                problems.append(f"{path}:1: bootstrap permits only added files (status {st})")
        elif path in strict.get("policy_paths", []):
            continue
        elif not path.endswith(".rs"):
            problems.append(f"{path}:1: only .rs files are move-checked")
        else:
            files[path] = (blob(repo, a, path), blob(repo, b, path))
    if bootstrap:
        dirty = [l[3:] for l in git(repo, "status", "--porcelain", "--untracked-files=all").splitlines()]
        ignored = tuple(allow.get("ignore_untracked", []))
        for path in dirty:
            if path not in permitted and not path.startswith(ignored):
                problems.append(f"{path}:1: working-tree path not approved by allowlist")
    else:
        problems += check_move(files)
    return problems


# -------------------------------------------------------------- self-test
class Repo:
    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="move-only-"))
        git(self.dir, "init", "-q", "-b", "main")
        git(self.dir, "config", "user.email", "t@example.invalid")
        git(self.dir, "config", "user.name", "t")

    def write(self, path, text, binary=False):
        p = self.dir / path
        p.parent.mkdir(parents=True, exist_ok=True)
        (p.write_bytes if binary else p.write_text)(text)

    def commit(self, msg="c"):
        git(self.dir, "add", "-A")
        git(self.dir, "commit", "-q", "-m", msg)
        return git(self.dir, "rev-parse", "HEAD").strip()


ALLOW = {
    "schema": SCHEMA,
    "bootstrap_paths": ["new/ok.txt"],
    "strict": {"move_paths": ["src/a.rs", "src/b.rs"], "policy_paths": ["research/mod_bc/allowed-edges.json"]},
}
F1 = "/// doc\n#[inline]\npub fn one<T: Copy>(x: T) -> T {\n    let s = \"}{\"; // } brace\n    { { x } }\n}\n"
F2 = "pub struct S { a: u32 }\n"
F3 = "fn two() {\n    let a = 1;\n    let b = 2;\n    a + b;\n}\n"
MAC = "macro_rules! m { ($x:expr) => { $x }; }\n"


def scenario(before: dict, after: dict, extra=None, bootstrap=False):
    r = Repo()
    for p, t in before.items():
        r.write(p, t)
    base = r.commit("base")
    for p, t in after.items():
        if t is None:
            (r.dir / p).unlink()
        else:
            r.write(p, t)
    if extra:
        extra(r)
    head = r.commit("head")
    return verify(r.dir, base, f"{base}..{head}", ALLOW, bootstrap)


def self_test() -> int:
    failures = []

    def expect(name, problems, ok, needle=""):
        good = (not problems) if ok else (bool(problems) and needle in "\n".join(problems))
        print(f"{'ok' if good else 'FAIL'}: {name}")
        if not good:
            failures.append(name)
            print("   ", problems)

    items, res = split_items("#![allow(x)]\n// lone\n\n/// d\nfn f() { let s = \"}\"; }\nuse a::b;\nmod c;\nstruct T;\nconst X: Foo = Foo { a: 1 };\nimpl T { fn g(&self) {} }\n")
    kinds = [k for k, _, _ in items]
    expect("scanner kinds", [] if kinds == ["unknown", "fn", "use", "modline", "struct", "const", "impl"] or kinds == ["fn", "use", "modline", "struct", "const", "impl"] else [str(kinds)], True)
    expect("scanner masks comment/string braces", [] if len(split_items(F1)[0]) == 1 else ["split"], True)
    expect("scanner macro", [] if split_items(MAC)[0][0][0] == "macro" else ["m"], True)

    both = {"src/a.rs": F1 + F2, "src/b.rs": F3}
    expect("pure function move", scenario(both, {"src/a.rs": F2, "src/b.rs": F3 + "\n" + F1}), True)
    expect("attributes/generics/doc/nested braces move", scenario({"src/a.rs": F1 + F2, "src/b.rs": ""}, {"src/a.rs": F2, "src/b.rs": F1}), True)
    expect("macro_rules move", scenario({"src/a.rs": MAC + F2, "src/b.rs": ""}, {"src/a.rs": F2, "src/b.rs": MAC}), True)
    expect("token edit", scenario(both, {"src/a.rs": F2, "src/b.rs": F3 + F1.replace("x }", "x + 0 }")}), False, "unmatched")
    expect("statement swap", scenario(both, {"src/a.rs": F1 + F2, "src/b.rs": F3.replace("let a = 1;\n    let b = 2;", "let b = 2;\n    let a = 1;")}), False, "unmatched")
    expect("pure deletion", scenario(both, {"src/a.rs": F2, "src/b.rs": F3}), False, "unmatched deletion")
    expect("duplicate copy", scenario(both, {"src/a.rs": F1 + F2, "src/b.rs": F3 + F1}), False, "unmatched addition")
    expect("ambiguous identical items", scenario({"src/a.rs": F1 + F1, "src/b.rs": ""}, {"src/a.rs": F1, "src/b.rs": F1}), False, "ambiguous")
    expect("visibility widening", scenario({"src/a.rs": F3, "src/b.rs": ""}, {"src/a.rs": "", "src/b.rs": "pub " + F3}), False, "visibility change")
    expect("visibility narrowing", scenario({"src/a.rs": "pub " + F3, "src/b.rs": ""}, {"src/a.rs": "", "src/b.rs": F3}), False, "visibility change")
    expect("partial body move", scenario(both, {"src/a.rs": F1 + F2, "src/b.rs": "fn two() {\n    let a = 1;\n}\n" + "fn three() {\n    let b = 2;\n    a + b;\n}\n"}), False, "unmatched")
    WHOLE = "// header\npub mod inner;\nuse x::y;\n" + MAC + "m!(a, b);\n" + F1
    ren = lambda t: scenario({"src/a.rs": WHOLE}, {"src/a.rs": None, "src/b.rs": t})
    expect("byte-identical whole-file move", ren(WHOLE), True)
    expect("whole-file move one byte changed", ren(WHOLE.replace("m!(a, b)", "m!(a, c)")), False, "cannot move")
    expect("reordering", scenario({"src/a.rs": F2 + F3, "src/b.rs": ""}, {"src/a.rs": F3 + F2, "src/b.rs": ""}), False, "reordering")
    expect("cross-file use line move", scenario({"src/a.rs": "use x::y;\n" + F2, "src/b.rs": ""}, {"src/a.rs": F2, "src/b.rs": "use x::y;\n"}), True)
    expect("changed import", scenario({"src/a.rs": "use x::y;\n" + F2, "src/b.rs": ""}, {"src/a.rs": F2, "src/b.rs": "use x::z;\n"}), False, "unmatched")
    expect("pub use / glob / alias", scenario({"src/a.rs": "pub use x::y;\nuse p::*;\nuse q as r;\n" + F2, "src/b.rs": ""}, {"src/a.rs": F2, "src/b.rs": "pub use x::y;\nuse p::*;\nuse q as r;\n"}), False, "alias/glob/re-export")
    expect("block-local import added", scenario({"src/a.rs": F3, "src/b.rs": ""}, {"src/a.rs": "", "src/b.rs": F3.replace("let a", "use z::q;\n    let a")}), False, "unmatched")
    expect("unapproved path", scenario(both, {"src/c.rs": "fn z() {}\n", "src/a.rs": F1 + F2}), False, "not approved")
    expect("binary change", scenario({"src/a.rs": F2}, {"src/a.rs": "\0\1\2binary" + F2}), False, "binary")
    r = Repo()
    r.write("src/a.rs", F2)
    base = r.commit("base")
    git(r.dir, "checkout", "-q", "-b", "side")
    r.write("src/b.rs", F3)
    r.commit("side")
    git(r.dir, "checkout", "-q", "main")
    r.write("src/a.rs", F2 + "\n")
    r.commit("main")
    git(r.dir, "merge", "-q", "--no-ff", "-m", "merge", "side")
    head = git(r.dir, "rev-parse", "HEAD").strip()
    expect("merge commit", verify(r.dir, base, f"{base}..{head}", ALLOW, False), False, "merge commits")
    expect("bootstrap allowlisted add", scenario({"x.txt": "1"}, {"new/ok.txt": "n"}, bootstrap=True), True)
    expect("bootstrap production edit", scenario({"src/a.rs": F2}, {"src/a.rs": F2 + F3}, bootstrap=True), False, "not approved")
    expect("bootstrap modify rejected", scenario({"new/ok.txt": "a"}, {"new/ok.txt": "b"}, bootstrap=True), False, "only added")
    r = Repo()
    r.write("x.txt", "1")
    base = r.commit("base")
    r.write("src/z.rs", "fn z() {}\n")
    expect("bootstrap dirty tree", verify(r.dir, base, f"{base}..HEAD", ALLOW, True), False, "working-tree path")
    print(f"self-test: {'PASS' if not failures else 'FAIL ' + str(failures)}")
    return 0 if not failures else 1


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--bootstrap", action="store_true")
    ap.add_argument("--base")
    ap.add_argument("--range", dest="rng")
    ap.add_argument("--allowlist", default="research/mod_bc/move-allowlist.json")
    ap.add_argument("--repo", default=".")
    try:
        args = ap.parse_args(argv)
    except SystemExit:
        return 2
    if args.self_test:
        return self_test()
    if not (args.base or args.rng):
        print("usage: --base REF or --range A..B required", file=sys.stderr)
        return 2
    try:
        repo = Path(args.repo).resolve()
        rng = args.rng or f"{args.base}..HEAD"
        problems = verify(repo, args.base or "", rng, load_allowlist(repo / args.allowlist), args.bootstrap)
    except (GitError, OSError, ValueError, KeyError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    for p in problems:
        print(p)
    print(f"verify_move_only: {'FAIL' if problems else 'PASS'} ({len(problems)} mismatches)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
