"""F5: generational-handle exhaustion with reduced-width generations.

A slot table has `slots` slots and generations of `width` bits (0..2^width-1).
A handle is (index, generation). Policies on free at the maximum generation:
  wrap   -- generation wraps to 0 (naive; expected to admit stale handles)
  retire -- the slot is permanently retired (capacity shrinks, never reused)
Stale detection is judged against an oracle: a handle is valid iff it is the
current live allocation of its slot. `explore` is bounded exhaustive search
over all alloc/free sequences up to a depth; it is a bounded check on this
simulation, not a proof about any real mechanism.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
from scenario import Scenario

OK, STALE, EXHAUSTED = "OK", "STALE_HANDLE", "EXHAUSTED"


class Table:
    def __init__(self, slots, width, policy):
        self.max_gen = (1 << width) - 1
        self.policy = policy
        self.gen = [0] * slots
        self.live = [None] * slots      # oracle: allocation serial, or None
        self.retired = [False] * slots
        self.serial = 0

    def alloc(self):
        for i in range(len(self.gen)):
            if self.live[i] is None and not self.retired[i]:
                self.serial += 1
                self.live[i] = self.serial
                return OK, (i, self.gen[i]), self.serial
        return EXHAUSTED, None, None

    def resolve(self, h):
        i, g = h
        return OK if (self.live[i] is not None and self.gen[i] == g) else STALE

    def free(self, h):
        if self.resolve(h) != OK:
            return STALE  # a stale free changes nothing
        i = h[0]
        self.live[i] = None
        if self.gen[i] == self.max_gen:
            if self.policy == "retire":
                self.retired[i] = True
            else:
                self.gen[i] = 0
        else:
            self.gen[i] += 1
        return OK


def explore(slots, width, policy, depth):
    """Search alloc/free sequences in a fixed order. Returns
    (sequences_checked, first_violation_or_None). A violation is a stale
    handle (per oracle) that `resolve` reports OK."""
    checked = [0]

    def violation(t, issued):
        for h, ser in issued:
            valid = t.live[h[0]] == ser
            if t.resolve(h) == OK and not valid:
                return h
        return None

    def rec(t, issued, trace, d):
        checked[0] += 1
        bad = violation(t, issued)
        if bad is not None:
            return {"stale_handle": list(bad), "trace": list(trace)}
        if d == 0:
            return None
        steps = [("alloc", None)] + [("free", k) for k in range(len(issued))]
        for kind, arg in steps:
            c = _clone(t)
            if kind == "alloc":
                st, h, ser = c.alloc()
                if st != OK:
                    continue
                r = rec(c, issued + [(h, ser)], trace + ["alloc%s" % (h,)], d - 1)
            else:
                c.free(issued[arg][0])
                r = rec(c, issued, trace + ["free%s" % (issued[arg][0],)], d - 1)
            if r is not None:
                return r
        return None

    first = rec(Table(slots, width, policy), [], [], depth)
    return checked[0], first


def _clone(t):
    c = Table(len(t.gen), 0, t.policy)
    c.max_gen = t.max_gen
    c.gen, c.live, c.retired, c.serial = list(t.gen), list(t.live), list(t.retired), t.serial
    return c


def sequential_exhaustion(width, policy):
    """Alloc then free one slot until alloc fails or a stale handle is accepted."""
    t = Table(1, width, policy)
    issued, allocs = [], 0
    for _ in range(4 * (1 << width) + 4):
        st, h, ser = t.alloc()
        if st != OK:
            return {"allocations_before_exhaustion": allocs, "retired_slots": sum(t.retired),
                    "stale_accepted": False, "final": EXHAUSTED}
        allocs += 1
        for oh, oser in issued:
            if t.resolve(oh) == OK and t.live[oh[0]] != oser:
                return {"allocations_before_exhaustion": allocs, "retired_slots": 0,
                        "stale_accepted": True, "final": "STALE_ACCEPTED"}
        issued.append((h, ser))
        t.free(h)
    return {"allocations_before_exhaustion": allocs, "retired_slots": sum(t.retired),
            "stale_accepted": False, "final": "NO_EXHAUSTION_IN_BOUND"}


def scenarios():
    out = []
    for width in (1, 2, 3):
        out.append(Scenario(
            "F5.retire.sequential.w%d" % width, "F5", ("DS-3", "DS-6"),
            lambda w=width: dict(sequential_exhaustion(w, "retire"), outcome="DETERMINISTIC_EXHAUSTION"),
            {"outcome": "DETERMINISTIC_EXHAUSTION", "allocations_before_exhaustion": 1 << width,
             "retired_slots": 1, "stale_accepted": False, "final": EXHAUSTED}))
        out.append(Scenario(
            "F5.wrap.sequential.w%d" % width, "F5", ("DS-3",),
            lambda w=width: _wrap_seq(w),
            {"outcome": "STALE_HANDLE_ACCEPTED_NAIVE_WRAP",
             "allocations_before_exhaustion": (1 << width) + 1,
             "retired_slots": 0, "stale_accepted": True, "final": "STALE_ACCEPTED"}))
    out.append(Scenario(
        "F5.wrap.counterexample.slots1.w1", "F5", ("DS-3",),
        lambda: _explore("wrap", 1, 1, 6),
        {"outcome": "STALE_HANDLE_ACCEPTED_NAIVE_WRAP", "stale_handle": [0, 0],
         "trace": ["alloc(0, 0)", "free(0, 0)", "alloc(0, 1)", "free(0, 0)",
                  "free(0, 1)", "alloc(0, 0)"],
         "sequences_checked": 10}))
    for slots, width, depth, seqs in ((1, 1, 7, 65), (1, 2, 8, 305), (2, 1, 6, 151)):
        out.append(Scenario(
            "F5.retire.bounded_exhaustive.slots%d.w%d.d%d" % (slots, width, depth), "F5", ("DS-3",),
            lambda s=slots, w=width, d=depth: _explore("retire", s, w, d),
            {"outcome": "NO_STALE_ACCEPTED_WITHIN_BOUND", "stale_handle": None, "trace": None,
             "sequences_checked": seqs}))
    out.append(Scenario(
        "F5.retire.stale_free_is_inert", "F5", ("DS-3", "DS-6"),
        _stale_free,
        {"outcome": "STALE_FREE_REJECTED_NO_STATE_CHANGE", "first": OK, "second": STALE,
         "generation_after": 1}))
    out.append(Scenario(
        "F5.retire.capacity_cost", "F5", ("DS-2",),
        _capacity_cost,
        {"outcome": "CAPACITY_LOSS_RECORDED", "slots": 2, "retired_slots": 2,
         "alloc_after_retirement": EXHAUSTED}))
    return out


def _wrap_seq(width):
    r = sequential_exhaustion(width, "wrap")
    r["outcome"] = "STALE_HANDLE_ACCEPTED_NAIVE_WRAP" if r["stale_accepted"] else "UNEXPECTED"
    return r


def _explore(policy, slots, width, depth):
    n, v = explore(slots, width, policy, depth)
    return {"outcome": "NO_STALE_ACCEPTED_WITHIN_BOUND" if v is None else "STALE_HANDLE_ACCEPTED_NAIVE_WRAP",
            "stale_handle": v and v["stale_handle"], "trace": v and v["trace"],
            "sequences_checked": n}


def _stale_free():
    t = Table(1, 2, "retire")
    _, h, _ = t.alloc()
    first = t.free(h)
    second = t.free(h)
    return {"outcome": "STALE_FREE_REJECTED_NO_STATE_CHANGE", "first": first,
            "second": second, "generation_after": t.gen[0]}


def _capacity_cost():
    t = Table(2, 1, "retire")
    for _ in range(4):
        _, h, _ = t.alloc()
        t.free(h)
    return {"outcome": "CAPACITY_LOSS_RECORDED", "slots": 2, "retired_slots": sum(t.retired),
            "alloc_after_retirement": t.alloc()[0]}
