"""Tactics for closing goals with exact terms or assumptions."""
from __future__ import annotations

from .._core import Expr, ProofManager, is_def_eq, var
from ..errors import TacticError
from .helpers import catch_core_error, require_current_goal, requires_active_goal


@catch_core_error
@requires_active_goal
def exact(manager: ProofManager, term: Expr) -> None:
    """Close the current goal with the given expression."""
    manager.close_goal(term)


@catch_core_error
@requires_active_goal
def assumption(manager: ProofManager) -> None:
    """Close the current goal with a matching local hypothesis."""
    current_goal = require_current_goal(manager, tactic_name="assumption")
    target = current_goal.statement

    seen_names: set[str] = set()
    for decl in reversed(current_goal.local_context):
        if decl.name in seen_names:
            continue
        seen_names.add(decl.name)

        if is_def_eq(decl.ty, target, manager):
            manager.close_goal(var(decl.name))
            return

    raise TacticError("No matching hypothesis found in context.")
