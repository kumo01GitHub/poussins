"""Quotient-type declarations."""

from __future__ import annotations

from .._core import (
    SORT_PROP,
    AxiomSpec,
    DefinitionSpec,
    Expr,
    InductiveSpec,
    app,
    const_,
    lam,
    pi,
    sort,
)


def _rel_type(a: Expr | str) -> Expr:
    return pi(
        (
            ("x", a),
            ("y", a),
        ),
        SORT_PROP,
    )


def _quot_const(a: Expr | str, r: Expr | str) -> Expr:
    return app(
        const_("Quot", univ_levels=("u",)),
        a,
        r,
    )


def _quot_mk_const(a: Expr | str, r: Expr | str, x: Expr | str) -> Expr:
    return app(
        const_("Quot.mk", univ_levels=("u",)),
        a,
        r,
        x,
    )


QUOT_SPEC = InductiveSpec(
    name="Quot",
    ty=pi(
        (
            ("A", sort("u")),
            ("r", _rel_type("A")),
        ),
        sort("u"),
    ),
    constructors=(
        (
            "Quot.mk",
            pi(
                (
                    ("A", sort("u")),
                    ("r", _rel_type("A")),
                    ("a", "A"),
                ),
                _quot_const("A", "r"),
            ),
        ),
    ),
)

QUOT_IND_SPEC = DefinitionSpec(
    name="Quot.ind",
    ty=pi(
        (
            ("A", sort("u")),
            ("r", _rel_type("A")),
            ("P", pi((("q", _quot_const("A", "r")),), SORT_PROP)),
            (
                "h",
                pi(
                    (("a", "A"),),
                    app("P", _quot_mk_const("A", "r", "a")),
                ),
            ),
            ("q", _quot_const("A", "r")),
        ),
        app("P", "q"),
    ),
    value=lam(
        (
            ("A", sort("u")),
            ("r", _rel_type("A")),
            ("P", pi((("q", _quot_const("A", "r")),), SORT_PROP)),
            (
                "h",
                pi(
                    (("a", "A"),),
                    app("P", _quot_mk_const("A", "r", "a")),
                ),
            ),
            ("q", _quot_const("A", "r")),
        ),
        app(
            const_("Quot.rec", univ_levels=("u", SORT_PROP.level)),
            "A",
            "r",
            "P",
            "h",
            "q",
        ),
    ),
)

QUOT_LIFT_SPEC = DefinitionSpec(
    name="Quot.lift",
    ty=pi(
        (
            ("A", sort("u")),
            ("r", _rel_type("A")),
            ("B", sort("v")),
            ("f", pi((("x", "A"),), "B")),
            (
                "h",
                pi(
                    (
                        ("x", "A"),
                        ("y", "A"),
                        ("hr", app("r", "x", "y")),
                    ),
                    app(
                        const_("Eq", univ_levels=("v",)),
                        "B",
                        app("f", "x"),
                        app("f", "y"),
                    ),
                ),
            ),
            ("q", _quot_const("A", "r")),
        ),
        "B",
    ),
    value=lam(
        (
            ("A", sort("u")),
            ("r", _rel_type("A")),
            ("B", sort("v")),
            ("f", pi((("x", "A"),), "B")),
            (
                "h",
                pi(
                    (
                        ("x", "A"),
                        ("y", "A"),
                        ("hr", app("r", "x", "y")),
                    ),
                    app(
                        const_("Eq", univ_levels=("v",)),
                        "B",
                        app("f", "x"),
                        app("f", "y"),
                    ),
                ),
            ),
            ("q", _quot_const("A", "r")),
        ),
        app(
            const_("Quot.rec", univ_levels=("u", "v")),
            "A",
            "r",
            lam((("_", _quot_const("A", "r")),), "B"),
            "f",
            "q",
        ),
    ),
)

QUOT_SOUND_SPEC = AxiomSpec(
    name="Quot.sound",
    ty=pi(
        (
            ("A", sort("u")),
            ("r", _rel_type("A")),
            ("a", "A"),
            ("b", "A"),
            ("hr", app("r", "a", "b")),
        ),
        app(
            const_("Eq", univ_levels=("u",)),
            _quot_const("A", "r"),
            _quot_mk_const("A", "r", "a"),
            _quot_mk_const("A", "r", "b"),
        ),
    ),
)
