"""Unit declarations."""
from __future__ import annotations

from ..core import SORT_TYPE, InductiveSpec, const_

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
