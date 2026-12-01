"""Index validation controls (signed/unsigned) with deterministic categories.

HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION. An LLVM
``inbounds`` GEP is an optimization assumption, not a check; check_index
therefore has no parameter that can assume validity, and every verdict comes
from explicit comparison.
"""
import target_layout as tl

BOUNDS_EMPTY_ARRAY = "BOUNDS_EMPTY_ARRAY"
BOUNDS_INDEX_ARITH_OVERFLOW = "BOUNDS_INDEX_ARITH_OVERFLOW"
BOUNDS_INDEX_EXCEEDS_USIZE = "BOUNDS_INDEX_EXCEEDS_USIZE"
BOUNDS_INDEX_NEGATIVE = "BOUNDS_INDEX_NEGATIVE"
BOUNDS_INDEX_NOT_REPRESENTABLE = "BOUNDS_INDEX_NOT_REPRESENTABLE"
BOUNDS_INDEX_OUT_OF_RANGE = "BOUNDS_INDEX_OUT_OF_RANGE"
BOUNDS_LENGTH_EXCEEDS_USIZE = "BOUNDS_LENGTH_EXCEEDS_USIZE"
BOUNDS_LENGTH_NEGATIVE = "BOUNDS_LENGTH_NEGATIVE"
OK = "OK"

CATEGORIES = (
    BOUNDS_EMPTY_ARRAY,
    BOUNDS_INDEX_ARITH_OVERFLOW,
    BOUNDS_INDEX_EXCEEDS_USIZE,
    BOUNDS_INDEX_NEGATIVE,
    BOUNDS_INDEX_NOT_REPRESENTABLE,
    BOUNDS_INDEX_OUT_OF_RANGE,
    BOUNDS_LENGTH_EXCEEDS_USIZE,
    BOUNDS_LENGTH_NEGATIVE,
)

INDEX_TYPES = {
    "i8": (True, 8), "i16": (True, 16), "i32": (True, 32), "i64": (True, 64),
    "u8": (False, 8), "u16": (False, 16), "u32": (False, 32), "u64": (False, 64),
}


def type_range(index_type):
    signed, bits = INDEX_TYPES[index_type]
    if signed:
        return -(1 << (bits - 1)), (1 << (bits - 1)) - 1
    return 0, (1 << bits) - 1


def checked_index_add(index, delta, index_type):
    """Index arithmetic in the declared type; leaving its range is a failure."""
    lo, hi = type_range(index_type)
    r = index + delta
    if not lo <= r <= hi:
        return {"ok": False, "category": BOUNDS_INDEX_ARITH_OVERFLOW}
    return {"ok": True, "category": OK, "value": r}


def check_index(length, index, index_type, target, elem=None):
    """Return {"ok", "category"[, "offset"]}. Checks run in a fixed order."""
    if length < 0:
        return {"ok": False, "category": BOUNDS_LENGTH_NEGATIVE}
    if length > target.usize_max:
        return {"ok": False, "category": BOUNDS_LENGTH_EXCEEDS_USIZE}
    lo, hi = type_range(index_type)
    if not lo <= index <= hi:
        return {"ok": False, "category": BOUNDS_INDEX_NOT_REPRESENTABLE}
    if index < 0:
        return {"ok": False, "category": BOUNDS_INDEX_NEGATIVE}
    if index > target.usize_max:
        return {"ok": False, "category": BOUNDS_INDEX_EXCEEDS_USIZE}
    if length == 0:
        return {"ok": False, "category": BOUNDS_EMPTY_ARRAY}
    if index >= length:
        return {"ok": False, "category": BOUNDS_INDEX_OUT_OF_RANGE}
    res = {"ok": True, "category": OK}
    if elem is not None:
        try:
            res["offset"] = tl.checked_mul(index, elem.size, target)
        except tl.LayoutError as e:
            return {"ok": False, "category": e.category}
    return res
