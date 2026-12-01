"""Synthetic target layout descriptors with checked size/alignment arithmetic.

Evidence class: TARGET_LAYOUT_TEST. The descriptors below are hand-written
synthetic tables. They are NOT actual compiler/target qualification, NOT
LLVM DataLayout, and NOT LayoutEngine output. NOT_NATIVE_LOGICODEX_EXECUTION.
Overflow never saturates or wraps; it raises LayoutError with a category.
"""

LAYOUT_BAD_ALIGNMENT = "LAYOUT_BAD_ALIGNMENT"
LAYOUT_NEGATIVE_INPUT = "LAYOUT_NEGATIVE_INPUT"
LAYOUT_OBJECT_TOO_LARGE = "LAYOUT_OBJECT_TOO_LARGE"
LAYOUT_UNKNOWN_TYPE = "LAYOUT_UNKNOWN_TYPE"
LAYOUT_USIZE_OVERFLOW = "LAYOUT_USIZE_OVERFLOW"

CATEGORIES = (
    LAYOUT_BAD_ALIGNMENT,
    LAYOUT_NEGATIVE_INPUT,
    LAYOUT_OBJECT_TOO_LARGE,
    LAYOUT_UNKNOWN_TYPE,
    LAYOUT_USIZE_OVERFLOW,
)

EVIDENCE_CLASS = "TARGET_LAYOUT_TEST"


class LayoutError(Exception):
    def __init__(self, category, detail=""):
        super().__init__("%s: %s" % (category, detail))
        self.category = category
        self.detail = detail


class Layout:
    """Size and alignment in bytes."""

    __slots__ = ("size", "align")

    def __init__(self, size, align):
        self.size = size
        self.align = align

    def __eq__(self, other):
        return isinstance(other, Layout) and (self.size, self.align) == (other.size, other.align)

    def __repr__(self):
        return "Layout(size=%d, align=%d)" % (self.size, self.align)


class Target:
    """Synthetic target. max_object_size is a synthetic isize-like cap."""

    def __init__(self, name, pointer_bits, i64_align):
        self.name = name
        self.pointer_bits = pointer_bits
        self.usize_max = (1 << pointer_bits) - 1
        self.max_object_size = (1 << (pointer_bits - 1)) - 1
        p = pointer_bits // 8
        self._scalars = {
            "bool": Layout(1, 1),
            "i8": Layout(1, 1), "u8": Layout(1, 1),
            "i16": Layout(2, 2), "u16": Layout(2, 2),
            "i32": Layout(4, 4), "u32": Layout(4, 4),
            "i64": Layout(8, i64_align), "u64": Layout(8, i64_align),
            "usize": Layout(p, p), "isize": Layout(p, p), "ptr": Layout(p, p),
        }

    def scalar(self, kind):
        try:
            return self._scalars[kind]
        except KeyError:
            raise LayoutError(LAYOUT_UNKNOWN_TYPE, kind) from None


# Labels are synthetic; "ilp32" has 4-byte i64 alignment (i386-like) and
# "wasm32" has 8-byte i64 alignment, so the two 32-bit targets differ.
TARGETS = (
    Target("synthetic-ilp32", 32, 4),
    Target("synthetic-lp64", 64, 8),
    Target("synthetic-wasm32", 32, 8),
)


def _nonneg(*values):
    for v in values:
        if v < 0:
            raise LayoutError(LAYOUT_NEGATIVE_INPUT, str(v))


def checked_add(a, b, target):
    _nonneg(a, b)
    r = a + b
    if r > target.usize_max:
        raise LayoutError(LAYOUT_USIZE_OVERFLOW, "%d+%d" % (a, b))
    return r


def checked_mul(a, b, target):
    _nonneg(a, b)
    r = a * b
    if r > target.usize_max:
        raise LayoutError(LAYOUT_USIZE_OVERFLOW, "%d*%d" % (a, b))
    return r


def check_object_size(size, target):
    if size > target.max_object_size:
        raise LayoutError(LAYOUT_OBJECT_TOO_LARGE, str(size))
    return size


def align_to(offset, align, target):
    _nonneg(offset, align)
    if align == 0 or align & (align - 1):
        raise LayoutError(LAYOUT_BAD_ALIGNMENT, str(align))
    padded = checked_add(offset, align - 1, target)
    return padded & ~(align - 1)


def array_layout(elem, count, target):
    _nonneg(count)
    size = check_object_size(checked_mul(elem.size, count, target), target)
    return Layout(size, elem.align)


def struct_layout(fields, target):
    """fields: list of (name, Layout). Returns (Layout, {name: offset})."""
    offset = 0
    align = 1
    offsets = {}
    for name, lay in fields:
        offset = align_to(offset, lay.align, target)
        offsets[name] = offset
        offset = checked_add(offset, lay.size, target)
        align = max(align, lay.align)
    size = check_object_size(align_to(offset, align, target), target)
    return Layout(size, align), offsets
