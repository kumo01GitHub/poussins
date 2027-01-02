"""Direct-product declarations.

``Prod A B`` is the general pair type. The specification is
defined in Python; it carries no primitive information and
enters an environment as an ordinary declaration. It is part
of the standard environment, and the software environment
includes it because ``PyInt.divmod`` and ``PyFloat.divmod``
return quotient/remainder pairs as ``Prod`` values.
"""

from __future__ import annotations

from ..core import InductiveSpec, app, const_, pi, sort, univ_level_max


def _prod_a_b():
    return app(const_("Prod", univ_levels=("u", "v")), "A", "B")


PROD_SPEC = InductiveSpec(
    name="Prod",
    ty=pi(
        (("A", sort("u")), ("B", sort("v"))),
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
                _prod_a_b(),
            ),
        ),
    ),
)

__all__ = ["PROD_SPEC"]
