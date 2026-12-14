"""Existential introduction tactic."""
from __future__ import annotations

from .._core import (
    EConst,
    Expr,
    ProofManager,
    app,
    const_,
    decompose_app,
    subgoal,
    whnf,
)
from ..errors import TacticError
from ..library import EXISTS_IND_SPEC
from .helpers import catch_core_error, require_current_goal, requires_active_goal


@catch_core_error
@requires_active_goal
def use(manager: ProofManager, term: Expr) -> None:
    """Refine the current goal of the form `Exists A P` by providing a witness."""
    current_goal = require_current_goal(manager, tactic_name="use")
    env = manager.env()

    goal_type = whnf(current_goal.statement, manager)
    head, args = decompose_app(goal_type)
    if not (
        isinstance(head, EConst)
        and head.name == EXISTS_IND_SPEC.name
        and len(args) == 2
    ):
        raise TacticError("Goal is not an existential statement (Exists).")

    type_a, predicate = args[0], args[1]
    next_goal, mvar = subgoal(
        app(predicate, term),
        local_context=current_goal.local_context,
    )

    intro_const = const_(EXISTS_IND_SPEC.constructors[0][0], env=env)
    proof = app(intro_const, type_a, predicate, term, mvar)
    manager.refine_goal(proof, [next_goal])


# Alias for use tactic
exists = use
