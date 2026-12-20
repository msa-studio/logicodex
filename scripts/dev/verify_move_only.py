#!/usr/bin/env python3
"""MOD-01 move-only checker.

Strict mode proves a range only relocates complete top-level Rust items (or
identical structural `mod`/`use` lines) between allowlisted files. Bootstrap
mode permits only the enumerated new MOD-01 files. Two granularity extensions
(OD-MOD-BC-07-IMPL-SPLIT-01): inherent `impl` blocks match per header at member
level (M1), and an inline `mod NAME { .. }` may be extracted to its child file (M2).
`--wiring` (M3) verifies `wire:` commits: only `mod NAME;`, non-`pub` `use` and
`pub(super)` / `pub(in crate::PARENT)` visibility insertions at the start of a logical line,
after any outer `#[..]` attributes (blank lines ignored). With `--surface-base REV` it also accepts
R1 (ancestor reach `pub(in crate::P)` for an item that was private in P's file at REV) and R2 (`VIS mod NAME;` for a
new child file) per OD-MOD-BC-08B-REACH-01. `--facade` (M4) verifies `facade:`
commits (OD-MOD-BC-08A-BOUNDARIES-01 §2.1): only the façade file gains explicit
`VIS use CHILD::{A, B};` lines for names that were items of that visibility at `--base` (or
`--surface-base`, the PR's starting point); it may also swap a private `use CHILD::..;` for its
re-export, paired per CHILD over the whole file (OD-MOD-BC-01E-FACADE-REPLACE-01, -PAIRING-01).
Exit 0 pass, 1 policy mismatch, 2 usage/git error.
"""
from __future__ import annotations

import argparse
import difflib
import functools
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


def logical_lines(text: str, vis_use: bool = False) -> list:
    """Stripped non-blank lines; `#[cfg(test)]`+`mod x;` (and `+use` unless vis_use) and multi-line `use` (`VIS use` if vis_use) are joined."""
    raw = [l.strip() for l in text.splitlines() if l.strip()]
    out, i = [], 0
    while i < len(raw):
        if raw[i] == "#[cfg(test)]" and i + 1 < len(raw) and re.fullmatch(r"mod \w+;", raw[i + 1]):
            out.append(f"{raw[i]} {raw[i + 1]}")
            i += 2
        elif raw[i] == "#[cfg(test)]" and not vis_use and i + 1 < len(raw) and re.match(r"use\b", raw[i + 1]):
            j = i + 1
            while j + 1 < len(raw) and not mask(raw[j]).rstrip().endswith(";"):
                j += 1
            out.append(" ".join(raw[i:j + 1]))
            i = j + 1
        elif re.match(r"(?:pub(?:\([^)]*\))?\s+)?use\b" if vis_use else r"use\b", raw[i]):
            j = i
            while j + 1 < len(raw) and not mask(raw[j]).rstrip().endswith(";"):
                j += 1
            out.append(" ".join(raw[i:j + 1]))
            i = j + 1
        else:
            out.append(raw[i])
            i += 1
    return out


def mod_parts(path: str) -> list:
    """Module path components of a source file (`src/a/b.rs` and `src/a/b/mod.rs` -> [a, b])."""
    parts = list(Path(path).with_suffix("").parts)
    if parts and parts[0] == "src":
        parts = parts[1:]
    if parts and parts[-1] == "mod":
        parts = parts[:-1]
    return parts


def vis_forms(path: str) -> list:
    parts = mod_parts(path)
    if len(parts) == 1 and parts[0] in ("lib", "main") or not parts:
        return []
    # In a top-level module `super` is the crate root, so `pub(super)` would widen to crate reach.
    if len(parts) == 1:
        return []
    return ["pub(super) ", "pub(in crate::" + "::".join(parts[:-1]) + ") "]


def after_attrs(masked: str) -> int:
    """Index after leading whitespace and outer `#[..]` attributes of masked text."""
    i, n = 0, len(masked)
    while True:
        while i < n and masked[i].isspace():
            i += 1
        if not masked.startswith("#[", i):
            return i
        i += 1
        depth = 0
        while i < n:
            depth += (masked[i] == "[") - (masked[i] == "]")
            i += 1
            if depth == 0:
                break


def vis_inserted(old: str, new: str, forms: list) -> bool:
    anchor = after_attrs(mask(old))
    for ins in forms:
        p = anchor
        if new.startswith(ins, p) and new[:p] + new[p + len(ins):] == old and not re.match(r"pub\b", old[p:]):
            return True
    return False


def wiring_line_ok(l: str) -> bool:
    return bool(re.fullmatch(r"(#\[cfg\(test\)\] )?mod \w+;", l) or re.fullmatch(r"(#\[cfg\(test\)\] )?use\b[^;]*;", mask(l).rstrip()))


def ancestor_forms(path: str) -> list:
    """R1: (`pub(in crate::P) `, P parts) for each proper non-crate ancestor P of the file's module."""
    parts = mod_parts(path)
    if len(parts) == 1 and parts[0] in ("lib", "main") or not parts:
        return []
    return [(f"pub(in crate::{'::'.join(parts[:k])}) ", parts[:k]) for k in range(1, len(parts))]


def vis_split(masked: str):
    """(visibility text without spaces, "" if private; rest) of masked text that starts at an item anchor."""
    vm = re.match(r"pub\b\s*(\([^)]*\))?\s*", masked)
    return (re.sub(r"\s+", "", vm.group(0)), masked[vm.end():]) if vm else ("", masked)


def anchor_line(raw: str, lo: int = 0, hi: int = None):
    """(stripped physical line holding the anchor of raw[lo:hi], masked text from the anchor to `hi`)."""
    m = mask(raw)
    i = lo + after_attrs(m[lo:hi])
    le = raw.find("\n", i)
    return raw[raw.rfind("\n", 0, i) + 1:len(raw) if le < 0 else le].strip(), m[i:hi]


def struct_fields(raw: str, sname: str):
    """(line, identity, vis) of each named field of a braced struct."""
    hb = braced(raw)
    if hb is None:
        return []
    body, depth, start, segs = hb[1], 0, 0, []
    for i, ch in enumerate(mask(body).replace("->", "  ") + ","):
        depth += ch in "([{<"
        depth -= ch in ")]}>"
        if ch == "," and depth == 0:
            segs.append((start, i))
            start = i + 1
    out = []
    for lo, hi in segs:
        if body[lo:hi].strip():
            line, m = anchor_line(body, lo, hi)
            vis, rest = vis_split(m)
            fm = re.match(r"(?:r#)?([A-Za-z_]\w*)\s*:(?!:)", rest)
            if fm:
                out.append((line, ("field", sname, fm.group(1)), vis))
    return out


@functools.lru_cache(maxsize=64)
def decl_ids(text: str) -> tuple:
    """(anchor line, identity, vis) of each top-level named item, inherent-impl member and named struct field (R1)."""
    out = []
    for kind, _, _, raw in split_items(text, True)[0]:
        line, m = anchor_line(raw)
        vis, rest = vis_split(m)
        if kind in NAMED_KINDS and (nm := NAMED.match(rest)):
            out.append((line, ("item", nm.group(1), nm.group(2)), vis))
            if kind == "struct":
                out += struct_fields(raw, nm.group(2))
        elif kind == "impl" and (hb := braced(raw)) and is_inherent(hb[0]):
            for mk, _, _, mraw in split_items(hb[1], True)[0]:
                mline, mm = anchor_line(mraw)
                mvis, mrest = vis_split(mm)
                if mk in ("fn", "const", "type") and (nm := NAMED.match(mrest)):
                    out.append((mline, ("member", norm(hb[0]), nm.group(1), nm.group(2)), mvis))
    return tuple(out)


def module_text(read, parts: list, prefix: str):
    """Source of module `parts` via `read`, None unless exactly one of `NAME.rs` / `NAME/mod.rs` exists."""
    base = prefix + "/".join(parts)
    texts = [t for t in (read(base + ".rs"), read(base + "/mod.rs")) if t is not None]
    return texts[0] if len(texts) == 1 else None


def reach_ok(path: str, line: str, anc: list, head: str, read) -> bool:
    """R1 conditions 2-4 for the declaration whose anchor line is `line` in `path` (`head` text) and ancestor `anc`."""
    try:
        cands = [i for l, i, _ in decl_ids(head or "") if l == line]
        ptext, ftext = module_text(read, anc, "src/" if path.startswith("src/") else ""), read(path)
        pids = decl_ids(ptext) if ptext is not None else None
        fids = [i for _, i, _ in decl_ids(ftext)] if ftext is not None else []
    except ValueError:
        return False
    return bool(cands) and pids is not None and all(i not in fids and [v for _, j, v in pids if j == i] == [""] for i in cands)


def new_mod_ok(path: str, line: str, read) -> bool:
    """R2: a new `VIS mod NAME;` line whose child file did not exist at the surface base."""
    m = re.fullmatch(r"pub\((super|in crate::\w+(?:::\w+)*)\) mod (\w+);", line)
    parts = mod_parts(path)
    if not m or len(parts) == 1 and parts[0] in ("lib", "main") or not parts:
        return False
    if m.group(1) == "super" and len(parts) == 1:
        return False
    if m.group(1) != "super" and m.group(1)[len("in crate::"):].split("::") != parts[:len(m.group(1)[len("in crate::"):].split("::"))]:
        return False
    p = Path(path)
    d = p.parent if p.name in ("lib.rs", "main.rs", "mod.rs") else p.with_suffix("")
    return all(read(str(f)) is None for f in (d / f"{m.group(2)}.rs", d / m.group(2) / "mod.rs"))


def check_wiring(files: dict, origin_read=None) -> list:
    """M3: only `mod x;`, non-pub `use` and pub(super)/pub(in crate::PARENT) insertions.

    With `origin_read` (reads a file at `--surface-base`): R1 ancestor reach and R2 new module visibility."""
    problems = []
    for path, (base, head) in sorted(files.items()):
        a, b, forms = logical_lines(base or ""), logical_lines(head or ""), vis_forms(path)
        anc = ancestor_forms(path) if origin_read else []
        r2 = lambda l: origin_read is not None and new_mod_ok(path, l, origin_read)
        left_old, left_new = [], []
        for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
            if tag == "equal":
                continue
            olds, news = a[i1:i2], list(b[j1:j2])
            for o in list(olds):
                for n in news:
                    if vis_inserted(o, n, forms) or any(vis_inserted(o, n, [ins]) and reach_ok(path, n, P, head, origin_read) for ins, P in anc):
                        olds.remove(o)
                        news.remove(n)
                        break
            pure_insert = tag == "insert"
            problems += [f"{path}:1: wiring change not allowed ({'removed' if l in olds else 'added'}): {l[:100]}"
                         for l in olds + news if not wiring_line_ok(l) and not (l in news and pure_insert and r2(l))]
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


# --------------------------------------------------------- M4 / --facade
NAMED_KINDS = {"fn", "struct", "enum", "type", "const", "static", "trait", "union", "mod"}
NAMED = re.compile(r"(?:(?:unsafe|async|default|const|extern)\s+)*(fn|struct|enum|type|const|static|trait|union|mod)\s+(?:mut\s+)?(?:r#)?([A-Za-z_]\w*)")


def named_items(text: str) -> list:
    """(visibility, name) of each top-level named item; visibility is `pub`, `pub(crate)`, .. or `private`."""
    out = []
    for kind, _, _, raw in split_items(text, True)[0]:
        if kind not in NAMED_KINDS:
            continue
        m = mask(raw)
        m = m[after_attrs(m):]
        vis, vm = "private", re.match(r"pub\b\s*(\([^)]*\))?\s*", m)
        if vm:
            vis, m = "pub" + re.sub(r"\s+", "", vm.group(1) or ""), m[vm.end():]
        nm = NAMED.match(m)
        if nm:
            out.append((vis, nm.group(2)))
    return out


def parse_reexport(line: str, private: bool = False):
    """(vis, child, names) for `VIS use CHILD::{A, B};` / `VIS use CHILD::A;`, else the rejection reason.

    `private` also accepts a non-`pub` line (vis `""`), used for M4 replacement of a private import."""
    s = " ".join(mask(line).split())
    if "*" in s:
        return "glob"
    if re.search(r"\bas\b", s):
        return "alias"
    if re.match(r"(?:pub(?:\([^)]*\))? )?use (?:self|super|crate)\b", s):
        return "self/super/crate path"
    m = re.fullmatch(r"(pub(?:\(crate\))? )?use (\w+)::(?:\{([^{}]*)\}|(\w+));", s)
    if m and m.group(1) is None and not private:
        m = None
    if not m:
        return "not of the form `VIS use CHILD::{A, B};`"
    names = [x.strip() for x in (m.group(3) if m.group(3) is not None else m.group(4)).split(",")]
    if len(names) > 1 and names[-1] == "":
        names.pop()
    if not all(re.fullmatch(r"[A-Za-z_]\w*", x) for x in names):
        return "not of the form `VIS use CHILD::{A, B};`"
    return (m.group(1) or "").strip(), m.group(2), names


def glob_child(line: str):
    """CHILD of a private `use CHILD::*;` line, else None."""
    m = re.fullmatch(r"use (\w+)::\*;", " ".join(mask(line).split()))
    return m.group(1) if m else None


def glob_surface(text: str, facade_path: str):
    """(S, None) = names a `use CHILD::*;` brings into the façade (OD-MOD-BC-01E-FACADE-GLOB-01 G2), else (None, reason)."""
    parts = list(Path(facade_path).with_suffix("").parts)
    parts = parts[1:] if parts and parts[0] == "src" else parts
    if parts and parts[-1] in ("lib", "main", "mod"):
        parts.pop()
    allowed = {"::".join(["crate", *parts[:k]]) for k in range(len(parts) + 1)}
    if re.search(r"\bmacro_export\b", mask(text)):
        return None, "`#[macro_export]`"
    names = set()
    for kind, _, line, raw in split_items(text, True)[0]:
        m = mask(raw)
        m = m[after_attrs(m):]
        vm = re.match(r"pub\b\s*(\([^)]*\))?\s*", m)
        vis = re.sub(r"\s+", "", vm.group(1) or "") if vm else None  # None private, "" `pub`
        if vm:
            m = m[vm.end():]
        if kind in ("unknown", "macro"):
            return None, f"unclassifiable or macro item at line {line}"
        if kind == "use":
            if vm:
                return None, f"non-private `use` at line {line}"
            continue
        if kind not in NAMED_KINDS and kind != "modline":
            continue
        if vis is None or vis == "(self)":
            continue
        if vis not in ("", "(crate)", "(super)"):
            im = re.fullmatch(r"\(in(crate(?:::\w+)*)\)", vis)  # whitespace was stripped: `pub(in crate::P)`
            if not im:
                return None, f"unsupported visibility `pub{vis}` at line {line}"
            if im.group(1) not in allowed:
                continue
        nm = NAMED.match(m)
        if nm and nm.group(2) != "_":
            names.add(nm.group(2))
    return names, None


def check_facade(files: dict, origin: dict, head_read, origin_read=None) -> list:
    """M4: a facade commit only adds `VIS use CHILD::{..};` lines to the façade file (§2.1).

    Removed and added `use` lines are paired per CHILD over the whole file (OD-MOD-BC-01E-FACADE-PAIRING-01 P1);
    `origin` / `origin_read` read the façade / any file at the surface base (P2)."""
    if len(files) != 1:
        return [f"range:1: facade commit must change exactly one façade file (changed {len(files)})"]
    (path, (old, new)), = files.items()
    if old is None or new is None or origin.get(path) is None:
        return [f"{path}:1: façade file must exist at base and head"]
    try:
        base_items, head_items = named_items(origin[path]), named_items(new)
        children = {m.group(1) for k, t, _ in split_items(new)[0] for m in [re.fullmatch(r"(?:pub(?:\([^)]*\))? )?mod (\w+);", t)] if k == "modline" and m}
    except ValueError as e:
        return [f"{path}:1: unparsable ({e})"]
    head_names = {n for _, n in head_items}
    a, b, problems = logical_lines(old, True), logical_lines(new, True), []
    seen = Counter(n for l in a for r in [parse_reexport(l)] if not isinstance(r, str) for n in r[2])
    ga, gb = Counter(glob_child(l) for l in a), Counter(glob_child(l) for l in b)
    globbed = sorted(c for c in children if ga[c] > gb[c])  # G1: a private `use CHILD::*;` line was removed
    removed, added = [], []
    for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
        if tag != "equal":
            removed += a[i1:i2]
            added += b[j1:j2]
    gone, kept = {}, {}
    for l in removed:
        if glob_child(l) in globbed:
            continue
        r = parse_reexport(l, True)
        if isinstance(r, str) or r[0] != "":
            problems.append(f"{path}:1: removed line not allowed ({r if isinstance(r, str) else 'not private'}): {l[:100]}")
        elif r[1] not in children:
            problems.append(f"{path}:1: removed line imports from `{r[1]}`, not a `mod {r[1]};` of the façade: {l[:100]}")
        else:
            gone.setdefault(r[1], Counter()).update(r[2])
    for l in added:
        r = parse_reexport(l, True)
        if isinstance(r, str) or (r[0] == "" and r[1] not in gone and r[1] not in globbed):
            problems.append(f"{path}:1: facade line not allowed ({r if isinstance(r, str) else 'private import without a replaced one'}): {l[:100]}")
            continue
        vis, child, names = r
        if vis == "":
            kept.setdefault(child, Counter()).update(names)
            continue
        child_names = None
        if child not in children:
            problems.append(f"{path}:1: `{child}` is not a `mod {child};` declared in the façade: {l[:100]}")
        else:
            text = head_read(child_path(path, child))
            try:
                child_names = None if text is None else {n for _, n in named_items(text)}
            except ValueError:
                child_names = None
            if child_names is None:
                problems.append(f"{path}:1: child module file for `{child}` missing or unparsable")
            if origin_read is not None:
                otext = origin_read(child_path(path, child))
                try:
                    if otext is not None and (dup := {n for _, n in named_items(otext)} & set(names)):
                        problems.append(f"{path}:1: {sorted(dup)} already defined in child `{child}` at the surface base")
                except ValueError:
                    problems.append(f"{path}:1: child module `{child}` unparsable at the surface base")
        for n in names:
            seen[n] += 1
            bv = [v for v, x in base_items if x == n]
            if seen[n] > 1:
                problems.append(f"{path}:1: duplicate re-export of `{n}`")
            if not bv:
                problems.append(f"{path}:1: `{n}` was not an item of the façade at base")
            elif any(v != vis for v in bv):
                problems.append(f"{path}:1: wrong visibility for `{n}`: `{vis} use` but base is `{bv[0]}`")
            if n in head_names:
                problems.append(f"{path}:1: `{n}` is still defined in the façade")
            if child_names is not None and n not in child_names:
                problems.append(f"{path}:1: `{n}` is not defined in child module `{child}`")
        kept.setdefault(child, Counter()).update(names)
    for child, names in gone.items():
        if kept.get(child, Counter()) != names:
            problems.append(f"{path}:1: replacement changes the names imported from `{child}` (removed {sorted(names)}, added {sorted(kept.get(child, Counter()))})")
    for child in globbed:  # OD-MOD-BC-01E-FACADE-GLOB-01 G2-G5
        text = head_read(child_path(path, child))
        try:
            surface, why = (None, "child module file missing") if text is None else glob_surface(text, path)
        except ValueError as e:
            surface, why = None, f"unparsable ({e})"
        if surface is None:
            problems.append(f"{path}:1: glob surface of `{child}` not computable: {why}")
            continue
        surface -= head_names  # G3: façade definitions shadowed the glob
        got = Counter()
        for l in b:
            r = parse_reexport(l, True)
            if isinstance(r, str):
                if re.match(r"(?:pub(?:\([^)]*\))? )?use " + child + r"::", " ".join(mask(l).split())):
                    problems.append(f"{path}:1: import from `{child}` not allowed ({r}): {l[:100]}")  # G5 + G4 line rules
            elif r[1] == child:
                got.update(r[2])
        if set(got) != surface or any(c > 1 for c in got.values()):
            problems.append(f"{path}:1: imports from `{child}` do not cover its glob surface exactly (|S|={len(surface)}; missing {sorted(surface - set(got))}, extra {sorted(set(got) - surface)}, duplicated {sorted(n for n, c in got.items() if c > 1)})")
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


def verify(repo: Path, base: str, rng: str, allow: dict, bootstrap: bool, wiring: bool = False, facade: bool = False, surface_base: str = "") -> list:
    a, _, b = rng.partition("..")
    if not b:
        raise GitError("range must be A..B")
    a = a or base
    if base and not facade and git(repo, "rev-parse", base).strip() != git(repo, "rev-parse", a).strip():
        raise GitError("--base and --range start differ")
    problems = []
    if surface_base:
        try:
            git(repo, "merge-base", "--is-ancestor", surface_base, a)
        except GitError:
            problems.append(f"range:1: --surface-base {surface_base} is not an ancestor of the range base")
    if git(repo, "rev-list", "--merges", f"{a}..{b}").strip():
        problems.append("range:1: merge commits are rejected")
    entries, binary = changes(repo, a, b)
    if not entries and not binary and not git(repo, "rev-list", "--count", f"{a}..{b}").strip() != "0":
        problems.append("range:1: empty range (no commits)")
    problems += [f"{p}:1: binary change rejected" for p in binary]
    strict = allow.get("strict", {})
    if bootstrap:
        permitted = set(allow["bootstrap_paths"])
    elif wiring or facade:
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
    elif facade:
        rev = surface_base or base or a
        origin = {p: blob(repo, rev, p) for p in files}
        problems += check_facade(files, origin, lambda p: blob(repo, b, p), lambda p: blob(repo, rev, p))
    else:
        problems += check_wiring(files, (lambda p: blob(repo, surface_base, p)) if surface_base else None) if wiring else check_move(files)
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
ALLOW3 = {
    "schema": SCHEMA,
    "bootstrap_paths": [],
    "strict": {"move_paths": ["src/hir.rs", "src/hir/lowering/mod.rs", "src/hir/lowering/x.rs", "src/hir/lowering/x/mod.rs", "src/hir/walk.rs", "src/semantic_gate.rs", "src/semantic_gate/mod.rs", "src/semantic_gate/x.rs"], "policy_paths": []},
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


def facade_scenario(base: dict, moved: dict, facade: dict, via: str = "base", rev=None) -> list:
    """Three commits (base, move, facade); verify the facade commit with `--base` (or `--surface-base` if `via` is "surface") = the first.

    `rev(repo, heads)` overrides the surface base revision."""
    r = Repo()
    heads = []
    for files in (base, moved, facade):
        for p, t in files.items():
            r.write(p, t)
        heads.append(r.commit("c"))
    if via == "surface":
        return verify(r.dir, "", f"{heads[1]}..{heads[2]}", ALLOW2, False, facade=True, surface_base=rev(r, heads) if rev else heads[0])
    return verify(r.dir, heads[0], f"{heads[1]}..{heads[2]}", ALLOW2, False, facade=True)


def reach_scenario(rev: dict, base: dict, head: dict, surface: bool = True) -> list:
    """Three commits (surface base REV, range base, head); verify `--wiring` on the last, with `--surface-base` REV if `surface`."""
    r = Repo()
    heads = []
    for files in (rev, base, head):
        for p, t in files.items():
            r.write(p, t)
        heads.append(r.commit("c"))
    return verify(r.dir, "", f"{heads[1]}..{heads[2]}", ALLOW3, False, wiring=True, surface_base=heads[0] if surface else "")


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
    r_empty = Repo()
    r_empty.write("x.txt", "1")
    empty_base = r_empty.commit("base")
    expect("empty range rejected", verify(r_empty.dir, empty_base, f"{empty_base}..{empty_base}", ALLOW, False), False, "empty range (no commits)")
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
    for name, add, ok in [
        ("cfg(test) use", "#[cfg(test)] use a::b;\n", True),
        ("cfg(test) use braces", "#[cfg(test)] use a::{b, c};\n", True),
        ("cfg(test) multi-line use", "#[cfg(test)]\nuse a::{\n    b,\n    c,\n};\n", True),
        ("cfg(test) own line use", "#[cfg(test)]\nuse a::b;\n", True),
        ("cfg(test) pub use", "#[cfg(test)] pub use a::b;\n", False),
        ("cfg(test) pub(super) use", "#[cfg(test)] pub(super) use a::b;\n", False),
        ("cfg(not(test)) use", "#[cfg(not(test))] use a::b;\n", False),
        ("cfg(all(test, unix)) use", "#[cfg(all(test, unix))] use a::b;\n", False),
        ("allow use", "#[allow(unused_imports)] use a::b;\n", False),
    ]:
        m3(name, "fn f() {}\n", add + "fn f() {}\n", ok, "" if ok else "wiring change")
    # M3 anchor: word boundary, logical-line start, outer attributes
    m3("field named public_x", "struct S {\n    public_x: u8,\n    pubkey: u8,\n}\n", "struct S {\n    pub(super) public_x: u8,\n    pub(super) pubkey: u8,\n}\n", True)
    m3("pub fn gains second visibility", "pub fn f() {}\n", "pub(super) pub fn f() {}\n", False, "wiring change")
    m3("mid-line insertion", "fn f() {}\nfoo(a);\n", "fn f() {}\nfoo(pub(super) a);\n", False, "wiring change")
    m3("insertion after outer attribute", "#[allow(x)] fn f() {}\n", "#[allow(x)] pub(super) fn f() {}\n", True)
    m3("insertion before outer attribute", "#[allow(x)] fn f() {}\n", "pub(super) #[allow(x)] fn f() {}\n", False, "wiring change")
    # M4: --facade
    FS, FA = "src/p.rs", "src/p/a.rs"
    FB = "pub struct X;\npub(crate) struct Y;\nfn keep() {}\n"
    FM = {FS: "mod a;\nfn keep() {}\n", FA: "pub(super) struct X;\npub(super) struct Y;\npub(super) struct Q;\n"}
    fac = lambda name, lines, ok, needle="", moved=FM, extra=None, via="base", rev=None: expect(
        "M4 " + name, facade_scenario({FS: FB}, moved, {FS: moved[FS].replace("mod a;\n", "mod a;\n" + lines), **(extra or {})}, via, rev), ok, needle)
    fac("correct re-export", "pub use a::{X};\npub(crate) use a::{Y};\n", True)
    fac("multi-line braces", "pub use a::{\n    X,\n    Y,\n};\n", False, "wrong visibility")
    fac("multi-line braces ok", "pub use a::{\n    X,\n};\npub(crate) use a::{\n    Y,\n};\n", True)
    fac("single name without braces", "pub use a::X;\n", True)
    fac("glob", "pub use a::*;\n", False, "glob")
    fac("alias", "pub use a::{X as Z};\n", False, "alias")
    fac("self path", "pub use self::a::{X};\n", False, "self/super/crate")
    fac("crate path", "pub use crate::p::a::{X};\n", False, "self/super/crate")
    fac("wrong visibility", "pub use a::{Y};\n", False, "wrong visibility")
    fac("name never in the façade", "pub use a::{Q};\n", False, "was not an item")
    fac("name still defined in the façade", "pub use a::{X};\n", False, "still defined", moved={**FM, FS: "mod a;\npub struct X;\nfn keep() {}\n"})
    fac("kept name re-exported", "pub use a::{keep};\n", False, "wrong visibility")
    fac("duplicate in one line", "pub use a::{X, X};\n", False, "duplicate")
    fac("duplicate across lines", "pub use a::{X};\npub use a::{X};\n", False, "duplicate")
    fac("child not declared", "pub use b::{X};\n", False, "not a `mod b;`")
    fac("name missing in child", "pub use a::{X};\n", False, "not defined in child", moved={**FM, FA: "pub(super) struct Y;\n"})
    fac("extra line added", "pub use a::{X};\nfn extra() {}\n", False, "not allowed")
    fac("non-façade file changed too", "pub use a::{X};\n", False, "exactly one", extra={FA: FM[FA] + "pub(super) struct Z;\n"})
    # M4 replacement (OD-MOD-BC-01E-FACADE-REPLACE-01): a private `use CHILD::..;` swapped for its re-export
    def rpl(name, old, new_, ok, needle="", moved=None):
        mv = moved or FM
        before = mv[FS].replace("mod a;\n", "mod a;\n" + old)
        expect("M4 replace " + name, facade_scenario({FS: FB}, {**mv, FS: before}, {FS: before.replace(old, new_)}), ok, needle)
    rpl("private to pub re-export", "use a::X;\n", "pub use a::X;\n", True)
    rpl("private list split", "use a::{X, Y};\n", "pub use a::X;\nuse a::Y;\n", True)
    rpl("name dropped", "use a::{X, Y};\n", "pub use a::X;\n", False, "changes the names")
    FMB = {**FM, FS: "mod a;\nmod b;\nfn keep() {}\n", "src/p/b.rs": "pub(super) struct X;\n"}
    rpl("covered by another child", "use a::X;\n", "pub use b::X;\n", False, "changes the names", FMB)
    # M4 private child glob (OD-MOD-BC-01E-FACADE-GLOB-01 G1-G6)
    GA = lambda body: {**FM, FA: body}
    rpl("glob covered by explicit imports", "use a::*;\n", "pub use a::X;\npub(crate) use a::Y;\nuse a::Q;\n", True)
    rpl("glob missing one visible item", "use a::*;\n", "pub use a::X;\npub(crate) use a::Y;\n", False, "cover")
    rpl("glob covered by mixed pub and private", "use a::*;\n", "pub use a::X;\nuse a::{Y, Q};\n", True)
    rpl("glob child private item ignored", "use a::*;\n", "pub use a::X;\n", True, moved=GA("struct Hid;\npub(super) struct X;\n"))
    rpl("glob name defined by the façade", "use a::*;\n", "pub use a::X;\n", True, moved={**GA("pub(super) struct X;\npub(super) fn keep() {}\n")})
    rpl("glob child has pub use", "use a::*;\n", "pub use a::X;\n", False, "not computable", GA("pub(super) struct X;\npub use other::Z;\n"))
    rpl("glob child has macro invocation", "use a::*;\n", "pub use a::X;\n", False, "not computable", GA("pub(super) struct X;\nthing! { x }\n"))
    rpl("pub glob removed", "pub use a::*;\n", "pub use a::X;\nuse a::{Y, Q};\n", False, "glob")
    rpl("crate glob removed", "use crate::p::a::*;\n", "pub use a::X;\nuse a::{Y, Q};\n", False, "glob")
    rpl("glob removed but another remains", "use a::*;\nuse a::*;\n", "pub use a::X;\nuse a::{Y, Q};\nuse a::*;\n", False, "glob")
    rpl("crate path removed", "use crate::p::a::X;\n", "pub use a::X;\n", False, "self/super/crate")
    rpl("alias removed", "use a::X as Z;\n", "pub use a::X;\n", False, "alias")
    rpl("pub(crate) removed", "pub(crate) use a::Y;\n", "pub(crate) use a::{Y};\n", False, "not private")
    rpl("unrelated line removed", "use a::X;\nuse std::fmt;\n", "pub use a::X;\n", False, "not a `mod std;`")
    # M4 P1/P2 (OD-MOD-BC-01E-FACADE-PAIRING-01): file-wide pairing and --surface-base
    FAR = {**FM, FS: "mod a;\nfn keep() {}\nfn k2() {}\nuse a::X;\n"}
    far = lambda name, after, ok, needle="", moved=FAR: expect("M4 P1 " + name, facade_scenario({FS: FB}, moved, {FS: after}), ok, needle)
    far("re-export on top, private import far below", "mod a;\npub use a::X;\nfn keep() {}\nfn k2() {}\n", True)
    far("removed import from another child", "mod a;\nmod b;\npub use a::X;\nfn keep() {}\nfn k2() {}\n", False, "changes the names", {**FMB, FS: "mod a;\nmod b;\nfn keep() {}\nfn k2() {}\nuse b::X;\n"})
    far("cross-hunk replacement reorders an unrelated line", "mod a;\npub use a::X;\nfn k2() {}\nfn keep() {}\n", False, "not allowed")
    fac("P2 surface base not an ancestor", "pub use a::{X};\n", False, "not an ancestor", via="surface", rev=lambda r, h: git(r.dir, "commit-tree", "-m", "orphan", git(r.dir, "rev-parse", h[0] + "^{tree}").strip()).strip())
    fac("P2 name not an item at surface base", "pub use a::{Q};\n", False, "was not an item", via="surface")
    fac("P2 name not an item of child at head", "pub use a::{X};\n", False, "not defined in child", moved={**FM, FA: "pub(super) struct Y;\n"}, via="surface")
    fac("P2 visibility differs", "pub use a::{Y};\n", False, "wrong visibility", via="surface")
    expect("M4 P2 name already in child at surface base", facade_scenario({FS: FB, FA: "pub(super) struct X;\n"}, FM, {FS: FM[FS].replace("mod a;\n", "mod a;\npub use a::{X};\n")}, "surface"), False, "already defined in child")
    expect("M4 P2 two-commit history", facade_scenario({FS: FB}, FM, {FS: FM[FS].replace("mod a;\n", "mod a;\npub use a::{X};\npub(crate) use a::{Y};\n")}, "surface"), True)
    expect("M4 non-façade file", facade_scenario({"src/lib.rs": "pub struct X;\n"}, {"src/lib.rs": "fn z() {}\n", "src/tests.rs": "pub(super) struct X;\n"}, {"src/lib.rs": "fn z() {}\npub use tests::{X};\n"}), False, "not a `mod tests;`")
    expect("M3 rejects unlisted path", scenario({"src/zz.rs": F2}, {"src/zz.rs": "use a::b;\n" + F2}, allow=ALLOW2, wiring=True), False, "not approved")
    # M3 R1/R2 (OD-MOD-BC-08B-REACH-01): ancestor reach and new module visibility, only with --surface-base
    H, X, LM = "src/hir.rs", "src/hir/lowering/x.rs", "src/hir/lowering/mod.rs"
    HV = "pub(in crate::hir) "
    r1 = lambda name, rev, base, head, ok, needle="", surface=True: expect("R1 " + name, reach_scenario({H: rev}, {H: "", X: base}, {X: head}, surface), ok, needle)
    r1("top-level fn", "fn f() {}\nfn g() {}\n", "fn f() {}\n", HV + "fn f() {}\n", True)
    IM = "impl Mono {\n    fn m(&self) {}\n    fn k(&self) {}\n}\n"
    r1("impl member", IM, "impl Mono {\n    fn m(&self) {}\n}\n", "impl Mono {\n    " + HV + "fn m(&self) {}\n}\n", True)
    FLD = "struct Mono {\n    a: u32,\n    b: Vec<(u8, u8)>,\n}\n"
    r1("struct field", FLD, FLD, FLD.replace("    a:", "    " + HV + "a:").replace("    b:", "    " + HV + "b:"), True)
    r1("pub(super) at REV", "pub(super) fn f() {}\n", "fn f() {}\n", HV + "fn f() {}\n", False, "wiring change")
    r1("pub(crate) at REV", "pub(crate) fn f() {}\n", "fn f() {}\n", HV + "fn f() {}\n", False, "wiring change")
    r1("item in cfg(test) mod at REV", "#[cfg(test)]\nmod tests {\n    fn f() {}\n}\n", "fn f() {}\n", HV + "fn f() {}\n", False, "wiring change")
    r1("absent from ancestor at REV", "fn g() {}\n", "fn f() {}\n", HV + "fn f() {}\n", False, "wiring change")
    r1("ambiguous at REV", "#[cfg(a)]\nfn f() { 1 }\n#[cfg(b)]\nfn f() { 2 }\n", "fn f() {}\n", HV + "fn f() {}\n", False, "wiring change")
    r1("member of other impl header", IM, "impl Other {\n    fn m(&self) {}\n}\n", "impl Other {\n    " + HV + "fn m(&self) {}\n}\n", False, "wiring change")
    r1("tuple field", "struct Mono(u8);\n", "struct Mono(u8);\n", "struct Mono(" + HV + "u8);\n", False, "wiring change")
    r1("other module", "fn f() {}\n", "fn f() {}\n", "pub(in crate::other) fn f() {}\n", False, "wiring change")
    r1("crate", "fn f() {}\n", "fn f() {}\n", "pub(in crate) fn f() {}\n", False, "wiring change")
    r1("pub(crate)", "fn f() {}\n", "fn f() {}\n", "pub(crate) fn f() {}\n", False, "wiring change")
    r1("pub", "fn f() {}\n", "fn f() {}\n", "pub fn f() {}\n", False, "wiring change")
    r1("without --surface-base", "fn f() {}\n", "fn f() {}\n", HV + "fn f() {}\n", False, "wiring change", surface=False)
    expect("R1 identity already in file at REV", reach_scenario({H: "fn f() {}\n", X: "fn f() {}\n"}, {H: "", X: "fn f() {}\n"}, {X: HV + "fn f() {}\n"}), False, "wiring change")
    expect("R1 ancestor file missing at REV", reach_scenario({"src/other.rs": "fn f() {}\n"}, {H: "", X: "fn f() {}\n"}, {X: HV + "fn f() {}\n"}), False, "wiring change")
    expect("R1 parent form pub(in crate::PARENT) unchanged", reach_scenario({H: "fn f() {}\n"}, {H: "", X: "fn f() {}\n"}, {X: "pub(in crate::hir::lowering) fn f() {}\n"}), True)
    r2 = lambda name, rev, line, ok, needle="", surface=True: expect("R2 " + name, reach_scenario({H: "", **rev}, {LM: "use super::*;\n", X: "fn f() {}\n"}, {LM: "use super::*;\n" + line}, surface), ok, needle)
    r2("pub(super) mod, new file", {}, "pub(super) mod x;\n", True)
    r2("pub(in crate::hir) mod, new file", {}, "pub(in crate::hir) mod x;\n", True)
    r2("pub(in crate::hir::lowering) mod", {}, "pub(in crate::hir::lowering) mod x;\n", True)
    r2("pub(super) mod, x.rs existed", {X: "fn g() {}\n"}, "pub(super) mod x;\n", False, "wiring change")
    r2("pub(super) mod, x/mod.rs existed", {"src/hir/lowering/x/mod.rs": "fn g() {}\n"}, "pub(super) mod x;\n", False, "wiring change")
    r2("pub(crate) mod", {}, "pub(crate) mod x;\n", False, "wiring change")
    r2("pub mod", {}, "pub mod x;\n", False, "wiring change")
    r2("pub(in crate) mod", {}, "pub(in crate) mod x;\n", False, "wiring change")
    r2("pub(in crate::other) mod", {}, "pub(in crate::other) mod x;\n", False, "wiring change")
    r2("pub(in crate::hir::lowering::x) mod", {}, "pub(in crate::hir::lowering::x) mod x;\n", False, "wiring change")
    r2_replace = lambda name, old, line: expect("R2 replacement " + name, reach_scenario({H: "", LM: old}, {LM: old, X: "fn f() {}\n"}, {LM: line, X: "fn f() {}\n"}), False, "wiring change")
    r2_replace("existing mod line", "mod old;\n", "pub(super) mod x;\n")
    r2_replace("existing use line", "use super::*;\n", "pub(super) mod x;\n")
    r2_replace("existing visibility line", "pub(super) fn old() {}\n", "pub(super) mod x;\n")
    r2("without --surface-base", {}, "pub(super) mod x;\n", False, "wiring change", surface=False)
    # T1 (OD-MOD-BC-09-LAYOUT-01): `pub(super)` in a top-level module file is crate reach
    TOP, TOPC = "src/semantic_gate.rs", "src/semantic_gate/x.rs"
    t1 = lambda name, rev, base, head, ok, needle="": expect("T1 " + name, reach_scenario({H: "", **rev}, base, head), ok, needle)
    t1("pub(super) fn in top-level file", {}, {TOP: "fn secret() {}\n"}, {TOP: "pub(super) fn secret() {}\n"}, False, "wiring change")
    t1("pub(super) mod x; new file in top-level file", {}, {TOP: "fn keep() {}\n"}, {TOP: "fn keep() {}\npub(super) mod x;\n"}, False, "wiring change")
    t1("pub(in crate::semantic_gate) mod x; in top-level file", {}, {TOP: "fn keep() {}\n"}, {TOP: "fn keep() {}\npub(in crate::semantic_gate) mod x;\n"}, True)
    t1("pub(super) fn in nested file", {}, {TOPC: "fn f() {}\n"}, {TOPC: "pub(super) fn f() {}\n"}, True)
    t1("pub(super) fn in top-level X/mod.rs", {}, {"src/semantic_gate/mod.rs": "fn secret() {}\n"}, {"src/semantic_gate/mod.rs": "pub(super) fn secret() {}\n"}, False, "wiring change")
    print(f"self-test: {'PASS' if not failures else 'FAIL ' + str(failures)}")
    return 0 if not failures else 1


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--bootstrap", action="store_true")
    ap.add_argument("--wiring", action="store_true", help="verify a wire: commit (M3)")
    ap.add_argument("--facade", action="store_true", help="verify a facade: commit (M4); --base is the PR base the re-exported items came from")
    ap.add_argument("--base")
    ap.add_argument("--surface-base", help="the PR's starting point. With --facade: re-exported items are checked against the façade at this revision (default: the range base). With --wiring: enables R1/R2 (OD-MOD-BC-08B-REACH-01)")
    ap.add_argument("--range", dest="rng")
    ap.add_argument("--allowlist", default="research/mod_bc/move-allowlist.json")
    ap.add_argument("--repo", default=".")
    try:
        args = ap.parse_args(argv)
    except SystemExit:
        return 2
    if args.self_test:
        return self_test()
    if args.wiring + args.bootstrap + args.facade > 1:
        print("usage: --wiring, --bootstrap and --facade are exclusive", file=sys.stderr)
        return 2
    if args.surface_base and not (args.facade or args.wiring):
        print("usage: --surface-base needs --facade or --wiring", file=sys.stderr)
        return 2
    if not (args.base or args.rng):
        print("usage: --base REF or --range A..B required", file=sys.stderr)
        return 2
    try:
        repo = Path(args.repo).resolve()
        rng = args.rng or f"{args.base}..HEAD"
        problems = verify(repo, args.base or "", rng, load_allowlist(repo / args.allowlist), args.bootstrap, args.wiring, args.facade, args.surface_base or "")
    except (GitError, OSError, ValueError, KeyError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    for p in problems:
        print(p)
    print(f"verify_move_only: {'FAIL' if problems else 'PASS'} ({len(problems)} mismatches)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
