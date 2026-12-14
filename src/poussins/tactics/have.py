"""Tactic for introducing intermediate assertions (have h : P)."""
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
    require_current_goal,
    requires_active_goal,
)


@catch_core_error
@requires_active_goal
def have(manager: ProofManager, name: str, term: Expr) -> None:
    """Introduce an intermediate assertion (have h : P).

    Splits the current goal into:
    1. Context |- P
    2. Context, h : P |- G
    """
    current_goal = require_current_goal(manager, tactic_name="have")
    ctx = current_goal.local_context

    used_names = {decl.name for decl in ctx}
    bound_name = name
    if bound_name in used_names:
        idx = 1
        while f"{name}_{idx}" in used_names:
            idx += 1
        bound_name = f"{name}_{idx}"

    proof_goal, proof_mvar = subgoal(term, local_context=ctx)
    new_goal, goal_mvar = subgoal(
        current_goal.statement,
        local_context=[*ctx, LocalDecl(bound_name, term)],
    )

    assignment = app(lam([(bound_name, term)], goal_mvar), proof_mvar)
    manager.refine_goal(assignment, [proof_goal, new_goal])
