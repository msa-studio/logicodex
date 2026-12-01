"""F1: mutable-value-semantics copying cost (operation/byte counters only).

An aggregate has `n` leaf elements of LEAF_BYTES each and crosses `k` transfer
boundaries. Counters are incremented per step in the simulation; expectations
in the corpus are independent closed forms. No wall-clock data.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
from scenario import Scenario

LEAF_BYTES = 8
SIZES = (1, 16, 256, 4096)
TRANSFERS = 4
STRATEGIES = ("naive_deep_copy", "move_transfer", "destination_style", "copy_elision")


def _counters():
    return {"allocations": 0, "element_copies": 0, "bytes_copied": 0,
            "moves": 0, "constructions": 0, "copies_requested": 0,
            "copies_elided": 0, "copies_performed": 0}


def _construct(c, n):
    c["constructions"] += 1
    c["allocations"] += 1
    c["bytes_copied"] += 0  # construction writes are not copies of an existing value


def _deep_copy(c, n):
    c["allocations"] += 1
    for _ in range(n):
        c["element_copies"] += 1
        c["bytes_copied"] += LEAF_BYTES


def simulate(strategy, n, k, source_live_after=None):
    """Transfer one aggregate across k boundaries. `source_live_after[i]` says
    whether the sender still uses its value after boundary i (needs a real copy)."""
    live = tuple(source_live_after) if source_live_after is not None else (False,) * k
    c = _counters()
    _construct(c, n)
    for i in range(k):
        if strategy == "naive_deep_copy":
            _deep_copy(c, n)
        elif strategy == "move_transfer":
            if live[i]:
                return {"outcome": "MOVE_INAPPLICABLE_SOURCE_LIVE", "counters": c, "boundary": i}
            c["moves"] += 1  # ownership of existing storage changes; no element is touched
        elif strategy == "destination_style":
            if live[i]:
                return {"outcome": "DESTINATION_INAPPLICABLE_SOURCE_LIVE", "counters": c, "boundary": i}
            # caller supplied the destination up front; the value was built in place
            c["moves"] += 0
        elif strategy == "copy_elision":
            c["copies_requested"] += 1
            if live[i]:
                c["copies_performed"] += 1
                _deep_copy(c, n)
            else:
                c["copies_elided"] += 1
        else:
            raise ValueError(strategy)
    return {"outcome": "COST_RECORDED", "counters": c}


def _expected_counters(strategy, n, k, live_count=0):
    z = _counters()
    z["constructions"] = 1
    z["allocations"] = 1
    if strategy == "naive_deep_copy":
        z["allocations"] += k
        z["element_copies"] = n * k
        z["bytes_copied"] = n * k * LEAF_BYTES
    elif strategy == "move_transfer":
        z["moves"] = k
    elif strategy == "copy_elision":
        z["copies_requested"] = k
        z["copies_elided"] = k - live_count
        z["copies_performed"] = live_count
        z["allocations"] += live_count
        z["element_copies"] = n * live_count
        z["bytes_copied"] = n * live_count * LEAF_BYTES
    return z


def _scen(strategy, n):
    return Scenario(
        "F1.%s.n%d" % (strategy, n), "F1", ("DS-3", "DS-4"),
        lambda: simulate(strategy, n, TRANSFERS),
        {"outcome": "COST_RECORDED", "counters": _expected_counters(strategy, n, TRANSFERS)})


def _elision_live(live):
    pat = (True, False, True, False)[:TRANSFERS] if live else (False,) * TRANSFERS
    return pat


def scenarios():
    out = [_scen(s, n) for s in STRATEGIES for n in SIZES]
    pat = (True, False, True, False)
    out.append(Scenario(
        "F1.copy_elision.mixed_liveness.n256", "F1", ("DS-3",),
        lambda: simulate("copy_elision", 256, TRANSFERS, pat),
        {"outcome": "COST_RECORDED", "counters": _expected_counters("copy_elision", 256, TRANSFERS, 2)}))
    out.append(Scenario(
        "F1.copy_elision.all_live.n256", "F1", ("DS-3",),
        lambda: simulate("copy_elision", 256, TRANSFERS, (True,) * TRANSFERS),
        {"outcome": "COST_RECORDED",
         "counters": _expected_counters("copy_elision", 256, TRANSFERS, TRANSFERS)}))
    # Falsification: move and destination-style do not apply while the source stays live.
    for strat, name in (("move_transfer", "MOVE_INAPPLICABLE_SOURCE_LIVE"),
                        ("destination_style", "DESTINATION_INAPPLICABLE_SOURCE_LIVE")):
        out.append(Scenario(
            "F1.%s.source_live.n256" % strat, "F1", ("DS-3",),
            lambda s=strat: simulate(s, 256, TRANSFERS, (False, True, False, False)),
            {"outcome": name, "boundary": 1,
             "counters": dict(_expected_counters(strat, 256, TRANSFERS),
                              moves=1 if strat == "move_transfer" else 0)}))
    return out
