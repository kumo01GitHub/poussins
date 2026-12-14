"""Tactic for replacing the current goal or local hypothesis with a equal expression."""
from __future__ import annotations

from .._core import Expr, ProofManager
from .helpers import catch_core_error, requires_active_goal


@catch_core_error
@requires_active_goal
def change(
    manager: ProofManager,
    term: Expr,
    hyp_name: str | None = None,
) -> None:
    """Replace the current goal with a definitionally equal expression."""
    if hyp_name is None:
        manager.change_goal(term)
    else:
        manager.change_hypothesis(hyp_name, term)
