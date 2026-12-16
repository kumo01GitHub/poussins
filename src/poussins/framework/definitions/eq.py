"""Equality definition wrapper."""
from __future__ import annotations

from dataclasses import dataclass

from ...core import SORT_PROP, Expr, app, const_, lam, pi
from ...library import EQ_SPEC
from ..bound_var import BoundVarLike, normalize_bound_vars
from ..definition import Definition
from ..environment import STANDARD_ENV
from ..inductive import Inductive


@dataclass(frozen=True, init=False)
class Eq(Definition):
    """Immutable wrapper for equality definitions."""

    def __init__(
        self,
        name: str,
        bound_vars: BoundVarLike,
        type_a: Expr | type[Inductive],
        left: Inductive | Expr,
        right: Inductive | Expr,
    ) -> None:
        """Create an equality definition."""
        normalized = normalize_bound_vars(bound_vars)
        type_expr = (
            type_a.type_ref()
            if isinstance(type_a, type) and issubclass(type_a, Inductive)
            else type_a
        )
        eq_levels = (
            [type_a.universe_level()]
            if isinstance(type_a, type) and issubclass(type_a, Inductive)
            else None
        )
        type_expr = (
            type_a.type_ref()
            if isinstance(type_a, type) and issubclass(type_a, Inductive)
            else type_a
        )
        super().__init__(
            name=name,
            type_=pi(normalized, SORT_PROP),
            value=lam(
                normalized,
                app(
                    const_(
                        EQ_SPEC.name,
                        env=STANDARD_ENV,
                        univ_levels=eq_levels,
                    ),
                    type_expr,
                    Inductive.to_expr(left),
                    Inductive.to_expr(right),
                ),
            ),
        )
