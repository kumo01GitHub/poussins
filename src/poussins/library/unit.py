"""Unit declarations."""
from __future__ import annotations

from .._core import InductiveSpec, SORT_TYPE, const_

UNIT_SPEC = InductiveSpec(
    name="Unit",
    ty=SORT_TYPE,
    constructors=(
        (
            "Unit.unit",
            const_("Unit"),
        ),
    ),
)
