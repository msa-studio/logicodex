"""Compatibility matrix rows.

observed_host_status is derived ONLY from the merged R3 F8 corpus
(research/prototypes/falsification_m13_m14_m15, f8_boundaries.py) and its
README. Each observation snapshots one F8 scenario id and its outcome; the
runner re-checks every snapshot against the live F8 corpus. Rows with no F8
scenario are HYPOTHESIS_NOT_TESTED.
Status vocabulary:
  HOST_OBSERVED_COMPATIBLE  every cited scenario was allowed
  HOST_OBSERVED_BLOCKED     every cited scenario was rejected
  HOST_OBSERVED_MIXED       cited scenarios include allowed and rejected outcomes
  HYPOTHESIS_NOT_TESTED     no F8 scenario exercises the row
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""

ALLOWED, REJECTED = "ALLOWED", "REJECTED"
NATIVE = "NOT_NATIVE_LOGICODEX_EXECUTION"
F8_SRC = "research/prototypes/falsification_m13_m14_m15/f8_boundaries.py"
R3_README = "research/prototypes/falsification_m13_m14_m15/README.md"

OBSERVATIONS = {  # F8 scenario id -> (outcome, ALLOWED|REJECTED)
    "F8.stack_to_region.copy": ("COPIED_TO_REGION", ALLOWED),
    "F8.stack_to_region.affine": ("MOVED_TO_REGION", ALLOWED),
    "F8.stack_to_region.full.freestanding": ("FAILED:REGION_FULL", REJECTED),
    "F8.stack_to_region.unbounded.hosted": ("COPIED_TO_REGION", ALLOWED),
    "F8.stack_to_region.unbounded.freestanding": ("FAILED:REGION_FULL", REJECTED),
    "F8.region_to_value.copy": ("COPIED_FROM_REGION", ALLOWED),
    "F8.region_to_value.affine": ("MOVED_FROM_REGION", ALLOWED),
    "F8.region_to_value.region_ref_escape": ("FAILED:REGION_ESCAPE", REJECTED),
    "F8.region_to_value.after_reset": ("FAILED:REGION_RESET_STALE", REJECTED),
    "F8.owned_to_shared.hosted": ("PROMOTED", ALLOWED),
    "F8.owned_to_shared.freestanding": ("FAILED:PROFILE_NO_ALLOCATOR", REJECTED),
    "F8.owned_to_shared.second_promotion": ("FAILED:USE_AFTER_MOVE", REJECTED),
    "F8.shared_to_owned.unique": ("DEMOTED", ALLOWED),
    "F8.shared_to_owned.not_unique": ("FAILED:NOT_UNIQUE", REJECTED),
    "F8.handle_resolve.live": ("RESOLVED_BORROW", ALLOWED),
    "F8.handle_resolve.stale": ("FAILED:STALE_HANDLE", REJECTED),
    "F8.handle_resolve.alias_conflict": ("FAILED:ALIAS_CONFLICT", REJECTED),
    "F8.handle_take.live": ("TAKEN", ALLOWED),
    "F8.handle_take.stale": ("FAILED:STALE_HANDLE", REJECTED),
    "F8.round_trip.single_owner": ("ROUND_TRIP_SINGLE_OWNER_PRESERVED", ALLOWED),
    "F8.round_trip.second_holder": ("ROUND_TRIP_BLOCKED_BY_SECOND_HOLDER", REJECTED),
}

_NT = "No F8 scenario exercises this row; no host observation exists."
_AUTH = ("Prototype-local failure categories and profile labels are not registered failure "
         "identities or defined profiles; any adoption needs semantic_gate/HIR, LayoutEngine and "
         "LLVM-boundary review that this artifact does not provide.")


def _row(rid, contract, mechs, boundary, scenarios, safety, failure, profile, risk, disposition,
         related=(), extra_source=()):
    return {
        "id": rid,
        "semantic_contract": list(contract),
        "mechanisms": list(mechs),
        "boundary": boundary,
        "observed_scenarios": list(scenarios),
        "evidence_source": ([F8_SRC] if scenarios else []) + list(extra_source),
        "safety_condition": safety,
        "failure_condition": failure,
        "profile_restriction": profile,
        "hidden_authority_risk": risk,
        "native_status": NATIVE,
        "disposition": disposition,
        "related_rows": list(related),
    }


S2R = ["F8.stack_to_region.copy", "F8.stack_to_region.affine",
       "F8.stack_to_region.full.freestanding", "F8.stack_to_region.unbounded.hosted",
       "F8.stack_to_region.unbounded.freestanding"]
R2V = ["F8.region_to_value.copy", "F8.region_to_value.affine",
       "F8.region_to_value.region_ref_escape", "F8.region_to_value.after_reset"]
O2S = ["F8.owned_to_shared.hosted", "F8.owned_to_shared.freestanding",
       "F8.owned_to_shared.second_promotion", "F8.shared_to_owned.unique",
       "F8.shared_to_owned.not_unique", "F8.round_trip.single_owner",
       "F8.round_trip.second_holder"]
HRES = ["F8.handle_resolve.live", "F8.handle_resolve.stale", "F8.handle_resolve.alias_conflict"]
HALL = HRES + ["F8.handle_take.live", "F8.handle_take.stale"]

ROWS = [
    _row("CM.M13", ["value_independence", "affine_ownership", "region_lifetime", "scoped_mutable_access"],
         ["static_stack", "region_arena", "affine", "second_class_reference"],
         "whole-model composition (no dynamic mechanism)", [],
         "Not established for the composed model; see boundary rows for tested pairs.",
         "Whole-model composition untested; F8 exercises boundaries only. " + _NT,
         "Region capacity comes from a profile label (see CM.STACK_REGION).",
         _AUTH, "RECORD_ONLY_NEEDS_COMPOSITION_EXPERIMENT",
         related=["CM.STACK_REGION", "CM.REGION_VALUE"],
         extra_source=[R3_README + "#NOT_TESTED"]),
    _row("CM.M14", ["value_independence", "affine_ownership", "region_lifetime", "generational_handles",
                     "failure_identity"],
         ["static_stack", "region_arena", "affine", "generational_handle"],
         "whole-model composition (M13 plus generational handles)", [],
         "Not established for the composed model; see boundary rows for tested pairs.",
         "Whole-model composition untested. " + _NT,
         "Handle width and slot capacity are untested and unprofiled.",
         _AUTH, "RECORD_ONLY_NEEDS_COMPOSITION_EXPERIMENT",
         related=["CM.M13_GR", "CM.M14_RA", "CM.HANDLE_BORROW"],
         extra_source=[R3_README + "#NOT_TESTED"]),
    _row("CM.M15", ["value_independence", "affine_ownership", "region_lifetime",
                     "shared_immutable_ownership", "profile_runtime_dependency"],
         ["static_stack", "region_arena", "affine", "optional_rc"],
         "whole-model composition (M13 plus optional shared immutable ownership)", [],
         "Not established for the composed model; see boundary rows for tested pairs.",
         "Whole-model composition untested. " + _NT,
         "Shared-cell storage comes from a profile label (see CM.OWNED_SHARED).",
         _AUTH, "RECORD_ONLY_NEEDS_COMPOSITION_EXPERIMENT",
         related=["CM.M13_OPTIONAL_RC", "CM.M15_RA", "CM.OWNED_SHARED"],
         extra_source=[R3_README + "#NOT_TESTED"]),
    _row("CM.M13_GR", ["affine_ownership", "scoped_mutable_access", "generational_handles",
                        "failure_identity"],
         ["static_stack", "affine", "second_class_reference", "generational_handle"],
         "M13 stack owner with slot-owned value reached through a generational handle", HALL,
         "Live handle resolves to a lent borrow or moves the value out, which invalidates the handle; "
         "stale handle and outstanding mutable borrow are rejected with distinct categories.",
         "STALE_HANDLE on a freed or reused slot; ALIAS_CONFLICT when a mutable borrow is outstanding.",
         "Slot storage and handle width are not profiled; not exercised.",
         _AUTH, "RECORD_BOUNDARY_RESULTS_ONLY", related=["CM.HANDLE_BORROW"]),
    _row("CM.M13_OPTIONAL_RC", ["affine_ownership", "shared_immutable_ownership",
                                 "profile_runtime_dependency", "failure_identity"],
         ["affine", "optional_rc", "static_stack"],
         "M13 affine owner promoted to shared immutable cell and demoted back", O2S,
         "Promotion consumes the owner; demotion succeeds only at count 1; a second holder blocks the "
         "round trip.",
         "USE_AFTER_MOVE on repeat promotion; NOT_UNIQUE on demotion with a second holder; "
         "PROFILE_NO_ALLOCATOR when the profile gives no shared-cell storage.",
         "Promotion requires profile-provided shared-cell storage (FREESTANDING label rejects it).",
         _AUTH, "RECORD_BOUNDARY_RESULTS_ONLY", related=["CM.OWNED_SHARED"]),
    _row("CM.M14_RA", ["region_lifetime", "generational_handles", "failure_identity"],
         ["region_arena", "generational_handle"],
         "generational handles whose slots live in a region", [],
         "Not established; handle-over-region reset and slot reuse are untested.",
         "Untested. " + _NT,
         "Not profiled.",
         _AUTH, "NEEDS_EXPERIMENT_BEFORE_ANY_CLAIM", related=["CM.M14", "CM.HANDLE_BORROW", "CM.STACK_REGION"]),
    _row("CM.M15_RA", ["region_lifetime", "shared_immutable_ownership", "profile_runtime_dependency"],
         ["region_arena", "optional_rc"],
         "shared immutable cells whose storage is a region", [],
         "Not established; F8 promotion uses profile-provided cell storage, not a region.",
         "Untested. " + _NT,
         "Not profiled.",
         _AUTH, "NEEDS_EXPERIMENT_BEFORE_ANY_CLAIM", related=["CM.M15", "CM.OWNED_SHARED", "CM.STACK_REGION"]),
    _row("CM.STACK_REGION", ["value_independence", "affine_ownership", "region_lifetime",
                              "profile_runtime_dependency", "failure_identity"],
         ["static_stack", "region_arena", "affine"],
         "stack value placed in a region", S2R,
         "Plain data is copied (source stays valid); affine data is moved (source invalid); capacity "
         "must suffice.",
         "REGION_FULL when capacity is below the value size or unbounded under the FREESTANDING label.",
         "Region capacity is profile-provided; FREESTANDING label requires an explicit bound.",
         _AUTH, "RECORD_BOUNDARY_RESULTS_ONLY",
         related=["CM.REGION_VALUE"]),
    _row("CM.REGION_VALUE", ["value_independence", "affine_ownership", "region_lifetime",
                              "failure_identity"],
         ["region_arena", "static_stack", "affine"],
         "region-resident value taken out as an independent value", R2V,
         "Plain data is copied out, affine data is moved out; region-interior references and values "
         "after region reset do not cross.",
         "REGION_ESCAPE for a region_ref value; REGION_RESET_STALE after reset.",
         "None observed.",
         _AUTH, "RECORD_BOUNDARY_RESULTS_ONLY", related=["CM.STACK_REGION"]),
    _row("CM.OWNED_SHARED", ["affine_ownership", "shared_immutable_ownership",
                              "profile_runtime_dependency", "failure_identity"],
         ["affine", "optional_rc"],
         "owned value promoted to shared and demoted back", O2S,
         "Promote consumes the owner; demote requires a unique count; a second holder blocks the round trip.",
         "USE_AFTER_MOVE, NOT_UNIQUE, PROFILE_NO_ALLOCATOR.",
         "Shared-cell storage is profile-provided; FREESTANDING label rejects promotion.",
         _AUTH, "RECORD_BOUNDARY_RESULTS_ONLY", related=["CM.M13_OPTIONAL_RC"]),
    _row("CM.HANDLE_BORROW", ["scoped_mutable_access", "generational_handles", "failure_identity"],
         ["generational_handle", "second_class_reference"],
         "generational handle resolved into a scoped borrow", HRES,
         "A live handle yields a scoped borrow; staleness and an outstanding mutable borrow are "
         "rejected before the borrow is created.",
         "STALE_HANDLE; ALIAS_CONFLICT.",
         "None observed.",
         _AUTH, "RECORD_BOUNDARY_RESULTS_ONLY", related=["CM.M13_GR"]),
    _row("CM.POOL_HANDLE", ["generational_handles", "profile_runtime_dependency"],
         ["pool_fixed_capacity", "generational_handle"],
         "fixed-capacity pool backing handle slots", [],
         "Not established; slot exhaustion behavior is outside the F8 corpus.",
         "Untested. " + _NT,
         "Capacity source untested.",
         _AUTH, "NEEDS_EXPERIMENT_BEFORE_ANY_CLAIM", related=["CM.M14_RA"],
         extra_source=[R3_README + "#NOT_TESTED"]),
]


def derive_status(scenarios):
    """Derive observed_host_status from the cited F8 snapshots."""
    if not scenarios:
        return "HYPOTHESIS_NOT_TESTED"
    kinds = {OBSERVATIONS[s][1] for s in scenarios}
    if kinds == {ALLOWED}:
        return "HOST_OBSERVED_COMPATIBLE"
    if kinds == {REJECTED}:
        return "HOST_OBSERVED_BLOCKED"
    return "HOST_OBSERVED_MIXED"
