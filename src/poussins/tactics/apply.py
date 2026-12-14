"""Tactic for applying an expression to the current goal."""
from .._core import (
    EPi,
    Expr,
    Goal,
    ProofManager,
    app,
    infer,
    instantiate_bvar,
    is_def_eq,
    subgoal,
    whnf,
)
from .helpers import catch_core_error, require_current_goal, requires_active_goal


@catch_core_error
@requires_active_goal
def apply(manager: ProofManager, term: Expr) -> None:
    """Apply an expression to the current goal, creating subgoals for remaining arguments."""
    current_goal = require_current_goal(manager, tactic_name="apply")
    target = current_goal.statement

    cur_ty = whnf(infer(term, manager), manager)
    assignment: Expr = term
    subgoals: list[Goal] = []

    while isinstance(cur_ty, EPi) and not is_def_eq(cur_ty, target, manager):
        new_goal, mvar = subgoal(
            cur_ty.t,
            local_context=current_goal.local_context,
        )
        subgoals.append(new_goal)
        assignment = app(assignment, mvar)
        cur_ty = whnf(instantiate_bvar(cur_ty.body, mvar), manager)

    if not subgoals:
        manager.close_goal(assignment)
    else:
        manager.refine_goal(assignment, subgoals)
