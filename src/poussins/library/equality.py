"""Equality declarations.

``EQ_SPEC`` is held in Rust (preset) and re-exported here; the
derived ``Eq.symm`` / ``Eq.trans`` specifications are defined in
Python.
"""
from __future__ import annotations

from .._core import EQ_SPEC
from ..core import (
    DefinitionSpec,
    app,
    const_,
    ind_rec_name,
    lam,
    pi,
    sort,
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

__all__ = [
    "EQ_SPEC",
    "EQ_SYMM_SPEC",
    "EQ_TRANS_SPEC",
]
