"""Result declarations.

``Result A E`` is the general success/failure type carrying a
failure reason, distinct from ``Option``. The specification is
defined in Python; it carries no primitive information and
enters an environment as an ordinary declaration.
"""

from __future__ import annotations

from ..core import InductiveSpec, app, const_, pi, sort, univ_level_max


def _result_a_e():
    return app(const_("Result", univ_levels=("u", "v")), "A", "E")


RESULT_SPEC = InductiveSpec(
    name="Result",
    ty=pi(
        (("A", sort("u")), ("E", sort("v"))),
        sort(univ_level_max("u", "v")),
    ),
    constructors=(
        (
            "Result.ok",
            pi(
                (("A", sort("u")), ("E", sort("v")), ("value", "A")),
                _result_a_e(),
            ),
        ),
        (
            "Result.error",
            pi(
                (("A", sort("u")), ("E", sort("v")), ("error", "E")),
                _result_a_e(),
            ),
        ),
    ),
)

__all__ = ["RESULT_SPEC"]
