"""F6: reference counting -- safety versus leak behavior, with operation counts.

`Heap` holds cells with a counter limited to `limit` (reduced width). Policies
on counter overflow/underflow: `reject` (report a category, state unchanged) or
`wrap` (naive modular arithmetic). An oracle tracks real holders so the
simulation can say whether a cell was freed while still held (a SAFETY
violation) or never freed although unreachable from roots (a LEAK, which is
not a safety violation). Counts of retain/release/free are explicit.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
from scenario import Scenario

OVERFLOW, UNDERFLOW = "RC_OVERFLOW", "RC_UNDERFLOW"


class Heap:
    def __init__(self, limit, policy="reject"):
        self.limit, self.policy = limit, policy
        self.count, self.freed, self.holders, self.edges = {}, set(), {}, {}
        self.ops = {"retains": 0, "releases": 0, "frees": 0, "rejected": 0}

    def new(self, cid, holder="root"):
        self.count[cid] = 1
        self.holders[cid] = {holder}
        self.edges[cid] = set()
        return "OK"

    def retain(self, cid, holder, counted=True):
        self.holders[cid].add(holder)  # oracle always records the real holder
        if not counted:
            return "OK"  # the discipline "forgot" the retain
        self.ops["retains"] += 1
        if self.count[cid] == self.limit:
            if self.policy == "reject":
                self.ops["rejected"] += 1
                return OVERFLOW
            self.count[cid] = 0
        else:
            self.count[cid] += 1
        return "OK"

    def release(self, cid, holder):
        self.ops["releases"] += 1
        if cid in self.freed or self.count[cid] == 0:
            if self.policy == "reject":
                self.ops["rejected"] += 1
                return UNDERFLOW
            self.count[cid] = self.limit
            return "OK"
        self.holders[cid].discard(holder)
        self.count[cid] -= 1
        if self.count[cid] == 0:
            self.freed.add(cid)
            self.ops["frees"] += 1
        return "OK"

    def link(self, src, dst):
        """src holds a counted reference to dst (edge for the host leak oracle)."""
        self.edges[src].add(dst)
        return self.retain(dst, src)

    def use_after_free(self):
        return sorted(c for c in self.freed if self.holders[c])

    def leaked(self):
        reach, stack = set(), [c for c in self.count if "root" in self.holders[c]]
        while stack:
            c = stack.pop()
            if c in reach:
                continue
            reach.add(c)
            stack.extend(sorted(self.edges[c]))
        return sorted(c for c in self.count if c not in reach and c not in self.freed)


def _report(h, outcome, **extra):
    r = {"outcome": outcome, "ops": dict(h.ops), "counts": dict(sorted(h.count.items())),
         "freed": sorted(h.freed), "use_after_free": h.use_after_free(), "leaked": h.leaked()}
    r.update(extra)
    return r


def balanced(n):
    h = Heap(limit=max(8, n + 2))
    h.new("a")
    for i in range(n):
        h.retain("a", "h%d" % i)
    for i in range(n):
        h.release("a", "h%d" % i)
    h.release("a", "root")
    return _report(h, "BALANCED_FREED_ONCE")


def overflow(policy):
    h = Heap(limit=3, policy=policy)
    h.new("a")
    results = [h.retain("a", "h%d" % i) for i in range(3)]
    out = "OVERFLOW_REJECTED_SAFE" if policy == "reject" else None
    if policy == "wrap":
        out = "OVERFLOW_WRAP_EARLY_FREE_UNSAFE" if h.count["a"] == 0 else "UNEXPECTED"
        if h.count["a"] == 0:
            h.freed.add("a")
            h.ops["frees"] += 1
    return _report(h, out, retain_results=results)


def underflow(policy):
    h = Heap(limit=3, policy=policy)
    h.new("a")
    first = h.release("a", "root")
    second = h.release("a", "root")
    out = "UNDERFLOW_REJECTED_SAFE" if policy == "reject" else "UNDERFLOW_WRAP_COUNTER_RESURRECTION"
    return _report(h, out, release_results=[first, second])


def cycle(kind):
    h = Heap(limit=8)
    h.new("a")
    if kind == "two_cell":
        h.new("b")
        h.link("a", "b")
        h.link("b", "a")
        h.release("a", "root")
        h.release("b", "root")
    else:
        h.link("a", "a")
        h.release("a", "root")
    return _report(h, "CYCLE_LEAK_NOT_SAFETY_VIOLATION")


def missing_retain():
    """A holder stores a reference without a counted retain: counts stay
    'balanced' (every counted retain is released) yet the cell is freed early."""
    h = Heap(limit=8)
    h.new("a")
    h.retain("a", "holder", counted=False)
    h.release("a", "root")
    return _report(h, "EARLY_FREE_UNDETECTED_BY_COUNTER")


def scenarios():
    out = []
    for n in (0, 1, 8):
        out.append(Scenario(
            "F6.balanced.n%d" % n, "F6", ("DS-3",), lambda n=n: balanced(n),
            {"outcome": "BALANCED_FREED_ONCE",
             "ops": {"retains": n, "releases": n + 1, "frees": 1, "rejected": 0},
             "counts": {"a": 0}, "freed": ["a"], "use_after_free": [], "leaked": []}))
    out.append(Scenario(
        "F6.overflow.reject", "F6", ("DS-3", "DS-6"), lambda: overflow("reject"),
        {"outcome": "OVERFLOW_REJECTED_SAFE",
         "ops": {"retains": 3, "releases": 0, "frees": 0, "rejected": 1},
         "counts": {"a": 3}, "freed": [], "use_after_free": [], "leaked": [],
         "retain_results": ["OK", "OK", OVERFLOW]}))
    out.append(Scenario(
        "F6.overflow.wrap", "F6", ("DS-3",), lambda: overflow("wrap"),
        {"outcome": "OVERFLOW_WRAP_EARLY_FREE_UNSAFE",
         "ops": {"retains": 3, "releases": 0, "frees": 1, "rejected": 0},
         "counts": {"a": 0}, "freed": ["a"], "use_after_free": ["a"], "leaked": [],
         "retain_results": ["OK", "OK", "OK"]}))
    out.append(Scenario(
        "F6.underflow.reject", "F6", ("DS-3", "DS-6"), lambda: underflow("reject"),
        {"outcome": "UNDERFLOW_REJECTED_SAFE",
         "ops": {"retains": 0, "releases": 2, "frees": 1, "rejected": 1},
         "counts": {"a": 0}, "freed": ["a"], "use_after_free": [], "leaked": [],
         "release_results": ["OK", UNDERFLOW]}))
    out.append(Scenario(
        "F6.underflow.wrap", "F6", ("DS-3",), lambda: underflow("wrap"),
        {"outcome": "UNDERFLOW_WRAP_COUNTER_RESURRECTION",
         "ops": {"retains": 0, "releases": 2, "frees": 1, "rejected": 0},
         "counts": {"a": 3}, "freed": ["a"], "use_after_free": [], "leaked": [],
         "release_results": ["OK", "OK"]}))
    for kind, counts, retains in (("two_cell", {"a": 1, "b": 1}, 2), ("self", {"a": 1}, 1)):
        out.append(Scenario(
            "F6.cycle.%s" % kind, "F6", ("DS-3",), lambda k=kind: cycle(k),
            {"outcome": "CYCLE_LEAK_NOT_SAFETY_VIOLATION",
             "ops": {"retains": retains, "releases": len(counts), "frees": 0, "rejected": 0},
             "counts": counts, "freed": [], "use_after_free": [],
             "leaked": sorted(counts)}))
    out.append(Scenario(
        "F6.missing_retain.balanced_counts_early_free", "F6", ("DS-3",), missing_retain,
        {"outcome": "EARLY_FREE_UNDETECTED_BY_COUNTER",
         "ops": {"retains": 0, "releases": 1, "frees": 1, "rejected": 0},
         "counts": {"a": 0}, "freed": ["a"], "use_after_free": ["a"], "leaked": []}))
    return out
