"""Common semantic dimensions and mechanisms for the R4 compatibility matrix.

Dimensions are semantic contracts; mechanisms are separate implementation
families. `serves` links are DEFINITIONAL (a design statement of what a
mechanism is meant to address), not evidence.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""

DIMENSIONS = {
    "value_independence": "Assigning or passing a value yields an independent value; no observable aliasing.",
    "affine_ownership": "A move-only value has exactly one owner; use after move is rejected.",
    "scoped_mutable_access": "Mutable access is exclusive and cannot escape its scope.",
    "region_lifetime": "Region-resident data is valid only until the region ends or resets.",
    "shared_immutable_ownership": "Optional: several holders own one immutable value; no mutation while shared.",
    "generational_handles": "A handle detects use after its target slot was freed or reused.",
    "failure_identity": "Each rejected operation yields a deterministic, distinguishable failure category.",
    "profile_runtime_dependency": "Whether storage or capacity the mechanism needs comes from a profile or runtime.",
}

MECHANISMS = {
    "static_stack": {"description": "Static or stack placement of values", "serves": ["value_independence", "affine_ownership"]},
    "region_arena": {"description": "Region/arena allocation with bulk lifetime end", "serves": ["region_lifetime", "profile_runtime_dependency"]},
    "affine": {"description": "Move-only ownership discipline", "serves": ["affine_ownership", "value_independence"]},
    "second_class_reference": {"description": "References that cannot be stored or returned", "serves": ["scoped_mutable_access"]},
    "generational_handle": {"description": "Slot index plus generation checked at resolve", "serves": ["generational_handles", "failure_identity"]},
    "optional_rc": {"description": "Optional reference counting of immutable shared cells", "serves": ["shared_immutable_ownership", "profile_runtime_dependency"]},
    "pool_fixed_capacity": {"description": "Fixed-capacity pool or slot table", "serves": ["profile_runtime_dependency", "generational_handles"]},
}
