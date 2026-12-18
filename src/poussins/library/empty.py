"""Empty declarations."""
from __future__ import annotations

from ..core import SORT_TYPE, InductiveSpec

EMPTY_SPEC = InductiveSpec(
    name="Empty",
    ty=SORT_TYPE,
    constructors=(),
)
