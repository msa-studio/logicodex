"""F2: affine (move/use-after-move) analysis complexity -- HOST MODEL ONLY.

This is a host model of a per-variable abstract-state analysis. It is NOT a
compiler proof, NOT an HIR pass, and NOT semantic_gate behavior.

Per-variable abstract value is a subset of {O (owned), M (moved)}. A variable
not in the state map is unbound. Join is set union; loops are zero-or-more with
a fixpoint. `full` keeps {O,M} ("maybe moved"); the two collapsed modes fold
{O,M} into a single state to test whether three states are needed.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
from scenario import Scenario

LABEL = "HOST_MODEL_NOT_COMPILER_PROOF"
MODES = ("full", "collapse_to_moved", "collapse_to_owned")
O, M = "O", "M"
DROP = {("O",): "DROP_STATIC", ("M",): "NO_DROP", ("M", "O"): "DROP_FLAG_REQUIRED"}


def _norm(s, mode):
    s = frozenset(s)
    if len(s) == 2 and mode == "collapse_to_moved":
        return frozenset((M,))
    if len(s) == 2 and mode == "collapse_to_owned":
        return frozenset((O,))
    return s


class _Run:
    def __init__(self, mode):
        self.mode = mode
        self.errors = set()
        self.seen = set()
        self.loop_iterations = 0

    def _record(self, st):
        for v, s in st.items():
            self.seen.add(tuple(sorted(s)))

    def _join(self, a, b):
        out = {}
        for v in a:
            if v in b:
                out[v] = _norm(a[v] | b[v], self.mode)
        return out

    def _check(self, st, v):
        s = st.get(v)
        if s is None:
            self.errors.add("UNBOUND:" + v)
        elif s == {M}:
            self.errors.add("USE_AFTER_MOVE:" + v)
        elif s != {O}:
            self.errors.add("MAYBE_MOVED:" + v)

    def block(self, ops, st):
        st = dict(st)
        for op in ops:
            kind = op[0]
            if kind == "def":
                if O in st.get(op[1], ()):
                    self.errors.add("REDEFINE_OWNED:" + op[1])
                st[op[1]] = frozenset((O,))
            elif kind == "use":
                self._check(st, op[1])
            elif kind == "move":
                self._check(st, op[1])
                if op[1] in st:
                    st[op[1]] = frozenset((M,))
            elif kind == "if":
                st = self._join(self.block(op[1], st), self.block(op[2], st))
            elif kind == "loop":
                entry = dict(st)
                while True:
                    self.loop_iterations += 1
                    nxt = self._join(entry, self.block(op[1], entry))
                    if nxt == entry:
                        break
                    entry = nxt
                st = entry
            else:
                raise ValueError(kind)
            self._record(st)
        return st


def analyze(prog, mode="full"):
    r = _Run(mode)
    final = r.block(prog, {})
    return {
        "errors": sorted(r.errors),
        "final": {v: sorted(s) for v, s in sorted(final.items())},
        "drop_plan": {v: DROP[tuple(sorted(s))] for v, s in sorted(final.items())},
        "states_observed": sorted(r.seen),
        "loop_iterations": r.loop_iterations,
        "label": LABEL,
    }


CASES = {
    "straight_move_then_use": (
        [("def", "a"), ("move", "a"), ("use", "a")]),
    "straight_use_then_move": (
        [("def", "a"), ("use", "a"), ("move", "a")]),
    "branch_both_move": (
        [("def", "a"), ("if", [("move", "a")], [("move", "a")]), ("use", "a")]),
    "branch_one_move_then_use": (
        [("def", "a"), ("if", [("move", "a")], []), ("use", "a")]),
    "branch_one_move_no_use": (
        [("def", "a"), ("if", [("move", "a")], [])]),
    "branch_neither_move": (
        [("def", "a"), ("if", [("use", "a")], [("use", "a")]), ("move", "a")]),
    "loop_move_in_body": (
        [("def", "a"), ("loop", [("move", "a")])]),
    "loop_move_then_redefine": (
        [("def", "a"), ("loop", [("move", "a"), ("def", "a")]), ("use", "a")]),
    "branch_def_one_side": (
        [("if", [("def", "b")], []), ("use", "b")]),
    "two_vars_independent": (
        [("def", "a"), ("def", "b"), ("move", "a"), ("use", "b")]),
}

# (errors, drop_plan, states_observed, loop_iterations) per mode, as literals.
EXPECTED = {
    "straight_move_then_use": {
        "full": (["USE_AFTER_MOVE:a"], {"a": "NO_DROP"}, [("M",), ("O",)], 0),
        "collapse_to_moved": (["USE_AFTER_MOVE:a"], {"a": "NO_DROP"}, [("M",), ("O",)], 0),
        "collapse_to_owned": (["USE_AFTER_MOVE:a"], {"a": "NO_DROP"}, [("M",), ("O",)], 0)},
    "straight_use_then_move": {
        m: ([], {"a": "NO_DROP"}, [("M",), ("O",)], 0) for m in MODES},
    "branch_both_move": {
        m: ([("USE_AFTER_MOVE:a")], {"a": "NO_DROP"}, [("M",), ("O",)], 0) for m in MODES},
    "branch_one_move_then_use": {
        "full": (["MAYBE_MOVED:a"], {"a": "DROP_FLAG_REQUIRED"}, [("M",), ("M", "O"), ("O",)], 0),
        "collapse_to_moved": (["USE_AFTER_MOVE:a"], {"a": "NO_DROP"}, [("M",), ("O",)], 0),
        "collapse_to_owned": ([], {"a": "DROP_STATIC"}, [("M",), ("O",)], 0)},
    "branch_one_move_no_use": {
        "full": ([], {"a": "DROP_FLAG_REQUIRED"}, [("M",), ("M", "O"), ("O",)], 0),
        "collapse_to_moved": ([], {"a": "NO_DROP"}, [("M",), ("O",)], 0),
        "collapse_to_owned": ([], {"a": "DROP_STATIC"}, [("M",), ("O",)], 0)},
    "branch_neither_move": {
        m: ([], {"a": "NO_DROP"}, [("M",), ("O",)], 0) for m in MODES},
    "loop_move_in_body": {
        "full": (["MAYBE_MOVED:a"], {"a": "DROP_FLAG_REQUIRED"},
                 [("M",), ("M", "O"), ("O",)], 2),
        "collapse_to_moved": (["USE_AFTER_MOVE:a"], {"a": "NO_DROP"}, [("M",), ("O",)], 2),
        "collapse_to_owned": ([], {"a": "DROP_STATIC"}, [("M",), ("O",)], 1)},
    "loop_move_then_redefine": {
        m: ([], {"a": "DROP_STATIC"}, [("M",), ("O",)], 1) for m in MODES},
    "branch_def_one_side": {
        m: (["UNBOUND:b"], {}, [("O",)], 0) for m in MODES},
    "two_vars_independent": {
        m: ([], {"a": "NO_DROP", "b": "DROP_STATIC"}, [("M",), ("O",)], 0) for m in MODES},
}


def _summ(case, mode):
    r = analyze(CASES[case], mode)
    return (r["errors"], r["drop_plan"], [tuple(s) for s in r["states_observed"]],
            r["loop_iterations"])


def scenarios():
    out = []
    for case in sorted(CASES):
        for mode in MODES:
            out.append(Scenario(
                "F2.%s.%s" % (case, mode), "F2", ("DS-3", "DS-1"),
                lambda c=case, m=mode: _result(c, m),
                {"outcome": _outcome(EXPECTED[case]["full"], EXPECTED[case][mode], mode),
                 "label": LABEL,
                 "errors": EXPECTED[case][mode][0],
                 "drop_plan": EXPECTED[case][mode][1],
                 "states_observed": [list(s) for s in EXPECTED[case][mode][2]],
                 "loop_iterations": EXPECTED[case][mode][3]}))
    return out


def _outcome(full, got, mode):
    if mode == "full":
        return "FULL_DOMAIN_BASELINE"
    return "COLLAPSED_AGREES_WITH_FULL" if got[:2] == full[:2] else "COLLAPSED_DIVERGES_FROM_FULL"


def _result(case, mode):
    full = _summ(case, "full")
    got = _summ(case, mode)
    return {"outcome": _outcome(full, got, mode), "label": LABEL,
            "errors": got[0], "drop_plan": got[1],
            "states_observed": [list(s) for s in got[2]], "loop_iterations": got[3]}
