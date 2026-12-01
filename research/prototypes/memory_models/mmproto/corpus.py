"""Common scenario corpus executed identically for M13/M14/M15.

A step is (op, *args) naming a MemoryContract method, or
("expect", op, *args, expected_value). Execution stops at the first failure.
`expect` maps model -> None (all steps succeed) or (failing_step_index, Category).
Expectations record the hypothesis-under-test's *intended simulated behavior*;
they are not pass/fail verdicts about any candidate.
"""
from dataclasses import dataclass

from .contract import Category as K

U = K.UNSUPPORTED_MECHANISM


@dataclass(frozen=True)
class Scenario:
    id: str
    title: str
    criteria: tuple
    steps: tuple
    expect: dict


def _all(x):
    return {"M13": x, "M14": x, "M15": x}


def _only(model, own, others=None):
    """`own` for one model, UNSUPPORTED at step `others` (default 0) for the rest."""
    unsupported = (0 if others is None else others, U)
    return {m: (own if m == model else unsupported) for m in ("M13", "M14", "M15")}


CORPUS = (
    Scenario("copy_independence", "copy yields an independent value",
             ("DS-3", "HG-3"),
             (("alloc", "a", [1, 2]), ("copy", "a", "b"), ("poke", "b", 0, 9),
              ("expect", "read", "a", [1, 2]), ("expect", "read", "b", [9, 2])),
             _all(None)),
    Scenario("move_transfers_value", "move transfers the value to the destination",
             ("DS-3",),
             (("alloc", "a", 1), ("move", "a", "b"), ("expect", "read", "b", 1)),
             _all(None)),
    Scenario("use_after_move", "read of a moved-from name is rejected",
             ("DS-3", "DS-6", "HG-3", "HG-6"),
             (("alloc", "a", 1), ("move", "a", "b"), ("read", "a")),
             _all((2, K.USE_AFTER_MOVE))),
    Scenario("double_move", "second move from the same source is rejected",
             ("DS-3", "DS-6", "HG-6"),
             (("alloc", "a", 1), ("move", "a", "b"), ("move", "a", "c")),
             _all((2, K.USE_AFTER_MOVE))),
    Scenario("scoped_access_ok", "non-escaping mutable access then release",
             ("DS-3", "HG-3"),
             (("alloc", "a", 1), ("access_begin", "t", "a"), ("access_write", "t", 5),
              ("access_end", "t"), ("expect", "read", "a", 5)),
             _all(None)),
    Scenario("access_exclusivity", "direct read during mutable access is rejected",
             ("DS-3", "DS-6", "HG-6"),
             (("alloc", "a", 1), ("access_begin", "t", "a"), ("read", "a")),
             _all((2, K.ALIAS_VIOLATION))),
    Scenario("access_escape", "mutable access token stored beyond its scope",
             ("DS-3", "DS-6", "HG-3", "HG-6"),
             (("alloc", "a", 1), ("access_begin", "t", "a"), ("access_escape", "t", "d"),
              ("access_end", "t"), ("access_write", "d", 7)),
             {"M13": (2, K.ACCESS_ESCAPE), "M14": (4, K.ACCESS_EXPIRED),
              "M15": (4, K.ACCESS_EXPIRED)}),
    Scenario("region_export_by_value", "region value copied out survives close",
             ("DS-3", "HG-3"),
             (("region_open", "r"), ("region_alloc", "r", "x", [1]),
              ("region_export", "x", "y"), ("region_close", "r"),
              ("expect", "read", "y", [1])),
             _all(None)),
    Scenario("region_escape", "reference to region data escaping its region",
             ("DS-3", "DS-6", "HG-3", "HG-6"),
             (("region_open", "r"), ("region_alloc", "r", "x", 1),
              ("region_escape", "x", "d")),
             _all((2, K.REGION_ESCAPE))),
    Scenario("region_use_after_close", "region data read after region closed",
             ("DS-3", "DS-6", "HG-6"),
             (("region_open", "r"), ("region_alloc", "r", "x", 1),
              ("region_close", "r"), ("region_read", "x")),
             _all((3, K.USE_AFTER_REGION_RELEASE))),
    Scenario("region_alloc_after_close", "allocation into a closed region",
             ("DS-6", "HG-6"),
             (("region_open", "r"), ("region_close", "r"),
              ("region_alloc", "r", "x", 1)),
             _all((2, K.USE_AFTER_REGION_RELEASE))),
    Scenario("handle_roundtrip", "generational handle allocate and read",
             ("DS-4", "HG-4"),
             (("handle_new", "h", 1), ("expect", "handle_get", "h", 1)),
             _only("M14", None)),
    Scenario("stale_handle_after_reuse", "old handle used after its slot is reused",
             ("DS-3", "DS-6", "HG-3", "HG-6"),
             (("handle_new", "h1", 1), ("handle_free", "h1"), ("handle_new", "h2", 2),
              ("handle_get", "h1")),
             _only("M14", (3, K.STALE_HANDLE))),
    Scenario("handle_double_free", "second free of the same handle",
             ("DS-6", "HG-6"),
             (("handle_new", "h", 1), ("handle_free", "h"), ("handle_free", "h")),
             _only("M14", (2, K.STALE_HANDLE))),
    Scenario("slot_exhaustion", "slot table capacity exceeded",
             ("DS-2", "DS-6", "HG-2", "HG-6"),
             (("handle_new", "a", 1), ("handle_new", "b", 2), ("handle_new", "c", 3)),
             _only("M14", (2, K.SLOT_EXHAUSTED))),
    Scenario("shared_balanced", "retain/release balanced shared immutable value",
             ("DS-3", "DS-4", "HG-3", "HG-4"),
             (("shared_new", "s", [1]), ("shared_retain", "s", "t"),
              ("expect", "shared_read", "t", [1]), ("shared_release", "s"),
              ("shared_release", "t"), ("assert_balanced",)),
             _only("M15", None)),
    Scenario("shared_write_rejected", "mutation of shared immutable value",
             ("DS-3", "DS-6", "HG-6"),
             (("shared_new", "s", 1), ("shared_write", "s", 2)),
             _only("M15", (1, K.SHARED_MUTATION))),
    Scenario("rc_overflow", "retain beyond the count limit is guarded",
             ("DS-6", "HG-6"),
             (("shared_new", "s", 1), ("shared_retain", "s", "a1"),
              ("shared_retain", "s", "a2"), ("shared_retain", "s", "a3"),
              ("shared_retain", "s", "a4")),
             _only("M15", (4, K.RC_OVERFLOW))),
    Scenario("rc_double_release", "release without a matching retain",
             ("DS-6", "HG-6"),
             (("shared_new", "s", 1), ("shared_release", "s"), ("shared_release", "s")),
             _only("M15", (2, K.RC_IMBALANCE))),
    Scenario("rc_leak_detected", "unreleased retain detected at balance check",
             ("DS-6", "HG-6"),
             (("shared_new", "s", 1), ("shared_retain", "s", "t"),
              ("shared_release", "s"), ("assert_balanced",)),
             _only("M15", (3, K.RC_IMBALANCE))),
    Scenario("rc_use_after_release", "shared read through a released name",
             ("DS-3", "DS-6", "HG-6"),
             (("shared_new", "s", 1), ("shared_retain", "s", "t"),
              ("shared_release", "s"), ("shared_read", "s")),
             _only("M15", (3, K.USE_AFTER_RELEASE))),
    Scenario("shared_from_consumes_source", "promoting a value to shared consumes it",
             ("DS-3", "HG-3"),
             (("alloc", "a", [1]), ("shared_from", "a", "s"), ("read", "a")),
             _only("M15", (2, K.USE_AFTER_MOVE), others=1)),
    Scenario("duplicate_name", "rebinding a live name is rejected",
             ("DS-6", "HG-6"),
             (("alloc", "a", 1), ("alloc", "a", 2)),
             _all((1, K.DUPLICATE_NAME))),
    Scenario("unknown_name", "use of an unbound name is rejected",
             ("DS-6", "HG-6"),
             (("read", "z"),),
             _all((0, K.UNKNOWN_NAME))),
)
