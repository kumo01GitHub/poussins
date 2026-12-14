"""Dependent-pair declarations."""
from __future__ import annotations

from .._core import InductiveSpec, app, const_, pi, sort, univ_level_imax

SIGMA_SPEC = InductiveSpec(
    name="Sigma",
    ty=pi(
        (
            ("A", sort("u")),
            ("B", pi((("_", "A"),), sort("v"))),
        ),
        sort(univ_level_imax("u", "v")),
    ),
    constructors=(
        (
            "Sigma.mk",
            pi(
                (
                    ("A", sort("u")),
                    ("B", pi((("_", "A"),), sort("v"))),
                    ("fst", "A"),
                    ("snd", app("B", "fst")),
                ),
                app(const_("Sigma", univ_levels=("u", "v")), "A", "B"),
            )
        ),
    )
)
