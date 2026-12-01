"""Candidate policies M13/M14/M15 over the shared contract.

All three share one machine; a PolicyProfile selects which mechanisms are
enabled and whether a rule is detected at a STATIC_ANALOG or DYNAMIC_CHECK
point. The STATIC_ANALOG phase is a host simulation of rejection at the
offending operation, not a real static analysis.
"""
from dataclasses import dataclass

from .contract import Capability as C, Category as K, MemoryContract, MemoryFailure, Phase
from .mechanisms import AccessToken, Cell, RcCell, Region, SlotTable, deep_copy

BASE = frozenset({C.VALUE, C.AFFINE, C.REGION, C.SCOPED_ACCESS})


@dataclass(frozen=True)
class PolicyProfile:
    name: str
    caps: frozenset
    access_escape_phase: Phase
    region_escape_phase: Phase
    slot_capacity: int = 2
    rc_limit: int = 4  # small on purpose so the overflow guard is testable


class Machine(MemoryContract):
    def __init__(self, profile):
        self.profile = profile
        self.name = profile.name
        self.cells = {}
        self.regions = {}
        self.region_of = {}
        self.tokens = {}
        self.handles = {}
        self.slots = SlotTable(profile.slot_capacity)
        self.rc = {}  # name -> [RcCell, released]

    # -- helpers ---------------------------------------------------------
    def capabilities(self):
        return sorted(c.value for c in self.profile.caps)

    def _need(self, cap):
        if cap not in self.profile.caps:
            raise MemoryFailure(K.UNSUPPORTED_MECHANISM, Phase.STATIC_ANALOG, cap.value)

    def _bind(self, name):
        if any(name in d for d in (self.cells, self.region_of, self.handles, self.rc, self.tokens)):
            raise MemoryFailure(K.DUPLICATE_NAME, Phase.STATIC_ANALOG, name)

    def _cell(self, name, for_access=False):
        cell = self.cells.get(name)
        if cell is None:
            raise MemoryFailure(K.UNKNOWN_NAME, Phase.STATIC_ANALOG, name)
        if cell.moved:
            raise MemoryFailure(K.USE_AFTER_MOVE, Phase.STATIC_ANALOG, name)
        if cell.borrowed_by is not None and not for_access:
            raise MemoryFailure(K.ALIAS_VIOLATION, Phase.STATIC_ANALOG, name)
        return cell

    # -- value semantics / affine ---------------------------------------
    def alloc(self, name, value):
        self._need(C.VALUE)
        self._bind(name)
        self.cells[name] = Cell(deep_copy(value))

    def copy(self, src, dst):
        self._need(C.VALUE)
        cell = self._cell(src)
        self._bind(dst)
        self.cells[dst] = Cell(deep_copy(cell.value))

    def move(self, src, dst):
        self._need(C.AFFINE)
        cell = self._cell(src)
        self._bind(dst)
        self.cells[dst] = Cell(cell.value)
        cell.value, cell.moved = None, True

    def read(self, name):
        return deep_copy(self._cell(name).value)

    def write(self, name, value):
        self._cell(name).value = deep_copy(value)

    def poke(self, name, index, value):
        self._cell(name).value[index] = deep_copy(value)

    # -- second-class access --------------------------------------------
    def access_begin(self, tok, name):
        self._need(C.SCOPED_ACCESS)
        cell = self._cell(name)
        self._bind(tok)
        token = AccessToken(name)
        cell.borrowed_by = token
        self.tokens[tok] = token

    def _token(self, tok):
        token = self.tokens.get(tok)
        if token is None:
            raise MemoryFailure(K.UNKNOWN_NAME, Phase.STATIC_ANALOG, tok)
        return token

    def access_write(self, tok, value):
        token = self._token(tok)
        if not token.live:
            raise MemoryFailure(K.ACCESS_EXPIRED, Phase.DYNAMIC_CHECK, tok)
        self._cell(token.target, for_access=True).value = deep_copy(value)

    def access_escape(self, tok, dest):
        token = self._token(tok)
        if self.profile.access_escape_phase is Phase.STATIC_ANALOG:
            raise MemoryFailure(K.ACCESS_ESCAPE, Phase.STATIC_ANALOG, tok)
        self._bind(dest)  # dynamic policies let the token be stored; use is checked
        self.tokens[dest] = token

    def access_end(self, tok):
        token = self._token(tok)
        if token.live:
            token.live = False
            self.cells[token.target].borrowed_by = None

    # -- regions ----------------------------------------------------------
    def region_open(self, region):
        self._need(C.REGION)
        if region in self.regions:
            raise MemoryFailure(K.DUPLICATE_NAME, Phase.STATIC_ANALOG, region)
        self.regions[region] = Region(region)

    def _region(self, region):
        r = self.regions.get(region)
        if r is None:
            raise MemoryFailure(K.UNKNOWN_NAME, Phase.STATIC_ANALOG, region)
        return r

    def region_alloc(self, region, name, value):
        r = self._region(region)
        if not r.open:
            raise MemoryFailure(K.USE_AFTER_REGION_RELEASE, Phase.DYNAMIC_CHECK, region)
        self._bind(name)
        r.members.add(name)
        self.region_of[name] = (r, deep_copy(value))

    def _region_val(self, name):
        entry = self.region_of.get(name)
        if entry is None:
            raise MemoryFailure(K.UNKNOWN_NAME, Phase.STATIC_ANALOG, name)
        if not entry[0].open:
            raise MemoryFailure(K.USE_AFTER_REGION_RELEASE, Phase.DYNAMIC_CHECK, name)
        return entry[1]

    def region_read(self, name):
        return deep_copy(self._region_val(name))

    def region_export(self, name, dest):
        value = self._region_val(name)
        self._bind(dest)
        self.cells[dest] = Cell(deep_copy(value))

    def region_escape(self, name, dest):
        self._region_val(name)
        raise MemoryFailure(K.REGION_ESCAPE, self.profile.region_escape_phase, name)

    def region_close(self, region):
        self._region(region).open = False

    # -- generational handles --------------------------------------------
    def handle_new(self, name, value):
        self._need(C.GEN_HANDLE)
        self._bind(name)
        handle = self.slots.acquire(deep_copy(value))
        if handle is None:
            raise MemoryFailure(K.SLOT_EXHAUSTED, Phase.DYNAMIC_CHECK, name)
        self.handles[name] = handle

    def _handle(self, name):
        handle = self.handles.get(name)
        if handle is None:
            raise MemoryFailure(K.UNKNOWN_NAME, Phase.STATIC_ANALOG, name)
        if not self.slots.valid(handle):
            raise MemoryFailure(K.STALE_HANDLE, Phase.DYNAMIC_CHECK, name)
        return handle

    def handle_get(self, name):
        self._need(C.GEN_HANDLE)
        return deep_copy(self.slots.get(self._handle(name)))

    def handle_free(self, name):
        self._need(C.GEN_HANDLE)
        self.slots.release(self._handle(name))

    # -- optional shared immutable ownership ------------------------------
    def shared_new(self, name, value):
        self._need(C.RC)
        self._bind(name)
        self.rc[name] = [RcCell(deep_copy(value)), False]

    def shared_from(self, src, name):
        self._need(C.RC)
        cell = self._cell(src)
        self._bind(name)
        self.rc[name] = [RcCell(cell.value), False]
        cell.value, cell.moved = None, True

    def _rc(self, name):
        entry = self.rc.get(name)
        if entry is None:
            raise MemoryFailure(K.UNKNOWN_NAME, Phase.STATIC_ANALOG, name)
        return entry

    def shared_retain(self, name, alias):
        self._need(C.RC)
        cell, released = self._rc(name)
        if released:
            raise MemoryFailure(K.USE_AFTER_RELEASE, Phase.DYNAMIC_CHECK, name)
        if cell.count >= self.profile.rc_limit:
            raise MemoryFailure(K.RC_OVERFLOW, Phase.DYNAMIC_CHECK, name)
        self._bind(alias)
        cell.count += 1
        self.rc[alias] = [cell, False]

    def shared_release(self, name):
        self._need(C.RC)
        entry = self._rc(name)
        if entry[1]:
            raise MemoryFailure(K.RC_IMBALANCE, Phase.DYNAMIC_CHECK, name)
        entry[1] = True
        entry[0].count -= 1
        if entry[0].count == 0:
            entry[0].value = None

    def shared_read(self, name):
        self._need(C.RC)
        cell, released = self._rc(name)
        if released:
            raise MemoryFailure(K.USE_AFTER_RELEASE, Phase.DYNAMIC_CHECK, name)
        return deep_copy(cell.value)

    def shared_write(self, name, value):
        self._need(C.RC)
        cell, released = self._rc(name)
        if released:
            raise MemoryFailure(K.USE_AFTER_RELEASE, Phase.DYNAMIC_CHECK, name)
        raise MemoryFailure(K.SHARED_MUTATION, Phase.STATIC_ANALOG, name)

    def assert_balanced(self):
        self._need(C.RC)
        live = sorted({id(e[0]) for e in self.rc.values() if e[0].count > 0})
        if live:
            raise MemoryFailure(K.RC_IMBALANCE, Phase.DYNAMIC_CHECK, f"{len(live)} live shared cell(s)")


def _profile(name, extra, access, region):
    return PolicyProfile(name, BASE | frozenset(extra), access, region)


PROFILES = {
    "M13": _profile("M13", (), Phase.STATIC_ANALOG, Phase.STATIC_ANALOG),
    "M14": _profile("M14", (C.GEN_HANDLE,), Phase.DYNAMIC_CHECK, Phase.DYNAMIC_CHECK),
    "M15": _profile("M15", (C.RC,), Phase.DYNAMIC_CHECK, Phase.DYNAMIC_CHECK),
}


def make_policy(model):
    return Machine(PROFILES[model])
