"""Tactic for asserting a sufficient hypothesis (suffices h : P)."""
from __future__ import annotations

from .._core import (
    Expr,
    LocalDecl,
    ProofManager,
    app,
    lam,
    subgoal,
)
from .helpers import (
    catch_core_error,
    generate_local_name,
    require_current_goal,
    requires_active_goal,
)


@catch_core_error
@requires_active_goal
def suffices(manager: ProofManager, name: str, term: Expr) -> None:
    """Assert that hypothesis h : P is sufficient to prove current goal G.

    Splits the current goal into:
    1. Context, h : P |- G  (prove main goal using hypothesis h : P)
    2. Context |- P         (prove that P holds)
    """
    current_goal = require_current_goal(manager, tactic_name="suffices")
    bound_name = generate_local_name(name, current_goal)

    new_context = [
        *current_goal.local_context,
        LocalDecl(bound_name, term),
    ]
    new_goal, new_mvar = subgoal(
        current_goal.statement,
        local_context=new_context,
    )
    proof_goal, proof_mvar = subgoal(
        term,
        local_context=current_goal.local_context,
    )

    cut_lambda = lam([(bound_name, term)], new_mvar)
    assignment_expr = app(cut_lambda, proof_mvar)
    manager.refine_goal(assignment_expr, [new_goal, proof_goal])
