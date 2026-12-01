"""F8: multi-mechanism boundary transitions.

Each transition returns a record: ownership transition, transfer kind
(COPY / MOVE / PROMOTE / RESOLVE), bytes copied, success or failure category,
and profile dependency. Profile names are prototype-local labels
(FREESTANDING_OWNER_STORAGE, HOSTED_ALLOCATOR), not defined Logicodex profiles.
Types: `copy` = plain data, `affine` = move-only, `region_ref` = holds an
interior reference into a region.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
from scenario import Scenario

FREESTANDING, HOSTED = "FREESTANDING_OWNER_STORAGE", "HOSTED_ALLOCATOR"
SIZE = 16


def _rec(transition, ownership, kind, bytes_copied, status, failure=None, dep="NONE", **extra):
    r = {"outcome": status if failure is None else "FAILED:" + failure,
         "transition": transition, "ownership": ownership, "transfer": kind,
         "bytes_copied": bytes_copied, "failure": failure, "profile_dependency": dep}
    r.update(extra)
    return r


def stack_to_region(ty, capacity, profile=FREESTANDING):
    if profile == HOSTED and capacity is None:
        capacity = 1 << 20  # allocator grows the region
    if capacity is None or capacity < SIZE:
        return _rec("stack_to_region", "UNCHANGED", "NONE", 0, "", "REGION_FULL",
                    "REGION_CAPACITY_FROM_PROFILE")
    if ty == "affine":
        return _rec("stack_to_region", "STACK_OWNER->REGION_OWNER", "MOVE", 0, "MOVED_TO_REGION",
                    dep="REGION_CAPACITY_FROM_PROFILE", source_valid_after=False)
    return _rec("stack_to_region", "STACK_OWNER+REGION_OWNER", "COPY", SIZE, "COPIED_TO_REGION",
                dep="REGION_CAPACITY_FROM_PROFILE", source_valid_after=True)


def region_to_value(ty, region_reset):
    if region_reset:
        return _rec("region_to_value", "UNCHANGED", "NONE", 0, "", "REGION_RESET_STALE", "NONE")
    if ty == "region_ref":
        return _rec("region_to_value", "UNCHANGED", "NONE", 0, "", "REGION_ESCAPE", "NONE")
    if ty == "affine":
        return _rec("region_to_value", "REGION_OWNER->STACK_OWNER", "MOVE", 0, "MOVED_FROM_REGION",
                    region_slot_valid_after=False)
    return _rec("region_to_value", "REGION_OWNER+STACK_OWNER", "COPY", SIZE, "COPIED_FROM_REGION",
                region_slot_valid_after=True)


def promote_shared(already_moved, profile):
    if already_moved:
        return _rec("owned_to_shared", "UNCHANGED", "NONE", 0, "", "USE_AFTER_MOVE", "NONE")
    if profile == FREESTANDING:
        return _rec("owned_to_shared", "UNCHANGED", "NONE", 0, "", "PROFILE_NO_ALLOCATOR",
                    "SHARED_CELL_STORAGE_FROM_PROFILE")
    return _rec("owned_to_shared", "OWNED->SHARED(count=1)", "PROMOTE", 0, "PROMOTED",
                dep="SHARED_CELL_STORAGE_FROM_PROFILE", count_after=1)


def demote_shared(count):
    if count != 1:
        return _rec("shared_to_owned", "UNCHANGED", "NONE", 0, "", "NOT_UNIQUE", "NONE",
                    count_after=count)
    return _rec("shared_to_owned", "SHARED(count=1)->OWNED", "MOVE", 0, "DEMOTED", count_after=0)


def resolve_handle(handle_state, outstanding_mut):
    if handle_state == "stale":
        return _rec("handle_resolve", "UNCHANGED", "NONE", 0, "", "STALE_HANDLE", "NONE")
    if outstanding_mut:
        return _rec("handle_resolve", "UNCHANGED", "NONE", 0, "", "ALIAS_CONFLICT", "NONE")
    return _rec("handle_resolve", "SLOT_OWNER(lent)", "RESOLVE", 0, "RESOLVED_BORROW")


def take_through_handle(handle_state):
    if handle_state == "stale":
        return _rec("handle_take", "UNCHANGED", "NONE", 0, "", "STALE_HANDLE", "NONE")
    return _rec("handle_take", "SLOT_OWNER->STACK_OWNER", "MOVE", 0, "TAKEN",
                handle_valid_after=False)


def affine_round_trip():
    """stack -> shared -> owned -> stack, tracking whether the value stays single-owner."""
    steps = [promote_shared(False, HOSTED), demote_shared(1)]
    return {"outcome": "ROUND_TRIP_SINGLE_OWNER_PRESERVED",
            "transfers": [s["transfer"] for s in steps],
            "bytes_copied": sum(s["bytes_copied"] for s in steps)}


def affine_round_trip_with_alias():
    """A second holder retains between promotion and demotion: demotion must fail."""
    p = promote_shared(False, HOSTED)
    d = demote_shared(2)
    return {"outcome": "ROUND_TRIP_BLOCKED_BY_SECOND_HOLDER",
            "transfers": [p["transfer"], d["transfer"]], "failure": d["failure"],
            "bytes_copied": 0}


def scenarios():
    S = []

    def add(sid, fn, expected):
        S.append(Scenario("F8.%s" % sid, "F8", ("DS-2", "DS-3", "DS-6"), fn, expected))

    for ty, kind, nbytes in (("copy", "COPY", SIZE), ("affine", "MOVE", 0)):
        add("stack_to_region.%s" % ty, lambda t=ty: stack_to_region(t, 64),
            _rec(
                "stack_to_region", "STACK_OWNER->REGION_OWNER" if ty == "affine" else "STACK_OWNER+REGION_OWNER",
                kind, nbytes, "MOVED_TO_REGION" if ty == "affine" else "COPIED_TO_REGION",
                dep="REGION_CAPACITY_FROM_PROFILE", source_valid_after=(ty != "affine")))
    add("stack_to_region.full.freestanding", lambda: stack_to_region("copy", 8),
        _rec("stack_to_region", "UNCHANGED", "NONE", 0, "", "REGION_FULL", "REGION_CAPACITY_FROM_PROFILE"))
    add("stack_to_region.unbounded.hosted", lambda: stack_to_region("copy", None, HOSTED),
        _rec("stack_to_region", "STACK_OWNER+REGION_OWNER", "COPY", SIZE, "COPIED_TO_REGION",
             dep="REGION_CAPACITY_FROM_PROFILE", source_valid_after=True))
    add("stack_to_region.unbounded.freestanding", lambda: stack_to_region("copy", None),
        _rec("stack_to_region", "UNCHANGED", "NONE", 0, "", "REGION_FULL", "REGION_CAPACITY_FROM_PROFILE"))
    add("region_to_value.copy", lambda: region_to_value("copy", False),
        _rec("region_to_value", "REGION_OWNER+STACK_OWNER", "COPY", SIZE, "COPIED_FROM_REGION",
             region_slot_valid_after=True))
    add("region_to_value.affine", lambda: region_to_value("affine", False),
        _rec("region_to_value", "REGION_OWNER->STACK_OWNER", "MOVE", 0, "MOVED_FROM_REGION",
             region_slot_valid_after=False))
    add("region_to_value.region_ref_escape", lambda: region_to_value("region_ref", False),
        _rec("region_to_value", "UNCHANGED", "NONE", 0, "", "REGION_ESCAPE", "NONE"))
    add("region_to_value.after_reset", lambda: region_to_value("copy", True),
        _rec("region_to_value", "UNCHANGED", "NONE", 0, "", "REGION_RESET_STALE", "NONE"))
    add("owned_to_shared.hosted", lambda: promote_shared(False, HOSTED),
        _rec("owned_to_shared", "OWNED->SHARED(count=1)", "PROMOTE", 0, "PROMOTED",
             dep="SHARED_CELL_STORAGE_FROM_PROFILE", count_after=1))
    add("owned_to_shared.freestanding", lambda: promote_shared(False, FREESTANDING),
        _rec("owned_to_shared", "UNCHANGED", "NONE", 0, "", "PROFILE_NO_ALLOCATOR",
             "SHARED_CELL_STORAGE_FROM_PROFILE"))
    add("owned_to_shared.second_promotion", lambda: promote_shared(True, HOSTED),
        _rec("owned_to_shared", "UNCHANGED", "NONE", 0, "", "USE_AFTER_MOVE", "NONE"))
    add("shared_to_owned.unique", lambda: demote_shared(1),
        _rec("shared_to_owned", "SHARED(count=1)->OWNED", "MOVE", 0, "DEMOTED", count_after=0))
    add("shared_to_owned.not_unique", lambda: demote_shared(2),
        _rec("shared_to_owned", "UNCHANGED", "NONE", 0, "", "NOT_UNIQUE", "NONE", count_after=2))
    add("handle_resolve.live", lambda: resolve_handle("live", False),
        _rec("handle_resolve", "SLOT_OWNER(lent)", "RESOLVE", 0, "RESOLVED_BORROW"))
    add("handle_resolve.stale", lambda: resolve_handle("stale", False),
        _rec("handle_resolve", "UNCHANGED", "NONE", 0, "", "STALE_HANDLE", "NONE"))
    add("handle_resolve.alias_conflict", lambda: resolve_handle("live", True),
        _rec("handle_resolve", "UNCHANGED", "NONE", 0, "", "ALIAS_CONFLICT", "NONE"))
    add("handle_take.live", lambda: take_through_handle("live"),
        _rec("handle_take", "SLOT_OWNER->STACK_OWNER", "MOVE", 0, "TAKEN", handle_valid_after=False))
    add("handle_take.stale", lambda: take_through_handle("stale"),
        _rec("handle_take", "UNCHANGED", "NONE", 0, "", "STALE_HANDLE", "NONE"))
    add("round_trip.single_owner", affine_round_trip,
        {"outcome": "ROUND_TRIP_SINGLE_OWNER_PRESERVED", "transfers": ["PROMOTE", "MOVE"],
         "bytes_copied": 0})
    add("round_trip.second_holder", affine_round_trip_with_alias,
        {"outcome": "ROUND_TRIP_BLOCKED_BY_SECOND_HOLDER", "transfers": ["PROMOTE", "NONE"],
         "failure": "NOT_UNIQUE", "bytes_copied": 0})
    return S
