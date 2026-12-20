"""Tactics for basic logical transformations."""
from __future__ import annotations

from ..core import (
    EPi,
    Expr,
    ProofManager,
    app,
    const_,
    is_def_eq,
    lam,
    subgoal,
    var,
    whnf,
)
from ..errors import TacticError
from ..library import FALSE_SPEC
from .helpers import (
    catch_core_error,
    infer_sort_level,
    require_current_goal,
    requires_active_goal,
    select_recursor,
)


def _build_false_elim(
    false_proof: Expr,
    target_statement: Expr,
    manager: ProofManager,
) -> Expr:
    """Construct the expression to eliminate False and derive the current goal."""
    env = manager.env()
    recs = env.get_recs(FALSE_SPEC.name)
    if not recs:
        raise TacticError(f"Missing recursor for '{FALSE_SPEC.name}'.")
    elim_level = infer_sort_level(target_statement, manager)
    rec_decl, rec_levels = select_recursor(recs, elim_level, [])
    rec_const = const_(rec_decl.name, env=env, univ_levels=rec_levels)
    false_type = const_(FALSE_SPEC.name, env=env)
    motive = lam([("_", false_type)], target_statement)
    return app(rec_const, motive, false_proof)


@catch_core_error
@requires_active_goal
def exfalso(manager: ProofManager) -> None:
    """Replace the current goal with False and derive the target from it."""
    current_goal = require_current_goal(manager, tactic_name="exfalso")
    false_type = const_(FALSE_SPEC.name, env=manager.env())
    false_goal, false_mvar = subgoal(
        false_type,
        local_context=current_goal.local_context,
    )
    proof = _build_false_elim(false_mvar, current_goal.statement, manager)
    manager.refine_goal(proof, [false_goal])


@catch_core_error
@requires_active_goal
def contradiction(manager: ProofManager) -> None:
    """Close the current goal if local hypotheses contain a contradiction."""
    current_goal = require_current_goal(manager, tactic_name="contradiction")
    hypotheses = [
        (decl.name, whnf(decl.ty, manager))
        for decl in current_goal.local_context
        if decl.is_hypothesis()
    ]
    false_type = const_(FALSE_SPEC.name, env=manager.env())

    for name, hyp_type in hypotheses:
        if is_def_eq(hyp_type, false_type, manager):
            proof = _build_false_elim(var(name), current_goal.statement, manager)
            manager.refine_goal(proof, [])
            return

    for name2, type2 in hypotheses:
        if not isinstance(type2, EPi):
            continue
        body_norm = whnf(type2.body, manager)
        if not is_def_eq(body_norm, false_type, manager):
            continue
        for name1, type1 in hypotheses:
            if is_def_eq(type2.t, type1, manager):
                false_proof = app(var(name2), var(name1))
                proof = _build_false_elim(false_proof, current_goal.statement, manager)
                manager.refine_goal(proof, [])
                return

    raise TacticError("No contradiction found in local context.")
