"""Tactic for refining the current goal."""
from __future__ import annotations

from collections.abc import Sequence

from .._core import Expr, Goal, ProofManager
from .helpers import catch_core_error, requires_active_goal


@catch_core_error
@requires_active_goal
def refine(
    manager: ProofManager,
    expr: Expr,
    subgoals: Sequence[Goal] = (),
) -> None:
    """Refine the current goal with `expr` and its corresponding `subgoals`."""
    ordered_subgoals = list(subgoals)
    if not ordered_subgoals:
        manager.close_goal(expr)
    else:
        manager.refine_goal(expr, ordered_subgoals)
