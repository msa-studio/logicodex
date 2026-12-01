"""Common control scenarios shared by every target/profile.

Each Scenario runs identically on every entry of its `targets` (None means
target independent) and carries literal expected results. Expectations encode
intended behavior of this synthetic harness only.
HOST_REFERENCE_EXPERIMENT / TARGET_LAYOUT_TEST / NOT_NATIVE_LOGICODEX_EXECUTION.
"""
import inspect

import bounds as bd
import failure as fl
import initialization as ini
import target_layout as tl

ILP32, LP64, WASM32 = (t.name for t in tl.TARGETS)
_BY_NAME = {t.name: t for t in tl.TARGETS}


class Scenario:
    def __init__(self, sid, domain, criteria, fn, expected, targets=None):
        self.id = sid
        self.domain = domain
        self.criteria = tuple(criteria)
        self.fn = fn
        self.expected = expected  # dict, or {target_name: dict}
        self.targets = targets

    def expected_for(self, target_name):
        if self.targets is None:
            return self.expected
        return self.expected[target_name]

    def evidence_class(self):
        return tl.EVIDENCE_CLASS if self.domain == "layout" else "HOST_REFERENCE_EXPERIMENT"


def _same(value):
    return {n: value for n in (ILP32, LP64, WASM32)}


def _layout_try(fn):
    try:
        return fn()
    except tl.LayoutError as e:
        return {"ok": False, "category": e.category}


# ---- layout -----------------------------------------------------------------

def _l_pointer(t):
    return {"ptr_size": t.scalar("ptr").size, "usize_size": t.scalar("usize").size,
            "i64_align": t.scalar("i64").align}


def _struct(fields):
    def run(t):
        def go():
            lay, offs = tl.struct_layout([(n, t.scalar(k) if isinstance(k, str) else k)
                                          for n, k in fields(t)], t)
            return {"ok": True, "size": lay.size, "align": lay.align,
                    "offsets": [offs[n] for n, _ in fields(t)]}
        return _layout_try(go)
    return run


def _array(kind, count):
    def run(t):
        def go():
            lay = tl.array_layout(t.scalar(kind), count, t)
            return {"ok": True, "size": lay.size, "align": lay.align}
        return _layout_try(go)
    return run


def _l_align_overflow(t):
    return _layout_try(lambda: {"ok": True, "v": tl.align_to(t.usize_max, 8, t)})


def _l_big_struct(t):
    return _struct(lambda t: [("a", tl.array_layout(t.scalar("u8"), 1 << 30, t)),
                              ("b", tl.array_layout(t.scalar("u8"), 1 << 30, t))])(t)


def _l_unknown(t):
    return _layout_try(lambda: {"ok": True, "v": t.scalar("f128").size})


LAYOUT = [
    Scenario("layout.target_propagation", "layout", ["DS-4", "HG-4", "F-LO-001"], _l_pointer,
             {ILP32: {"ptr_size": 4, "usize_size": 4, "i64_align": 4},
              LP64: {"ptr_size": 8, "usize_size": 8, "i64_align": 8},
              WASM32: {"ptr_size": 4, "usize_size": 4, "i64_align": 8}}, targets=True),
    Scenario("layout.struct_u8_u32_u8", "layout", ["DS-4", "HG-4"],
             _struct(lambda t: [("a", "u8"), ("b", "u32"), ("c", "u8")]),
             _same({"ok": True, "size": 12, "align": 4, "offsets": [0, 4, 8]}), targets=True),
    Scenario("layout.struct_u8_i64_u8", "layout", ["DS-4", "HG-4", "F-LO-001"],
             _struct(lambda t: [("a", "u8"), ("b", "i64"), ("c", "u8")]),
             {ILP32: {"ok": True, "size": 16, "align": 4, "offsets": [0, 4, 12]},
              LP64: {"ok": True, "size": 24, "align": 8, "offsets": [0, 8, 16]},
              WASM32: {"ok": True, "size": 24, "align": 8, "offsets": [0, 8, 16]}}, targets=True),
    Scenario("layout.struct_u8_ptr", "layout", ["DS-4", "HG-4"],
             _struct(lambda t: [("a", "u8"), ("p", "ptr")]),
             {ILP32: {"ok": True, "size": 8, "align": 4, "offsets": [0, 4]},
              LP64: {"ok": True, "size": 16, "align": 8, "offsets": [0, 8]},
              WASM32: {"ok": True, "size": 8, "align": 4, "offsets": [0, 4]}}, targets=True),
    Scenario("layout.array_i32_x10", "layout", ["DS-4", "HG-4"], _array("i32", 10),
             _same({"ok": True, "size": 40, "align": 4}), targets=True),
    Scenario("layout.array_count_2p32_i32", "layout", ["DS-4", "HG-4", "F-LO-002"],
             _array("i32", 1 << 32),
             {ILP32: {"ok": False, "category": tl.LAYOUT_USIZE_OVERFLOW},
              LP64: {"ok": True, "size": 1 << 34, "align": 4},
              WASM32: {"ok": False, "category": tl.LAYOUT_USIZE_OVERFLOW}}, targets=True),
    Scenario("layout.array_count_2p31_u8", "layout", ["DS-4", "HG-4", "F-LO-002"],
             _array("u8", 1 << 31),
             {ILP32: {"ok": False, "category": tl.LAYOUT_OBJECT_TOO_LARGE},
              LP64: {"ok": True, "size": 1 << 31, "align": 1},
              WASM32: {"ok": False, "category": tl.LAYOUT_OBJECT_TOO_LARGE}}, targets=True),
    Scenario("layout.array_count_2p62_i64", "layout", ["DS-4", "HG-4", "F-LO-002"],
             _array("i64", 1 << 62),
             _same({"ok": False, "category": tl.LAYOUT_USIZE_OVERFLOW}), targets=True),
    Scenario("layout.align_to_usize_max", "layout", ["DS-4", "HG-4", "F-LO-002"],
             _l_align_overflow, _same({"ok": False, "category": tl.LAYOUT_USIZE_OVERFLOW}),
             targets=True),
    Scenario("layout.align_not_power_of_two", "layout", ["DS-4", "HG-4"],
             lambda t: _layout_try(lambda: {"ok": True, "v": tl.align_to(5, 3, t)}),
             _same({"ok": False, "category": tl.LAYOUT_BAD_ALIGNMENT}), targets=True),
    Scenario("layout.negative_count", "layout", ["DS-4", "HG-4"], _array("u8", -1),
             _same({"ok": False, "category": tl.LAYOUT_NEGATIVE_INPUT}), targets=True),
    Scenario("layout.unknown_scalar", "layout", ["DS-4", "HG-4"], _l_unknown,
             _same({"ok": False, "category": tl.LAYOUT_UNKNOWN_TYPE}), targets=True),
    Scenario("layout.struct_total_2p31", "layout", ["DS-4", "HG-4", "F-LO-002"], _l_big_struct,
             {ILP32: {"ok": False, "category": tl.LAYOUT_OBJECT_TOO_LARGE},
              LP64: {"ok": True, "size": 1 << 31, "align": 1, "offsets": [0, 1 << 30]},
              WASM32: {"ok": False, "category": tl.LAYOUT_OBJECT_TOO_LARGE}}, targets=True),
]


# ---- bounds -----------------------------------------------------------------

def _b(length, index, itype, elem=None):
    def run(t):
        e = t.scalar(elem) if elem else None
        return bd.check_index(length, index, itype, t, e)
    return run


def _b_no_assume(t):
    params = sorted(inspect.signature(bd.check_index).parameters)
    leaks = [p for p in params if "assume" in p or "inbounds" in p]
    return {"rejected": not bd.check_index(4, 4, "u32", t)["ok"], "assume_params": leaks}


def _b_arith(index, delta, itype):
    return lambda t: bd.checked_index_add(index, delta, itype)


def _bc(category, **extra):
    d = {"ok": False, "category": category}
    d.update(extra)
    return d


I32_MAX = (1 << 31) - 1

BOUNDS = [
    Scenario("bounds.zero_length_idx0", "bounds", ["HG-3", "HG-6", "F-ARR-001"],
             _b(0, 0, "u32"), _same(_bc(bd.BOUNDS_EMPTY_ARRAY)), targets=True),
    Scenario("bounds.first_valid", "bounds", ["HG-3", "F-ARR-001"], _b(4, 0, "u32", "u32"),
             _same({"ok": True, "category": "OK", "offset": 0}), targets=True),
    Scenario("bounds.last_valid", "bounds", ["HG-3", "F-ARR-001"], _b(4, 3, "i32", "u32"),
             _same({"ok": True, "category": "OK", "offset": 12}), targets=True),
    Scenario("bounds.first_invalid", "bounds", ["HG-3", "HG-6", "F-ARR-001"], _b(4, 4, "u32"),
             _same(_bc(bd.BOUNDS_INDEX_OUT_OF_RANGE)), targets=True),
    Scenario("bounds.negative_i32", "bounds", ["HG-3", "HG-6", "F-ARR-001"], _b(4, -1, "i32"),
             _same(_bc(bd.BOUNDS_INDEX_NEGATIVE)), targets=True),
    Scenario("bounds.negative_i64_min", "bounds", ["HG-3", "HG-6"], _b(4, -(1 << 63), "i64"),
             _same(_bc(bd.BOUNDS_INDEX_NEGATIVE)), targets=True),
    Scenario("bounds.large_u32_max", "bounds", ["HG-3", "HG-6"], _b(4, (1 << 32) - 1, "u32"),
             _same(_bc(bd.BOUNDS_INDEX_OUT_OF_RANGE)), targets=True),
    Scenario("bounds.large_u64_max", "bounds", ["HG-3", "HG-6"], _b(4, (1 << 64) - 1, "u64"),
             {ILP32: _bc(bd.BOUNDS_INDEX_EXCEEDS_USIZE),
              LP64: _bc(bd.BOUNDS_INDEX_OUT_OF_RANGE),
              WASM32: _bc(bd.BOUNDS_INDEX_EXCEEDS_USIZE)}, targets=True),
    Scenario("bounds.i32_not_representable", "bounds", ["HG-6", "F-REP-001"],
             _b(4, 1 << 31, "i32"), _same(_bc(bd.BOUNDS_INDEX_NOT_REPRESENTABLE)), targets=True),
    Scenario("bounds.arith_i32_max_plus_1", "bounds", ["HG-6", "F-LO-002"],
             _b_arith(I32_MAX, 1, "i32"), _same(_bc(bd.BOUNDS_INDEX_ARITH_OVERFLOW)), targets=True),
    Scenario("bounds.arith_u32_zero_minus_1", "bounds", ["HG-6", "F-LO-002"],
             _b_arith(0, -1, "u32"), _same(_bc(bd.BOUNDS_INDEX_ARITH_OVERFLOW)), targets=True),
    Scenario("bounds.arith_i32_max_minus_1_plus_1", "bounds", ["HG-6"],
             _b_arith(I32_MAX - 1, 1, "i32"),
             _same({"ok": True, "category": "OK", "value": I32_MAX}), targets=True),
    Scenario("bounds.length_2p32", "bounds", ["HG-3", "HG-6"], _b(1 << 32, 0, "u32"),
             {ILP32: _bc(bd.BOUNDS_LENGTH_EXCEEDS_USIZE),
              LP64: {"ok": True, "category": "OK"},
              WASM32: _bc(bd.BOUNDS_LENGTH_EXCEEDS_USIZE)}, targets=True),
    Scenario("bounds.length_negative", "bounds", ["HG-6"], _b(-1, 0, "u32"),
             _same(_bc(bd.BOUNDS_LENGTH_NEGATIVE)), targets=True),
    Scenario("bounds.offset_overflow_2p30_x4", "bounds", ["HG-4", "F-LO-002"],
             _b(1 << 31, 1 << 30, "u32", "u32"),
             {ILP32: _bc(tl.LAYOUT_USIZE_OVERFLOW),
              LP64: {"ok": True, "category": "OK", "offset": 1 << 32},
              WASM32: _bc(tl.LAYOUT_USIZE_OVERFLOW)}, targets=True),
    Scenario("bounds.inbounds_is_not_a_check", "bounds", ["HG-3", "F-ARR-001"], _b_no_assume,
             _same({"rejected": True, "assume_params": []}), targets=True),
]


# ---- initialization ---------------------------------------------------------

def _init(program):
    return lambda t: {"diagnostics": ini.analyze(program)}


def _ie(*diags):
    return {"diagnostics": list(diags)}


D, A, R, M_, IF, LOOP = ini.decl, ini.assign, ini.read, ini.move, ini.if_, ini.loop

INIT = [
    Scenario("init.read_uninitialized", "initialization", ["HG-3", "HG-6"],
             _init([D("x"), R("x")]), _ie("1 INIT_USE_UNINITIALIZED x")),
    Scenario("init.assign_then_read", "initialization", ["HG-3"],
             _init([D("x"), A("x"), R("x")]), _ie()),
    Scenario("init.branch_both_assign", "initialization", ["HG-3"],
             _init([D("x"), IF([A("x")], [A("x")]), R("x")]), _ie()),
    Scenario("init.branch_one_assign", "initialization", ["HG-3", "HG-6"],
             _init([D("x"), IF([A("x")]), R("x")]), _ie("2 INIT_USE_MAYBE_UNINITIALIZED x")),
    Scenario("init.partial_aggregate_whole_read", "initialization", ["HG-3", "HG-6"],
             _init([D("p", "x", "y"), A("p", "x"), R("p")]),
             _ie("2 INIT_USE_PARTIAL_INITIALIZED p")),
    Scenario("init.partial_aggregate_field_reads", "initialization", ["HG-3", "HG-6"],
             _init([D("p", "x", "y"), A("p", "x"), R("p", "x"), R("p", "y")]),
             _ie("3 INIT_USE_UNINITIALIZED p.y")),
    Scenario("init.aggregate_fully_assigned", "initialization", ["HG-3"],
             _init([D("p", "x", "y"), A("p", "x"), A("p", "y"), R("p")]), _ie()),
    Scenario("init.aggregate_whole_assign", "initialization", ["HG-3"],
             _init([D("p", "x", "y"), A("p"), R("p")]), _ie()),
    Scenario("init.use_after_move", "initialization", ["HG-3", "HG-6"],
             _init([D("x"), A("x"), M_("x"), R("x")]), _ie("3 INIT_USE_AFTER_MOVE x")),
    Scenario("init.move_in_one_branch", "initialization", ["HG-3", "HG-6"],
             _init([D("x"), A("x"), IF([M_("x")]), R("x")]),
             _ie("3 INIT_USE_MAYBE_MOVED x")),
    Scenario("init.reassign_after_move", "initialization", ["HG-3"],
             _init([D("x"), A("x"), M_("x"), A("x"), R("x")]), _ie()),
    Scenario("init.move_uninitialized", "initialization", ["HG-3", "HG-6"],
             _init([D("x"), M_("x")]), _ie("1 INIT_USE_UNINITIALIZED x")),
    Scenario("init.move_moves_all_fields", "initialization", ["HG-3"],
             _init([D("p", "x", "y"), A("p"), M_("p"), R("p", "x")]),
             _ie("3 INIT_USE_AFTER_MOVE p.x")),
    Scenario("init.loop_assign_zero_iterations", "initialization", ["HG-3", "HG-6"],
             _init([D("x"), LOOP([A("x")]), R("x")]),
             _ie("2 INIT_USE_MAYBE_UNINITIALIZED x")),
    Scenario("init.loop_read_only", "initialization", ["HG-3"],
             _init([D("x"), A("x"), LOOP([R("x")]), R("x")]), _ie()),
    Scenario("init.loop_move_second_iteration", "initialization", ["HG-3", "HG-6"],
             _init([D("x"), A("x"), LOOP([R("x"), M_("x")])]),
             _ie("2.b.0 INIT_USE_MAYBE_MOVED x", "2.b.1 INIT_USE_MAYBE_MOVED x")),
    Scenario("init.loop_move_then_reassign", "initialization", ["HG-3"],
             _init([D("x"), A("x"), LOOP([R("x"), M_("x"), A("x")]), R("x")]), _ie()),
    Scenario("init.undeclared_variable", "initialization", ["HG-6"],
             _init([R("ghost")]), _ie("0 INIT_UNDECLARED_VARIABLE ghost")),
    Scenario("init.branch_local_decl_dropped", "initialization", ["HG-3"],
             _init([IF([D("y"), A("y")]), R("y")]), _ie("1 INIT_UNDECLARED_VARIABLE y")),
]


# ---- failure layers ---------------------------------------------------------

def _f_identity(t):
    cats = ("BOUNDS_INDEX_OUT_OF_RANGE", "INIT_USE_AFTER_MOVE", "LAYOUT_USIZE_OVERFLOW")
    out = {}
    for c in cats:
        det = fl.detect(c)
        rows = [fl.deliver(det, p) for p in fl.PROFILES]
        out[c] = {"phase": det["phase"],
                  "identities": sorted({r["identity"] for r in rows}),
                  "actions": {r["profile"]: r["action"] for r in rows}}
    return out


def _f_reporting(t):
    det = fl.detect("BOUNDS_INDEX_NEGATIVE")

    def good(ident, cat):
        return "%s %s" % (ident, cat)

    def bad(ident, cat):
        raise RuntimeError("sink down")

    out = {}
    for label, rep in (("none", None), ("good", good), ("bad", bad)):
        out[label] = {p: [fl.deliver(det, p, rep)[k] for k in ("action", "report_status")]
                      for p in fl.PROFILES}
    ids = {fl.deliver(det, p, r)["identity"] for p in fl.PROFILES for r in (None, good, bad)}
    out["identity_count"] = len(ids)
    return out


def _f_unregistered(t):
    try:
        fl.detect("NOT_A_CATEGORY")
    except fl.UnregisteredCategory:
        return {"ok": False, "category": "FAILURE_UNREGISTERED_CATEGORY"}
    return {"ok": True}


def _f_registry(t):
    import collections
    mine = (set(tl.CATEGORIES) | set(bd.CATEGORIES) | set(ini.CATEGORIES))
    ids = collections.Counter(fl.IDENTITIES.values())
    return {"missing": sorted(mine - set(fl.IDENTITIES)),
            "duplicate_ids": sorted(i for i, n in ids.items() if n > 1),
            "status": fl.STATUS}


FAILURE = [
    Scenario("failure.identity_stable_across_profiles", "failure", ["DS-6", "HG-6", "OD-RFP-1"],
             _f_identity,
             {"BOUNDS_INDEX_OUT_OF_RANGE": {"phase": "RUN_TIME", "identities": ["PROV-0006"],
                                            "actions": {"freestanding": "TRAP", "hosted": "ABORT",
                                                        "managed": "RAISE"}},
              "INIT_USE_AFTER_MOVE": {"phase": "COMPILE_TIME", "identities": ["PROV-0010"],
                                      "actions": {"freestanding": "TRAP", "hosted": "ABORT",
                                                  "managed": "RAISE"}},
              "LAYOUT_USIZE_OVERFLOW": {"phase": "COMPILE_TIME", "identities": ["PROV-0020"],
                                        "actions": {"freestanding": "TRAP", "hosted": "ABORT",
                                                    "managed": "RAISE"}}}),
    Scenario("failure.reporting_is_optional", "failure", ["DS-6", "HG-6", "OD-RFP-1"],
             _f_reporting,
             {"none": {p: [a, "NO_REPORTER"] for p, a in
                       (("freestanding", "TRAP"), ("hosted", "ABORT"), ("managed", "RAISE"))},
              "good": {"freestanding": ["TRAP", "REPORTING_UNAVAILABLE"],
                       "hosted": ["ABORT", "REPORTED"], "managed": ["RAISE", "REPORTED"]},
              "bad": {"freestanding": ["TRAP", "REPORTING_UNAVAILABLE"],
                      "hosted": ["ABORT", "REPORTER_FAILED"],
                      "managed": ["RAISE", "REPORTER_FAILED"]},
              "identity_count": 1}),
    Scenario("failure.unregistered_category_fails_closed", "failure", ["HG-6"],
             _f_unregistered, {"ok": False, "category": "FAILURE_UNREGISTERED_CATEGORY"}),
    Scenario("failure.registry_covers_all_categories", "failure", ["DS-6", "HG-6"],
             _f_registry, {"missing": [], "duplicate_ids": [],
                           "status": "PROVISIONAL_HYPOTHESIS_OD-RFP-1_UNRESOLVED"}),
]

SCENARIOS = LAYOUT + BOUNDS + INIT + FAILURE


def targets_for(sc):
    return tl.TARGETS if sc.targets else (None,)
