"""Equality tactics including reflexivity, symmetry, and transitivity."""
from __future__ import annotations

from .._core import (
    Expr,
    ProofManager,
    app,
    const_,
    is_def_eq,
    subgoal,
    whnf,
)
from ..errors import TacticError
from ..library import EQ_IND_SPEC, EQ_SYMM_DEF_SPEC, EQ_TRANS_DEF_SPEC
from .apply import apply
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


@catch_core_error
@requires_active_goal
def reflexivity(manager: ProofManager) -> None:
    """Solves a goal of the form `Eq A x y` where `x` and `y` are definitionally equal."""
    _, lhs, rhs = _require_equality_goal(manager, "reflexivity")
    if not is_def_eq(lhs, rhs, manager):
        raise TacticError("LHS and RHS are not definitionally equal.")

    env = manager.env()
    refl_const = const_(EQ_IND_SPEC.constructors[0][0], env=env)
    apply(manager, refl_const)


# Alias for reflexivity tactic
rfl = reflexivity


@catch_core_error
@requires_active_goal
def symmetry(manager: ProofManager) -> None:
    """Swap the left and right sides of an equality goal."""
    type_a, lhs, rhs = _require_equality_goal(manager, "symmetry")
    current_goal = require_current_goal(manager, tactic_name="symmetry")
    env = manager.env()

    eq_const = const_(EQ_IND_SPEC.name, env=env)
    eq_symm_const = const_(EQ_SYMM_DEF_SPEC.name, env=env)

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

    eq_const = const_(EQ_IND_SPEC.name, env=env)
    eq_trans_const = const_(EQ_TRANS_DEF_SPEC.name, env=env)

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
