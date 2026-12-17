"""Tactic plan schemas and serialization helpers."""
from __future__ import annotations

from ..core import Expr
from ..framework.tactic_mixin import ExprLike

type TacticArg = str | int | list[str] | set[str] | tuple | Expr | ExprLike | None
type TacticPlan = tuple[str, dict[str, TacticArg]]
