""""Standard logical declarations.

``EXISTS_SPEC`` is held in Rust (preset) and re-exported here; the
remaining specifications are defined in Python.
"""
from __future__ import annotations

from .._core import EXISTS_SPEC
from ..core import (
    SORT_PROP,
    DefinitionSpec,
    InductiveSpec,
    app,
    const_,
    lam,
    pi,
)

TRUE_SPEC = InductiveSpec(
    name="True",
    ty=SORT_PROP,
    constructors=(
        ("True.intro", const_("True")),
    ),
)

FALSE_SPEC = InductiveSpec(
    name="False",
    ty=SORT_PROP,
    constructors=(),
)

AND_SPEC = InductiveSpec(
    name="And",
    ty=pi(
        (
            ("A", SORT_PROP),
            ("B", SORT_PROP),
        ),
        SORT_PROP,
    ),
    constructors=(
        (
            "And.intro",
            pi(
                (
                    ("A", SORT_PROP),
                    ("B", SORT_PROP),
                    ("hA", "A"),
                    ("hB", "B"),
                ),
                app(const_("And"), "A", "B")
            ),
        ),
    ),
)

OR_SPEC = InductiveSpec(
    name="Or",
    ty=pi(
        (
            ("A", SORT_PROP),
            ("B", SORT_PROP),
        ),
        SORT_PROP,
    ),
    constructors=(
        (
            "Or.inl",
            pi(
                (
                    ("A", SORT_PROP),
                    ("B", SORT_PROP),
                    ("hA", "A"),
                ),
                app(const_("Or"), "A", "B")
            ),
        ),
        (
            "Or.inr",
            pi(
                (
                    ("A", SORT_PROP),
                    ("B", SORT_PROP),
                    ("hB", "B"),
                ),
                app(const_("Or"), "A", "B")
            ),
        ),
    ),
)

NOT_SPEC = DefinitionSpec(
    name="Not",
    ty=pi(
        (
            ("A", SORT_PROP),
        ),
        SORT_PROP,
    ),
    value=lam(
        (("A", SORT_PROP),),
        pi((("_", "A"),), const_("False"))
    )
)

__all__ = [
    "TRUE_SPEC",
    "FALSE_SPEC",
    "AND_SPEC",
    "OR_SPEC",
    "NOT_SPEC",
    "EXISTS_SPEC",
]
