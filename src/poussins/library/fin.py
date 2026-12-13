"""Finite-index declarations."""
from __future__ import annotations

from .._core import SORT_TYPE, InductiveSpec, app, const_, pi

FIN_SPEC = InductiveSpec(
    name="Fin",
    ty=pi((("n", const_("Nat")),), SORT_TYPE),
    constructors=(
        (
            "Fin.zero",
            pi(
                (("n", const_("Nat")),),
                app(const_("Fin"), app(const_("Nat.succ"), "n"))
            )
        ),
        (
            "Fin.succ",
            pi(
                (
                    ("n", const_("Nat")),
                    ("value", app(const_("Fin"), "n")),
                ),
                app(const_("Fin"), app(const_("Nat.succ"), "n")),
            )
        ),
    ),
)
