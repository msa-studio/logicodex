"""F3: second-class reference sufficiency (host model of a borrow rule).

Rule modeled: a reference may be bound to a local and passed to an access,
but may not be stored into a place or returned. A mutable borrow conflicts with
any other live borrow of an overlapping path (one path a prefix of the other);
two shared borrows never conflict. A borrow is live from creation to its last
use. `field_sensitive=False` treats every path as its root variable.

Each scenario carries a literal `ground_truth_safe` (whether the program is
memory-safe under ordinary reference semantics). The classification compares
the rule's verdict with that truth:
  ACCEPT_SAFE, REJECT_UNSAFE, REJECT_SAFE_FALSE_POSITIVE, ACCEPT_UNSAFE.
ACCEPT_UNSAFE would be an unsoundness and is never expected.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
from scenario import Scenario


def _overlap(p, q):
    return p[:len(q)] == q[:len(p)]


def check(prog, field_sensitive=True):
    """Return (verdict, reason). Ops: ("borrow", ref, path_tuple, "mut"|"shared"),
    ("use", ref), ("store", ref, path_tuple), ("return", ref)."""
    last_use = {}
    for i, op in enumerate(prog):
        if op[0] in ("use", "store", "return"):
            last_use[op[1]] = i
    live = {}  # ref -> (path, mode)
    for i, op in enumerate(prog):
        live = {r: v for r, v in live.items() if last_use.get(r, -1) >= i}
        if op[0] == "borrow":
            _, ref, path, mode = op
            if not field_sensitive:
                path = path[:1]
            for other, (opath, omode) in sorted(live.items()):
                if _overlap(path, opath) and "mut" in (mode, omode):
                    return "REJECTED", "ALIASING_MUTABLE_OVERLAP"
            live[ref] = (path, mode)
        elif op[0] == "store":
            return "REJECTED", "STORED_REFERENCE_ESCAPE"
        elif op[0] == "return":
            return "REJECTED", "RETURN_ESCAPE"
    return "ACCEPTED", "NONE"


def classify(verdict, safe):
    if verdict == "ACCEPTED":
        return "ACCEPT_SAFE" if safe else "ACCEPT_UNSAFE"
    return "REJECT_SAFE_FALSE_POSITIVE" if safe else "REJECT_UNSAFE"


X, XA, XB = ("x",), ("x", "a"), ("x", "b")

# id -> (program, field_sensitive, ground_truth_safe, expected verdict, reason)
CASES = {
    "sequential_mutable": (
        [("borrow", "r1", X, "mut"), ("use", "r1"), ("borrow", "r2", X, "mut"), ("use", "r2")],
        True, True, "ACCEPTED", "NONE"),
    "overlapping_mutable": (
        [("borrow", "r1", X, "mut"), ("borrow", "r2", X, "mut"), ("use", "r1"), ("use", "r2")],
        True, False, "REJECTED", "ALIASING_MUTABLE_OVERLAP"),
    "overlapping_mut_shared": (
        [("borrow", "r1", X, "mut"), ("borrow", "r2", X, "shared"), ("use", "r1"), ("use", "r2")],
        True, False, "REJECTED", "ALIASING_MUTABLE_OVERLAP"),
    "overlapping_shared_shared": (
        [("borrow", "r1", X, "shared"), ("borrow", "r2", X, "shared"), ("use", "r1"), ("use", "r2")],
        True, True, "ACCEPTED", "NONE"),
    "parent_child_overlap": (
        [("borrow", "r1", X, "mut"), ("borrow", "r2", XA, "mut"), ("use", "r1"), ("use", "r2")],
        True, False, "REJECTED", "ALIASING_MUTABLE_OVERLAP"),
    "disjoint_fields_sensitive": (
        [("borrow", "r1", XA, "mut"), ("borrow", "r2", XB, "mut"), ("use", "r1"), ("use", "r2")],
        True, True, "ACCEPTED", "NONE"),
    "disjoint_fields_whole_place": (
        [("borrow", "r1", XA, "mut"), ("borrow", "r2", XB, "mut"), ("use", "r1"), ("use", "r2")],
        False, True, "REJECTED", "ALIASING_MUTABLE_OVERLAP"),
    "stored_dangling": (
        [("borrow", "r1", X, "mut"), ("store", "r1", ("holder", "f")), ("use", "r1")],
        True, False, "REJECTED", "STORED_REFERENCE_ESCAPE"),
    "stored_view_outlives_nothing": (
        # holder and referent share one scope; storing is safe under ordinary references
        [("borrow", "r1", X, "shared"), ("store", "r1", ("view", "f"))],
        True, True, "REJECTED", "STORED_REFERENCE_ESCAPE"),
    "return_local_dangling": (
        [("borrow", "r1", ("local",), "mut"), ("return", "r1")],
        True, False, "REJECTED", "RETURN_ESCAPE"),
    "return_param_projection": (
        # returning a borrow derived from a caller-owned parameter is safe
        [("borrow", "r1", ("param", "f"), "shared"), ("return", "r1")],
        True, True, "REJECTED", "RETURN_ESCAPE"),
}


def scenarios():
    out = []
    for sid in sorted(CASES):
        prog, fs, safe, verdict, reason = CASES[sid]
        out.append(Scenario(
            "F3.%s" % sid, "F3", ("DS-3",),
            lambda p=prog, f=fs, s=safe: _run(p, f, s),
            {"outcome": classify(verdict, safe), "verdict": verdict, "reason": reason,
             "ground_truth_safe": safe, "field_sensitive": fs}))
    return out


def _run(prog, fs, safe):
    verdict, reason = check(prog, fs)
    return {"outcome": classify(verdict, safe), "verdict": verdict, "reason": reason,
            "ground_truth_safe": safe, "field_sensitive": fs}
