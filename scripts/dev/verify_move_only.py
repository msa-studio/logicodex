#!/usr/bin/env python3
"""MOD-01 move-only checker.

Strict mode proves a range only relocates complete top-level Rust items (or
identical structural `mod`/`use` lines) between allowlisted files. Bootstrap
mode permits only the enumerated new MOD-01 files. Two granularity extensions
(OD-MOD-BC-07-IMPL-SPLIT-01): inherent `impl` blocks match per header at member
level (M1), and an inline `mod NAME { .. }` may be extracted to its child file (M2).
`--wiring` (M3) verifies `wire:` commits: only `mod NAME;`, non-`pub` `use` and
`pub(super)` / `pub(in crate::PARENT)` visibility insertions (blank lines ignored).
Exit 0 pass, 1 policy mismatch, 2 usage/git error.
"""
from __future__ import annotations

import argparse
import difflib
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


def split_items(text: str, raw: bool = False):
    """Return (items, residual). item = (kind, normalized text, line[, raw text if raw])."""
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
            cur = text.rfind("\n", 0, seg_start) + 1  # start of the line holding seg_start
            if cur == 0 or text[cur:seg_start].strip():
                break
            ls = text.rfind("\n", 0, cur - 1) + 1
            prev = text[ls:cur - 1]
            if ls >= prev_end and prev.strip().startswith("//") and not prev.strip().startswith("//!"):
                seg_start = ls
            else:
                break
        body = text[seg_start:j]
        items.append((classify(masked[start:j]), norm(body), text.count("\n", 0, seg_start) + 1) + ((body,) if raw else ()))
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
    parsed, raws = {}, ({}, {})
    for path, (base, head) in sorted(files.items()):
        if path in exempt:
            continue
        try:
            parsed[path] = (split_items(base or "", True), split_items(head or "", True))
        except ValueError as e:
            problems.append(f"{path}:1: unparsable ({e})")
    consumed, skip = extract_modules(files, parsed, problems)
    for path, (base, head) in sorted(files.items()):
        if path not in parsed or path in consumed:
            continue
        (bi4, br), (hi4, hr) = parsed[path]
        for k, it in enumerate((bi4, hi4)):
            raws[k].update(((path, t), r) for _, t, _, r in it)
        bi, hi = [x[:3] for x in bi4], [x[:3] for x in hi4]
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
    removed, added = drop_skipped(removed, skip[0]), drop_skipped(added, skip[1])
    removed, added = expand_impls(removed, added, raws, problems)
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


# ------------------------------------------------- M1 / M2 / M3 granularity
def braced(raw: str):
    """(header, body) of an item ending in a braced block, else None."""
    m = mask(raw)
    i, j = m.find("{"), m.rstrip().rfind("}")
    return (raw[:i], raw[i + 1:j]) if 0 <= i < j else None


def is_inherent(header: str) -> bool:
    depth = 0
    for m in re.finditer(r"[<(\[]|[>)\]]|\bwhere\b|\bfor\b", mask(header).replace("->", "  ")):
        s = m.group()
        if s == "where" and depth == 0:
            break
        if s == "for":
            if depth == 0:
                return False
        else:
            depth += 1 if s in "<([" else -1
    return True


def impl_parts(raw: str):
    """None for a trait impl, else (header key, member texts, non-member text)."""
    hb = braced(raw)
    if hb is None:
        raise ValueError("impl without braced body")
    if not is_inherent(hb[0]):
        return None
    items, residual = split_items(hb[1])
    members = [t for k, t, _ in items if k in ("fn", "const", "type")]
    stray = residual + [t for k, t, _ in items if k not in ("fn", "const", "type")]
    return norm(hb[0]), members, stray


def expand_impls(removed, added, raws, problems):
    """M1: compare inherent-impl members per header key instead of whole blocks."""
    side, where, keep = ({}, {}), {}, ([], [])
    for k, lst in enumerate((removed, added)):
        for ent in lst:
            path, line, kind, t = ent
            try:
                parts = impl_parts(raws[k][(path, t)]) if kind == "impl" else None
            except ValueError as e:
                problems.append(f"{path}:{line}: unparsable ({e})")
                continue
            if parts is None:
                keep[k].append(ent)
                continue
            hdr, members, stray = parts
            problems += [f"{path}:{line}: non-member text inside inherent impl: {x.splitlines()[0][:100]}" for x in stray]
            side[k].setdefault(hdr, Counter()).update(members)
            for m in members:
                where.setdefault((k, hdr, m), (path, line))
    left = ({}, {})
    for hdr in set(side[0]) | set(side[1]):
        d = side[0].get(hdr, Counter()) - side[1].get(hdr, Counter())
        a = side[1].get(hdr, Counter()) - side[0].get(hdr, Counter())
        left[0][hdr], left[1][hdr] = d, a
    for k in (0, 1):
        for hdr in sorted(left[k]):
            for m in left[k][hdr].elements():
                path, line = where[(k, hdr, m)]
                same = lambda f: any(f(o) for h, c in left[1 - k].items() for o in c.elements() if h == hdr)
                if same(lambda o: strip_vis(o) == strip_vis(m)):
                    hint = " (visibility change)"
                elif any(o == m for h, c in left[1 - k].items() if h != hdr for o in c.elements()):
                    hint = " (different impl header)"
                else:
                    hint = ""
                problems.append(f"{path}:{line}: unmatched impl member {'deletion' if k == 0 else 'addition'}{hint} [{hdr.splitlines()[-1][:60]}]: {m.splitlines()[0][:100]}")
    return keep


def child_path(path: str, name: str) -> str:
    p = Path(path)
    return str(p.parent / f"{name}.rs") if p.name in ("lib.rs", "main.rs", "mod.rs") else str(p.with_suffix("") / f"{name}.rs")


def extract_modules(files, parsed, problems):
    """M2: inline `mod NAME { .. }` -> `mod NAME;` plus child file. Returns (consumed files, skips)."""
    consumed, skip = set(), (Counter(), Counter())
    for path, ((bi, _), (hi, _)) in parsed.items():
        if files[path][0] is None or files[path][1] is None:
            continue
        cb, ch = Counter(t for _, t, _, _ in bi), Counter(t for _, t, _, _ in hi)
        for kind, t, _, raw in bi:
            hb = braced(raw) if kind == "mod" and cb[t] > ch[t] else None
            m = re.search(r"\bmod\s+(\w+)\s*$", mask(hb[0]).strip()) if hb else None
            if not m:
                continue
            name, child = m.group(1), None
            child = child_path(path, name)
            if child not in files or files[child][0] is not None or files[child][1] is None:
                continue
            consumed.add(child)
            decl = norm(hb[0]) + ";"
            reason = None
            if re.search(r"#\s*\[\s*path\b", mask(hb[0])):
                reason = "`#[path]` attribute"
            elif re.search(r"(?m)^\s*#!\[", mask(hb[1])):
                reason = "inner attribute in module body"
            elif not any(k == "modline" and x == decl for k, x, _, _ in hi):
                reason = f"`{decl.splitlines()[-1]}` with identical attributes/visibility missing in {path}"
            elif child not in parsed:
                reason = "child file unparsable"
            else:
                try:
                    bitems, bres = split_items(hb[1])
                except ValueError as e:
                    bitems, bres = None, [str(e)]
                (_, _), (citems, cres) = parsed[child]
                if bitems is None or [(k, x) for k, x, _ in bitems] != [(k, x) for k, x, _, _ in citems] or bres != cres:
                    reason = "body differs from child file"
            if reason:
                problems.append(f"{child}:1: module extraction mismatch for `{name}`: {reason}")
            else:
                skip[0][(path, t)] += 1
                skip[1][(path, decl)] += 1
    return consumed, skip


def drop_skipped(lst, cnt):
    left, out = Counter(cnt), []
    for e in lst:
        if left[(e[0], e[3])] > 0:
            left[(e[0], e[3])] -= 1
        else:
            out.append(e)
    return out


def logical_lines(text: str) -> list:
    """Stripped non-blank lines; `#[cfg(test)]`+`mod x;` and multi-line `use` are joined."""
    raw = [l.strip() for l in text.splitlines() if l.strip()]
    out, i = [], 0
    while i < len(raw):
        if raw[i] == "#[cfg(test)]" and i + 1 < len(raw) and re.fullmatch(r"mod \w+;", raw[i + 1]):
            out.append(f"{raw[i]} {raw[i + 1]}")
            i += 2
        elif re.match(r"use\b", raw[i]):
            j = i
            while j + 1 < len(raw) and not mask(raw[j]).rstrip().endswith(";"):
                j += 1
            out.append(" ".join(raw[i:j + 1]))
            i = j + 1
        else:
            out.append(raw[i])
            i += 1
    return out


def vis_forms(path: str) -> list:
    parts = list(Path(path).with_suffix("").parts)
    if parts and parts[0] == "src":
        parts = parts[1:]
    if parts and parts[-1] == "mod":
        parts = parts[:-1]
    if len(parts) == 1 and parts[0] in ("lib", "main") or not parts:
        return []
    return ["pub(super) "] + (["pub(in crate::" + "::".join(parts[:-1]) + ") "] if len(parts) > 1 else [])


def vis_inserted(old: str, new: str, forms: list) -> bool:
    for ins in forms:
        for p in range(len(new) - len(ins) + 1):
            if new.startswith(ins, p) and new[:p] + new[p + len(ins):] == old and not old[p:].startswith("pub"):
                return True
    return False


def wiring_line_ok(l: str) -> bool:
    return bool(re.fullmatch(r"(#\[cfg\(test\)\] )?mod \w+;", l) or re.fullmatch(r"use\b[^;]*;", mask(l).rstrip()))


def check_wiring(files: dict) -> list:
    """M3: only `mod x;`, non-pub `use` and pub(super)/pub(in crate::PARENT) insertions."""
    problems = []
    for path, (base, head) in sorted(files.items()):
        a, b, forms = logical_lines(base or ""), logical_lines(head or ""), vis_forms(path)
        left_old, left_new = [], []
        for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
            if tag == "equal":
                continue
            olds, news = a[i1:i2], list(b[j1:j2])
            for o in list(olds):
                for n in news:
                    if vis_inserted(o, n, forms):
                        olds.remove(o)
                        news.remove(n)
                        break
            problems += [f"{path}:1: wiring change not allowed ({'removed' if l in olds else 'added'}): {l[:100]}"
                         for l in olds + news if not wiring_line_ok(l)]
            left_old += olds
            left_new += news
        # a retained line removed in one hunk and re-added in another was reordered
        for o in left_old:
            for n in list(left_new):
                if o == n or vis_inserted(o, n, forms):
                    left_new.remove(n)
                    problems.append(f"{path}:1: wiring change not allowed (reordered): {n[:100]}")
                    break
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


def verify(repo: Path, base: str, rng: str, allow: dict, bootstrap: bool, wiring: bool = False) -> list:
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
    elif wiring:
        permitted = set(strict.get("move_paths", []))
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
        problems += (check_wiring if wiring else check_move)(files)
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
ALLOW2 = {
    "schema": SCHEMA,
    "bootstrap_paths": [],
    "strict": {"move_paths": ["src/p.rs", "src/p/a.rs", "src/p/b.rs", "src/p/tests.rs", "src/lib.rs", "src/tests.rs", "src/parent/child.rs"], "policy_paths": []},
}
MAC = "macro_rules! m { ($x:expr) => { $x }; }\n"


def scenario(before: dict, after: dict, extra=None, bootstrap=False, allow=None, wiring=False):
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
    return verify(r.dir, base, f"{base}..{head}", allow or ALLOW, bootstrap, wiring)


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
    # M1: inherent-impl members; M2: module extraction; M3: --wiring
    S, A, B, T = "src/p.rs", "src/p/a.rs", "src/p/b.rs", "src/p/tests.rs"
    imp = lambda *m, head="impl X", tail="": f"{head} {{\n{''.join(m)}{tail}}}\n"
    MA, MB, MC = "    fn a(&self) -> u32 { 1 }\n", "    fn b(&self) -> u32 { 2 }\n", "    fn c(&self) -> u32 { 3 }\n"
    MD = "    /// doc\n    #[inline]\n    fn d(&self) {}\n"
    TOK = (
        "    fn t<'a>(&self, s: &'a str) -> bool {\n"
        "        let (c, d, r) = ('{', \"}\", r#\"{\"#);\n"
        "        let f = |x: u32| move |y: u32| { x + y };\n"
        "        c == '{' && d.len() < r.len() + s.len() && f(1)(2) > 0\n"
        "    }\n"
    )
    m1 = lambda name, before, after, ok, needle="": expect("M1 " + name, scenario(before, after, allow=ALLOW2), ok, needle)
    m1("1->3 split", {S: imp(MA, MB, MC)}, {S: imp(MA), A: imp(MB), B: imp(MC)}, True)
    m1("3->1 merge", {S: imp(MA), A: imp(MB), B: imp(MC)}, {S: imp(MA, MB, MC), A: None, B: None}, True)
    m1("member body edited", {S: imp(MA, MB)}, {S: imp(MA), A: imp(MB.replace("2", "3"))}, False, "unmatched")
    m1("visibility widened", {S: imp(MA, MB)}, {S: imp(MA), A: imp("    pub " + MB.lstrip())}, False, "visibility change")
    m1("visibility narrowed", {S: imp(MA, "    pub " + MB.lstrip())}, {S: imp(MA), A: imp(MB)}, False, "visibility change")
    m1("member to impl Other", {S: imp(MA, MB)}, {S: imp(MA), A: imp(MB, head="impl Other")}, False, "unmatched")
    m1("lifetime header differs", {S: imp(MA, MB, head="impl<'a> X<'a>")}, {S: imp(MA, head="impl<'a> X<'a>"), A: imp(MB)}, False, "different impl header")
    TR = "impl Tr for X {\n    fn a(&self) {}\n    fn b(&self) {}\n}\n"
    m1("trait impl split", {S: TR}, {S: "impl Tr for X {\n    fn a(&self) {}\n}\n", A: "impl Tr for X {\n    fn b(&self) {}\n}\n"}, False, "unmatched")
    m1("member duplicated", {S: imp(MA, MB)}, {S: imp(MA, MB), A: imp(MB)}, False, "unmatched impl member addition")
    m1("member dropped", {S: imp(MA, MB)}, {S: imp(MA)}, False, "unmatched impl member deletion")
    m1("doc and attribute travel", {S: imp(MA, MD)}, {S: imp(MA), A: imp(MD)}, True)
    m1("attribute dropped", {S: imp(MA, MD)}, {S: imp(MA), A: imp(MD.replace("    #[inline]\n", ""))}, False, "unmatched")
    m1("stray comment changed", {S: imp(MA, tail="    // one\n")}, {S: imp(MA, tail="    // two\n")}, False, "non-member text")
    m1("tokenizer regression", {S: imp(MA, TOK)}, {S: imp(MA), A: imp(TOK)}, True)
    TM = "#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() { assert!(true); }\n}\n"
    CH = "use super::*;\n#[test]\nfn t() { assert!(true); }\n"
    DECL = "#[cfg(test)]\nmod tests;\n"
    m2 = lambda name, before, after, ok, needle="": expect("M2 " + name, scenario(before, after, allow=ALLOW2), ok, needle)
    m2("extract cfg(test) mod", {S: F2 + TM}, {S: F2 + DECL, T: CH}, True)
    m2("extract from lib.rs", {"src/lib.rs": F2 + TM}, {"src/lib.rs": F2 + DECL, "src/tests.rs": CH}, True)
    m2("attribute dropped", {S: F2 + TM}, {S: F2 + "mod tests;\n", T: CH}, False, "module extraction mismatch")
    m2("body edited", {S: F2 + TM}, {S: F2 + DECL, T: CH.replace("true", "false")}, False, "module extraction mismatch")
    m2("wrong path", {S: F2 + TM}, {S: F2 + DECL, B: CH}, False, "unmatched")
    m2("#[path]", {S: F2 + TM.replace("mod tests", '#[path = "t.rs"]\nmod tests')}, {S: F2 + DECL.replace("mod", '#[path = "t.rs"]\nmod'), T: CH}, False, "#[path]")
    W = "src/parent/child.rs"
    m3 = lambda name, before, after, ok, needle="": expect("M3 " + name, scenario({W: before}, {W: after}, allow=ALLOW2, wiring=True), ok, needle)
    m3("pub(super) insertion", "fn f() {}\n", "pub(super) fn f() {}\n", True)
    m3("pub(in crate::parent) insertion", "fn f() {}\n", "pub(in crate::parent) fn f() {}\n", True)
    m3("pub(in crate::other)", "fn f() {}\n", "pub(in crate::other) fn f() {}\n", False, "wiring change")
    m3("pub(crate)", "fn f() {}\n", "pub(crate) fn f() {}\n", False, "wiring change")
    m3("pub", "fn f() {}\n", "pub fn f() {}\n", False, "wiring change")
    m3("pub use added", "fn f() {}\n", "pub use a::b;\nfn f() {}\n", False, "wiring change")
    m3("body change", "fn f() { 1 }\n", "pub(super) fn f() { 2 }\n", False, "wiring change")
    m3("mod and use added", "fn f() {}\n", "mod x;\n#[cfg(test)]\nmod y;\nuse super::*;\nfn f() {}\n", True)
    m3("reordered mod lines", "mod a;\nmod b;\nfn f() {}\n", "mod b;\nmod a;\nfn f() {}\n", False, "wiring change")
    m3("reordered use lines", "use a::x;\nuse b::y;\nfn f() {}\n", "use b::y;\nuse a::x;\nfn f() {}\n", False, "wiring change")
    m3("reorder with addition", "mod a;\nmod b;\nfn f() {}\n", "mod b;\nmod c;\nmod a;\nfn f() {}\n", False, "wiring change")
    m3("removal keeps order", "mod a;\nmod b;\nfn f() {}\n", "mod b;\nfn f() {}\n", True)
    expect("M3 rejects unlisted path", scenario({"src/zz.rs": F2}, {"src/zz.rs": "use a::b;\n" + F2}, allow=ALLOW2, wiring=True), False, "not approved")
    print(f"self-test: {'PASS' if not failures else 'FAIL ' + str(failures)}")
    return 0 if not failures else 1


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--bootstrap", action="store_true")
    ap.add_argument("--wiring", action="store_true", help="verify a wire: commit (M3)")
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
    if args.wiring and args.bootstrap:
        print("usage: --wiring and --bootstrap are exclusive", file=sys.stderr)
        return 2
    if not (args.base or args.rng):
        print("usage: --base REF or --range A..B required", file=sys.stderr)
        return 2
    try:
        repo = Path(args.repo).resolve()
        rng = args.rng or f"{args.base}..HEAD"
        problems = verify(repo, args.base or "", rng, load_allowlist(repo / args.allowlist), args.bootstrap, args.wiring)
    except (GitError, OSError, ValueError, KeyError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    for p in problems:
        print(p)
    print(f"verify_move_only: {'FAIL' if problems else 'PASS'} ({len(problems)} mismatches)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
