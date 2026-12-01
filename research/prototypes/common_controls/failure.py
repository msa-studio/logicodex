"""Failure model split into four independent layers (PROVISIONAL HYPOTHESIS).

OD-RFP-1 (= OD-MEM-4 = OD-TEXT-2) is UNRESOLVED and BLOCKING. Nothing here
selects a failure policy, registers a diagnostic code, or defines a trap ABI.
It only demonstrates that the layers can be kept separate:

1. detection  - semantic category + phase (what went wrong, when)
2. identity   - stable provisional id derived from the category only
3. delivery   - profile-defined failure action (freestanding/hosted/managed)
4. reporting  - optional; can never change identity or action

HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
import bounds
import initialization
import target_layout

STATUS = "PROVISIONAL_HYPOTHESIS_OD-RFP-1_UNRESOLVED"

COMPILE_TIME = "COMPILE_TIME"
RUN_TIME = "RUN_TIME"

FREESTANDING = "freestanding"
HOSTED = "hosted"
MANAGED = "managed"
PROFILES = (FREESTANDING, HOSTED, MANAGED)

# Provisional failure actions; names are placeholders, not an ABI.
ACTIONS = {
    FREESTANDING: "TRAP",
    HOSTED: "ABORT",
    MANAGED: "RAISE",
}
_REPORTING_AVAILABLE = {FREESTANDING: False, HOSTED: True, MANAGED: True}


class UnregisteredCategory(Exception):
    pass


def _phase(category):
    return RUN_TIME if category.startswith("BOUNDS_") else COMPILE_TIME


# Codes follow sorted category order; they shift if categories are added.
# They are provisional labels, not entries in any diagnostic registry.
_ALL = sorted(
    set(target_layout.CATEGORIES) | set(bounds.CATEGORIES) | set(initialization.CATEGORIES)
)
IDENTITIES = {c: "PROV-%04d" % (i + 1) for i, c in enumerate(_ALL)}


def detect(category):
    """Layer 1: semantic detection record. Unknown categories fail closed."""
    if category not in IDENTITIES:
        raise UnregisteredCategory(category)
    return {"category": category, "phase": _phase(category)}


def identity(detection):
    """Layer 2: depends on the category only, never on profile or reporting."""
    return IDENTITIES[detection["category"]]


def deliver(detection, profile, reporter=None):
    """Layers 3+4. reporter(identity, category) -> str is optional."""
    if profile not in ACTIONS:
        raise ValueError("unknown profile %r" % (profile,))
    ident = identity(detection)
    out = {
        "identity": ident,
        "category": detection["category"],
        "phase": detection["phase"],
        "profile": profile,
        "action": ACTIONS[profile],
        "reported": False,
        "report_status": "NO_REPORTER",
    }
    if reporter is None:
        return out
    if not _REPORTING_AVAILABLE[profile]:
        out["report_status"] = "REPORTING_UNAVAILABLE"
        return out
    try:
        out["report"] = reporter(ident, detection["category"])
        out["reported"] = True
        out["report_status"] = "REPORTED"
    except Exception:
        out["report_status"] = "REPORTER_FAILED"
    return out
