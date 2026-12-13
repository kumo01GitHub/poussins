"""Direct-product declarations."""
from __future__ import annotations

from .._core import InductiveSpec, app, const_, sort, pi, univ_level_max

PROD_SPEC = InductiveSpec(
    name="Prod",
    ty=pi(
        (
            ("A", sort("u")),
            ("B", sort("v")),
        ),
        sort(univ_level_max("u", "v")),
    ),
    constructors=(
        (
            "Prod.mk",
            pi(
                (
                    ("A", sort("u")),
                    ("B", sort("v")),
                    ("fst", "A"),
                    ("snd", "B"),
                ),
                app(
                    const_("Prod", univ_levels=("u", "v")),
                    "A",
                    "B",
                ),
            ),
        ),
    ),
)
