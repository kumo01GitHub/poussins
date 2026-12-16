"""Equality tactics including reflexivity, symmetry, and transitivity."""

from __future__ import annotations

from ..core import (
    Expr,
    ProofManager,
    app,
    const_,
    decompose_app,
    is_def_eq,
    subgoal,
    whnf,
)
from ..errors import TacticError
from ..library import EQ_SPEC, EQ_SYMM_SPEC, EQ_TRANS_SPEC
from .helpers import (
    catch_core_error,
    parse_eq_app,
    require_current_goal,
    requires_active_goal,
)


def _require_equality_goal(
    manager: ProofManager,
    tactic_name: str,
) -> tuple[Expr, Expr, Expr]:
    """Return `(type_a, lhs, rhs)` for the current goal, or raise `TacticError`."""
    current_goal = require_current_goal(manager, tactic_name=tactic_name)
    goal_type = whnf(current_goal.statement, manager)
    eq_args = parse_eq_app(goal_type)
    if eq_args is None:
        raise TacticError("Goal is not an equality.")
    return eq_args


def _equality_levels(manager: ProofManager) -> list:
    """Return universe levels from the current Eq application."""
    goal = require_current_goal(manager, tactic_name="equality")
    goal_type = whnf(goal.statement, manager)
    head, _ = decompose_app(goal_type)
    if not hasattr(head, "levels"):
        raise TacticError("Goal is not an equality.")
    return list(head.levels)


@catch_core_error
@requires_active_goal
def reflexivity(manager: ProofManager) -> None:
    """Solve an equality goal whose two sides are definitionally equal."""
    type_a, lhs, rhs = _require_equality_goal(manager, "reflexivity")
    if not is_def_eq(lhs, rhs, manager):
        raise TacticError("LHS and RHS are not definitionally equal.")

    env = manager.env()
    eq_levels = _equality_levels(manager)
    refl_const = const_(
        EQ_SPEC.constructors[0][0],
        env=env,
        univ_levels=eq_levels,
    )
    proof = app(refl_const, type_a, lhs)
    manager.close_goal(proof)


# Alias for reflexivity tactic
rfl = reflexivity


@catch_core_error
@requires_active_goal
def symmetry(manager: ProofManager) -> None:
    """Swap the left and right sides of an equality goal."""
    type_a, lhs, rhs = _require_equality_goal(manager, "symmetry")
    current_goal = require_current_goal(manager, tactic_name="symmetry")
    env = manager.env()
    eq_levels = _equality_levels(manager)

    eq_const = const_(EQ_SPEC.name, env=env, univ_levels=eq_levels)
    eq_symm_const = const_(EQ_SYMM_SPEC.name, env=env, univ_levels=eq_levels)

    swapped_goal, swapped_mvar = subgoal(
        app(eq_const, type_a, rhs, lhs),
        local_context=current_goal.local_context,
    )
    proof = app(eq_symm_const, type_a, rhs, lhs, swapped_mvar)
    manager.refine_goal(proof, [swapped_goal])


# Alias for symmetry tactic
symm = symmetry


@catch_core_error
@requires_active_goal
def transitivity(manager: ProofManager, term: Expr) -> None:
    """Split an equality goal into two subgoals using a middle term."""
    type_a, lhs, rhs = _require_equality_goal(manager, "transitivity")
    current_goal = require_current_goal(manager, tactic_name="transitivity")
    env = manager.env()
    eq_levels = _equality_levels(manager)

    eq_const = const_(EQ_SPEC.name, env=env, univ_levels=eq_levels)
    eq_trans_const = const_(EQ_TRANS_SPEC.name, env=env, univ_levels=eq_levels)

    goal1, mvar1 = subgoal(
        app(eq_const, type_a, lhs, term),
        local_context=current_goal.local_context,
    )
    goal2, mvar2 = subgoal(
        app(eq_const, type_a, term, rhs),
        local_context=current_goal.local_context,
    )
    proof = app(eq_trans_const, type_a, lhs, term, rhs, mvar1, mvar2)
    manager.refine_goal(proof, [goal1, goal2])


# Alias for transitivity tactic
trans = transitivity
