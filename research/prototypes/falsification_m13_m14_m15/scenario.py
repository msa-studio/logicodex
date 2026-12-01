"""Shared scenario record for the R3 falsification harness.

Expectations are literal and encode intended behavior of this host model only.
HOST_REFERENCE_EXPERIMENT / NOT_NATIVE_LOGICODEX_EXECUTION.
"""

EVIDENCE_CLASSES = ["HOST_REFERENCE_EXPERIMENT", "NOT_NATIVE_LOGICODEX_EXECUTION"]


class Scenario:
    def __init__(self, sid, experiment, criteria, fn, expected):
        self.id = sid
        self.experiment = experiment
        self.criteria = tuple(criteria)
        self.fn = fn  # () -> dict containing an "outcome" classification
        self.expected = expected
