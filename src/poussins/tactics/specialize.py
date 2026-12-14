"""Tactic for specializing a hypothesis with an argument (specialize h a)."""
from __future__ import annotations

from .._core import (
    EPi,
    Expr,
    LocalDecl,
    ProofManager,
    app,
    instantiate_bvar,
    lam,
    subgoal,
    var,
    whnf,
)
from ..errors import TacticError
from .helpers import (
    catch_core_error,
    require_current_goal,
    requires_active_goal,
)


@catch_core_error
@requires_active_goal
def specialize(manager: ProofManager, hyp_name: str, term: Expr) -> None:
    """Specialize hypothesis h with argument a to h : B[x := a].

    Transform context:
        Context, h : Π x : A, B |- G
    To:
        Context, h : B[x := a] |- G
    """
    current_goal = require_current_goal(manager, tactic_name="specialize")
    hyp_idx = next(
        (
            i
            for i in range(len(current_goal.local_context) - 1, -1, -1)
            if current_goal.local_context[i].is_hypothesis()
            and current_goal.local_context[i].name == hyp_name
        ),
        None,
    )
    if hyp_idx is None:
        raise TacticError(f"Hypothesis '{hyp_name}' not found in local context.")

    hyp_decl = current_goal.local_context[hyp_idx]
    hyp_type = whnf(hyp_decl.ty, manager)
    if not isinstance(hyp_type, EPi):
        raise TacticError(
            f"Cannot specialize '{hyp_name}': "
            + f"type '{hyp_type}' is not a Pi/function type."
        )

    specialized_type = instantiate_bvar(hyp_type.body, term)
    new_context = [
        *current_goal.local_context[:hyp_idx],
        LocalDecl(hyp_name, specialized_type),
        *current_goal.local_context[hyp_idx + 1 :],
    ]

    new_goal, mvar = subgoal(
        current_goal.statement,
        local_context=new_context,
    )
    cut_lambda = lam([(hyp_name, specialized_type)], mvar)
    assignment_expr = app(cut_lambda, app(var(hyp_name), term))
    manager.refine_goal(assignment_expr, [new_goal])
