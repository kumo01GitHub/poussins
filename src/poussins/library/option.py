"""Optional-value declarations."""
from __future__ import annotations

from .._core import InductiveSpec, app, const_, pi, sort

OPTION_SPEC = InductiveSpec(
    name="Option",
    ty=pi(
        (("A", sort("u")),),
        sort("u"),
    ),
    constructors=(
        (
            "Option.none",
            pi(
                (("A", sort("u")),),
                app(const_("Option", univ_levels=("u",)), "A"),
            ),
        ),
        (
            "Option.some",
            pi(
                (
                    ("A", sort("u")),
                    ("value", "A"),
                ),
                app(const_("Option", univ_levels=("u",)), "A"),
            ),
        ),
    ),
)
