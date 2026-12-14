"""Sum-type declarations."""
from __future__ import annotations

from .._core import InductiveSpec, app, const_, pi, sort

SUM_SPEC = InductiveSpec(
    name="Sum",
    ty=pi(
        (
            ("A", sort("u")),
            ("B", sort("u")),
        ),
        sort("u"),
    ),
    constructors=(
        (
            "Sum.inl",
            pi(
                (
                    ("A", sort("u")),
                    ("B", sort("u")),
                    ("value", "A"),
                ),
                app(const_("Sum", univ_levels=("u",)), "A", "B"),
            )
        ),
        (
            "Sum.inr",
            pi(
                (
                    ("A", sort("u")),
                    ("B", sort("u")),
                    ("value", "B"),
                ),
                app(const_("Sum", univ_levels=("u",)), "A", "B"),
            )
        ),
    )
)
