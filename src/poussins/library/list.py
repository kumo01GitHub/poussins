"""List declarations."""
from __future__ import annotations

from .._core import InductiveSpec, app, const_, pi, sort

LIST_SPEC = InductiveSpec(
    name="List",
    ty=pi((("A", sort("u")),), sort("u")),
    constructors=(
        (
            "List.nil",
            pi((("A", sort("u")),), app(const_("List", univ_levels=("u",)), "A"))
        ),
        (
            "List.cons",
            pi(
                (
                    ("A", sort("u")),
                    ("head", "A"),
                    ("tail", app(const_("List", univ_levels=("u",)), "A")),
                ),
                app(const_("List", univ_levels=("u",)), "A")
            )
        )
    ),
)
