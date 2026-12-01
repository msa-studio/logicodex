"""Storage and dynamic mechanisms. No policy decisions live here."""
import copy
from dataclasses import dataclass, field


@dataclass
class Cell:
    """Value ownership: one owner name per cell; moved-from cells are dead."""
    value: object
    moved: bool = False
    borrowed_by: object = None  # token currently holding exclusive access


@dataclass
class AccessToken:
    target: str
    live: bool = True


@dataclass
class Region:
    name: str
    open: bool = True
    members: set = field(default_factory=set)


class SlotTable:
    """Fixed-capacity slots; generation bumps on free; LIFO reuse (deterministic)."""

    def __init__(self, capacity):
        self.values = [None] * capacity
        self.gens = [0] * capacity
        self.used = [False] * capacity
        self.free = list(range(capacity - 1, -1, -1))

    def acquire(self, value):
        if not self.free:
            return None
        i = self.free.pop()
        self.values[i], self.used[i] = value, True
        return (i, self.gens[i])

    def valid(self, handle):
        i, g = handle
        return self.used[i] and self.gens[i] == g

    def get(self, handle):
        return self.values[handle[0]]

    def release(self, handle):
        i = handle[0]
        self.values[i], self.used[i] = None, False
        self.gens[i] += 1
        self.free.append(i)


@dataclass
class RcCell:
    value: object
    count: int = 1


def deep_copy(value):
    return copy.deepcopy(value)
