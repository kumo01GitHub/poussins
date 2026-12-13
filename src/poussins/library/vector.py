"""Length-indexed vector declarations."""
from __future__ import annotations

from .._core import InductiveSpec, const_, app, pi, sort

VECTOR_SPEC = InductiveSpec(
    name="Vector",
    ty=pi(
        (
            ("A", sort("u")),
            ("n", const_("Nat")),
        ),
        sort("u")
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
