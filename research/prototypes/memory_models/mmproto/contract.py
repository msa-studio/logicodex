"""Semantic contract: operations, capabilities, and failure categories.

This module has no storage or dynamic-check logic. Failure categories are
prototype-local labels, not registered diagnostic identities (OD-RFP-1).
"""
from abc import ABC, abstractmethod
from enum import Enum


class Capability(str, Enum):
    VALUE = "VALUE"                    # MVS: copy independence
    AFFINE = "AFFINE"                  # move / use-after-move
    REGION = "REGION"                  # RA
    SCOPED_ACCESS = "SCOPED_ACCESS"    # second-class non-escaping access
    GEN_HANDLE = "GEN_HANDLE"          # generational handles
    RC = "RC"                          # optional shared immutable ownership


class Category(str, Enum):
    USE_AFTER_MOVE = "USE_AFTER_MOVE"
    ALIAS_VIOLATION = "ALIAS_VIOLATION"
    ACCESS_ESCAPE = "ACCESS_ESCAPE"
    ACCESS_EXPIRED = "ACCESS_EXPIRED"
    REGION_ESCAPE = "REGION_ESCAPE"
    USE_AFTER_REGION_RELEASE = "USE_AFTER_REGION_RELEASE"
    STALE_HANDLE = "STALE_HANDLE"
    SLOT_EXHAUSTED = "SLOT_EXHAUSTED"
    SHARED_MUTATION = "SHARED_MUTATION"
    RC_OVERFLOW = "RC_OVERFLOW"
    RC_IMBALANCE = "RC_IMBALANCE"
    USE_AFTER_RELEASE = "USE_AFTER_RELEASE"
    UNKNOWN_NAME = "UNKNOWN_NAME"
    DUPLICATE_NAME = "DUPLICATE_NAME"
    UNSUPPORTED_MECHANISM = "UNSUPPORTED_MECHANISM"


class Phase(str, Enum):
    """Where the host simulation detects a failure (an analog, not a claim)."""
    STATIC_ANALOG = "STATIC_ANALOG"
    DYNAMIC_CHECK = "DYNAMIC_CHECK"


class MemoryFailure(Exception):
    def __init__(self, category, phase, detail=""):
        super().__init__(f"{category.value}: {detail}")
        self.category = category
        self.phase = phase
        self.detail = detail


class MemoryContract(ABC):
    """Operations every candidate policy must answer identically in shape."""

    name = "?"

    @abstractmethod
    def capabilities(self): ...

    # value semantics / affine
    @abstractmethod
    def alloc(self, name, value): ...
    @abstractmethod
    def copy(self, src, dst): ...
    @abstractmethod
    def move(self, src, dst): ...
    @abstractmethod
    def read(self, name): ...
    @abstractmethod
    def write(self, name, value): ...
    @abstractmethod
    def poke(self, name, index, value): ...

    # second-class access
    @abstractmethod
    def access_begin(self, tok, name): ...
    @abstractmethod
    def access_write(self, tok, value): ...
    @abstractmethod
    def access_escape(self, tok, dest): ...
    @abstractmethod
    def access_end(self, tok): ...

    # regions
    @abstractmethod
    def region_open(self, region): ...
    @abstractmethod
    def region_alloc(self, region, name, value): ...
    @abstractmethod
    def region_read(self, name): ...
    @abstractmethod
    def region_export(self, name, dest): ...
    @abstractmethod
    def region_escape(self, name, dest): ...
    @abstractmethod
    def region_close(self, region): ...

    # generational handles
    @abstractmethod
    def handle_new(self, name, value): ...
    @abstractmethod
    def handle_get(self, name): ...
    @abstractmethod
    def handle_free(self, name): ...

    # optional shared immutable ownership
    @abstractmethod
    def shared_new(self, name, value): ...
    @abstractmethod
    def shared_from(self, src, name): ...
    @abstractmethod
    def shared_retain(self, name, alias): ...
    @abstractmethod
    def shared_release(self, name): ...
    @abstractmethod
    def shared_read(self, name): ...
    @abstractmethod
    def shared_write(self, name, value): ...
    @abstractmethod
    def assert_balanced(self): ...
