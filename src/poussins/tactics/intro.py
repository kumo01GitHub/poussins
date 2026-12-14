"""Tactics for introducing local variables into the current goal."""
from __future__ import annotations

from collections.abc import Sequence

from .._core import (
    EPi,
    Expr,
    LocalDecl,
    ProofManager,
    instantiate_bvar,
    lam,
    subgoal,
    var,
    whnf,
)
from ..errors import TacticError
from .helpers import catch_core_error, require_current_goal, requires_active_goal


def _intros_impl(manager: ProofManager, names: Sequence[str]) -> None:
    """Introduce multiple variables from a dependent product goal in a single step."""
    if not names:
        return

    current_goal = require_current_goal(manager, tactic_name="intros")
    existing_names = {decl.name for decl in current_goal.local_context}
    seen_new_names: set[str] = set()

    cur_stmt = current_goal.statement
    binders: list[tuple[str, Expr]] = []
    extended_local_context = list(current_goal.local_context)

    for name in names:
        if name in existing_names or name in seen_new_names:
            raise TacticError(
                f"Identifier '{name}' already exists in the local context."
            )
        seen_new_names.add(name)

        goal_expr = whnf(cur_stmt, manager)
        if not isinstance(goal_expr, EPi):
            raise TacticError(
                f"Current goal is not a product type (EPi). Found: {goal_expr!r}"
            )

        binders.append((name, goal_expr.t))
        extended_local_context.append(LocalDecl(name, goal_expr.t))
        cur_stmt = instantiate_bvar(goal_expr.body, var(name))

    new_goal, mvar = subgoal(
        cur_stmt,
        local_context=extended_local_context,
    )
    assignment = lam(binders, mvar)
    manager.refine_goal(assignment, [new_goal])


@catch_core_error
@requires_active_goal
def intros(manager: ProofManager, names: Sequence[str]) -> None:
    """Introduce multiple variables from a dependent product goal in a single step."""
    _intros_impl(manager, names)


@catch_core_error
@requires_active_goal
def intro(manager: ProofManager, name: str) -> None:
    """Introduce one variable from a dependent product goal."""
    _intros_impl(manager, [name])
