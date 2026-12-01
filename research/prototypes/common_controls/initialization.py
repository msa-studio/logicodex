"""Definite-initialization state machine over a tiny structured program.

HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION. Not HIR, not
semantic_gate. Each (variable, field) holds the set of possible states
{U: uninitialized, I: initialized, M: moved}; a read is accepted only when the
set is exactly {I}. Branch joins are set unions; loops iterate to a fixpoint
with zero-or-more execution. Variables declared in only one branch/loop body
are dropped at the join (block scope).

Statements: ("decl", name, fields) ("assign", name, field) ("read", name, field)
("move", name) ("if", then_block, else_block) ("loop", body_block).
field is None for a scalar/whole-aggregate operation.
"""

INIT_UNDECLARED_VARIABLE = "INIT_UNDECLARED_VARIABLE"
INIT_USE_AFTER_MOVE = "INIT_USE_AFTER_MOVE"
INIT_USE_MAYBE_MOVED = "INIT_USE_MAYBE_MOVED"
INIT_USE_MAYBE_UNINIT_OR_MOVED = "INIT_USE_MAYBE_UNINIT_OR_MOVED"
INIT_USE_MAYBE_UNINITIALIZED = "INIT_USE_MAYBE_UNINITIALIZED"
INIT_USE_PARTIAL_INITIALIZED = "INIT_USE_PARTIAL_INITIALIZED"
INIT_USE_UNINITIALIZED = "INIT_USE_UNINITIALIZED"

CATEGORIES = (
    INIT_UNDECLARED_VARIABLE,
    INIT_USE_AFTER_MOVE,
    INIT_USE_MAYBE_MOVED,
    INIT_USE_MAYBE_UNINIT_OR_MOVED,
    INIT_USE_MAYBE_UNINITIALIZED,
    INIT_USE_PARTIAL_INITIALIZED,
    INIT_USE_UNINITIALIZED,
)

U, I, M = "U", "I", "M"
_WHOLE = ""


def decl(name, *fields):
    return ("decl", name, tuple(fields))


def assign(name, field=None):
    return ("assign", name, field)


def read(name, field=None):
    return ("read", name, field)


def move(name):
    return ("move", name)


def if_(then_block, else_block=()):
    return ("if", tuple(then_block), tuple(else_block))


def loop(body):
    return ("loop", tuple(body))


def _category(states):
    if states == {I}:
        return None
    if states == {U}:
        return INIT_USE_UNINITIALIZED
    if states == {M}:
        return INIT_USE_AFTER_MOVE
    if M in states:
        return INIT_USE_MAYBE_UNINIT_OR_MOVED if U in states else INIT_USE_MAYBE_MOVED
    return INIT_USE_MAYBE_UNINITIALIZED


def _copy(state):
    return {v: {k: set(s) for k, s in f.items()} for v, f in state.items()}


def _join(a, b):
    return {
        v: {k: a[v][k] | b[v][k] for k in a[v]}
        for v in a
        if v in b and a[v].keys() == b[v].keys()
    }


class _Analysis:
    def __init__(self):
        self.diags = set()

    def _diag(self, path, category, var, field):
        name = var if field in (None, _WHOLE) else "%s.%s" % (var, field)
        self.diags.add("%s %s %s" % (path, category, name))

    def block(self, stmts, state, path, record):
        for i, st in enumerate(stmts):
            state = self.stmt(st, state, "%s%d" % (path, i), record)
        return state

    def stmt(self, st, state, path, record):
        op = st[0]
        if op == "decl":
            state = _copy(state)
            fields = st[2] or (_WHOLE,)
            state[st[1]] = {f: {U} for f in fields}
        elif op == "assign":
            state = _copy(state)
            var, field = st[1], st[2]
            if var not in state or (field is not None and field not in state[var]):
                if record:
                    self._diag(path, INIT_UNDECLARED_VARIABLE, var, field)
                return state
            keys = [field] if field is not None else list(state[var])
            for k in keys:
                state[var][k] = {I}
        elif op in ("read", "move"):
            var = st[1]
            field = st[2] if op == "read" else None
            if var not in state or (field is not None and field not in state[var]):
                if record:
                    self._diag(path, INIT_UNDECLARED_VARIABLE, var, field)
                return state
            if record:
                self._check_read(path, state, var, field)
            if op == "move":
                state = _copy(state)
                for k in state[var]:
                    state[var][k] = {M}
        elif op == "if":
            a = self.block(st[1], state, path + ".t.", record)
            b = self.block(st[2], state, path + ".e.", record)
            state = _join(a, b)
        elif op == "loop":
            cur = state
            while True:
                out = self.block(st[1], cur, path + ".b.", False)
                nxt = _join(cur, out)
                if nxt == cur:
                    break
                cur = nxt
            if record:
                self.block(st[1], cur, path + ".b.", True)
            state = cur
        else:
            raise ValueError("unknown statement %r" % (op,))
        return state

    def _check_read(self, path, state, var, field):
        fields = state[var]
        if field is not None:
            cat = _category(fields[field])
            if cat:
                self._diag(path, cat, var, field)
            return
        bad = {k: s for k, s in fields.items() if s != {I}}
        if not bad:
            return
        some_init = len(bad) < len(fields) or any(I in s for s in bad.values())
        if len(fields) > 1 and some_init:
            self._diag(path, INIT_USE_PARTIAL_INITIALIZED, var, None)
            return
        union = set().union(*bad.values())
        self._diag(path, _category(union), var, None)


def analyze(program):
    """Return a sorted list of 'path CATEGORY var[.field]' diagnostics."""
    a = _Analysis()
    a.block(tuple(program), {}, "", True)
    return sorted(a.diags)
