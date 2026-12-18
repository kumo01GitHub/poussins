"""Length-indexed vector declarations."""
from __future__ import annotations

from ..core import SORT_TYPE, InductiveSpec, app, const_, pi, sort, univ_level_max

VECTOR_SPEC = InductiveSpec(
    name="Vector",
    ty=pi(
        (
            ("A", sort("u")),
            ("n", const_("Nat")),
        ),
        sort(univ_level_max("u", SORT_TYPE.level)),
    ),
    constructors=(
        (
            "Vector.nil",
            pi(
                (
                    ("A", sort("u")),
                ),
                app(
                    const_("Vector", univ_levels=("u",)),
                    "A",
                    const_("Nat.zero"),
                ),
            )
        ),
        (
            "Vector.cons",
            pi(
                (
                    ("A", sort("u")),
                    ("n", const_("Nat")),
                    ("head", "A"),
                    (
                        "tail",
                        app(
                            const_("Vector", univ_levels=("u",)),
                            "A",
                            "n",
                        ),
                    ),
                ),
                app(
                    const_("Vector", univ_levels=("u",)),
                    "A",
                    app(const_("Nat.succ"), "n"),
                ),
            )
        ),
    ),
)
