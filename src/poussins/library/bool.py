"""Boolean declarations."""
from __future__ import annotations

from .._core import SORT_TYPE, InductiveSpec, const_

BOOL_SPEC = InductiveSpec(
    name="Bool",
    ty=SORT_TYPE,
    constructors=(
        ("Bool.true", const_("Bool")),
        ("Bool.false", const_("Bool")),
    ),
)
