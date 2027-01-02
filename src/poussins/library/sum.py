"""Sum-type declarations.

``Sum A B`` is the general disjoint-union type. The
specification is defined in Python; it carries no primitive
information and enters an environment as an ordinary
declaration. It is part of the standard environment, and the
software environment includes it because ``PyInt.pow`` returns
``Result (Sum PyInt PyFloat) PyException``. A custom
environment can also register ``SUM_SPEC`` directly as an
ordinary specification.
"""

from __future__ import annotations

from ..core import InductiveSpec, app, const_, pi, sort, univ_level_max


def _sum_a_b():
    return app(const_("Sum", univ_levels=("u", "v")), "A", "B")


SUM_SPEC = InductiveSpec(
    name="Sum",
    ty=pi(
        (("A", sort("u")), ("B", sort("v"))),
        sort(univ_level_max("u", "v")),
    ),
    constructors=(
        (
            "Sum.inl",
            pi(
                (("A", sort("u")), ("B", sort("v")), ("value", "A")),
                _sum_a_b(),
            ),
        ),
        (
            "Sum.inr",
            pi(
                (("A", sort("u")), ("B", sort("v")), ("value", "B")),
                _sum_a_b(),
            ),
        ),
    ),
)

__all__ = ["SUM_SPEC"]
