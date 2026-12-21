"""Sum-type declarations."""
from __future__ import annotations

from ..core import InductiveSpec, app, const_, pi, sort, univ_level_max

SUM_SPEC = InductiveSpec(
    name="Sum",
    ty=pi(
        (
            ("A", sort("u")),
            ("B", sort("v")),
        ),
        sort(univ_level_max("u", "v")),
    ),
    constructors=(
        (
            "Sum.inl",
            pi(
                (
                    ("A", sort("u")),
                    ("B", sort("v")),
                    ("value", "A"),
                ),
                app(const_("Sum", univ_levels=("u", "v")), "A", "B"),
            )
        ),
        (
            "Sum.inr",
            pi(
                (
                    ("A", sort("u")),
                    ("B", sort("v")),
                    ("value", "B"),
                ),
                app(const_("Sum", univ_levels=("u", "v")), "A", "B"),
            )
        ),
    )
)
