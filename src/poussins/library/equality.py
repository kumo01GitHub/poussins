"""Equality declarations."""
from __future__ import annotations

from ..core import (
    SORT_PROP,
    DefinitionSpec,
    InductiveSpec,
    app,
    const_,
    ind_rec_name,
    lam,
    pi,
    sort,
)

EQ_SPEC = InductiveSpec(
    name="Eq",
    ty=pi(
        (
            ("A", sort("u")),
            ("x", "A"),
            ("y", "A"),
        ),
        SORT_PROP
    ),
    constructors=(
        (
            "Eq.refl",
            pi(
                (
                    ("A", sort("u")),
                    ("x", "A"),
                ),
                app(const_("Eq", univ_levels=("u",)), "A", "x", "x"),
            )
        ),
    ),
)

EQ_SYMM_SPEC = DefinitionSpec(
    name="Eq.symm",
    ty=pi(
        (
            ("A", sort("u")),
            ("x", "A"),
            ("y", "A"),
            ("h", app(const_("Eq", univ_levels=("u",)), "A", "x", "y")),
        ),
        app(const_("Eq", univ_levels=("u",)), "A", "y", "x"),
    ),
    value=lam(
        (
            ("A", sort("u")),
            ("x", "A"),
            ("y", "A"),
            ("h", app(const_("Eq", univ_levels=("u",)), "A", "x", "y")),
        ),
        app(
            const_(ind_rec_name("Eq"), univ_levels=("u",)),
            "A",
            "x",
            lam(
                (
                    ("z", "A"),
                    ("_", app(const_("Eq", univ_levels=("u",)), "A", "x", "z")),
                ),
                app(const_("Eq", univ_levels=("u",)), "A", "z", "x"),
            ),
            app(const_("Eq.refl", univ_levels=("u",)), "A", "x"),
            "y",
            "h",
        ),
    ),
)

EQ_TRANS_SPEC = DefinitionSpec(
    name="Eq.trans",
    ty=pi(
        (
            ("A", sort("u")),
            ("x", "A"),
            ("y", "A"),
            ("z", "A"),
            ("h1", app(const_("Eq", univ_levels=("u",)), "A", "x", "y")),
            ("h2", app(const_("Eq", univ_levels=("u",)), "A", "y", "z")),
        ),
        app(const_("Eq", univ_levels=("u",)), "A", "x", "z"),
    ),
    value=lam(
        (
            ("A", sort("u")),
            ("x", "A"),
            ("y", "A"),
            ("z", "A"),
            ("h1", app(const_("Eq", univ_levels=("u",)), "A", "x", "y")),
            ("h2", app(const_("Eq", univ_levels=("u",)), "A", "y", "z")),
        ),
        app(
            const_(ind_rec_name("Eq"), univ_levels=("u",)),
            "A",
            "y",
            lam(
                (
                    ("z'", "A"),
                    ("_", app(const_("Eq", univ_levels=("u",)), "A", "y", "z'")),
                ),
                app(const_("Eq", univ_levels=("u",)), "A", "x", "z'"),
            ),
            "h1",
            "z",
            "h2",
        ),
    ),
)
