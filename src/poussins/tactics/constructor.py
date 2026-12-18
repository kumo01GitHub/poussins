"""Tactic for applying inductive constructors."""

from __future__ import annotations

from ..core import (
    ConstructorDecl,
    EConst,
    EPi,
    Expr,
    Goal,
    InductiveDecl,
    ProofManager,
    app,
    const_,
    decompose_app,
    infer,
    instantiate_bvar,
    is_def_eq,
    subgoal,
    whnf,
)
from ..errors import TacticError
from ..library import AND_SPEC, OR_SPEC
from .helpers import (
    catch_core_error,
    require_current_goal,
    requires_active_goal,
)
from .helpers import (
    head_name as expr_head_name,
)


def _resolve_inductive_goal(
    manager: ProofManager,
    tactic_name: str,
) -> tuple[str, InductiveDecl, list[ConstructorDecl]]:
    """Resolve the goal's head inductive declaration and its constructors."""
    current_goal = require_current_goal(manager, tactic_name=tactic_name)
    goal_type = whnf(current_goal.statement, manager)
    inductive_name = expr_head_name(goal_type)
    if inductive_name is None:
        raise TacticError(
            "Goal type head must be a constant, "
            + f"found {type(goal_type).__name__}: {goal_type}"
        )

    env = manager.env()
    inductive_decl = env.get(inductive_name)
    if not isinstance(inductive_decl, InductiveDecl):
        raise TacticError(f"'{inductive_name}' is not an inductive type.")

    ctors = env.get_ctors(inductive_name)
    if not ctors:
        raise TacticError(f"Inductive type '{inductive_name}' has no constructors.")

    return inductive_name, inductive_decl, ctors


def _apply_constructor(
    manager: ProofManager,
    constructor: Expr,
    inductive_decl: InductiveDecl,
) -> None:
    """Apply an inductive constructor, supplying only fixed parameters explicitly."""
    current_goal = require_current_goal(manager, tactic_name="constructor")
    target = current_goal.statement
    target_head, target_args = decompose_app(target)
    if isinstance(constructor, EConst) and isinstance(target_head, EConst):
        constructor = const_(
            constructor.name,
            env=manager.env(),
            univ_levels=target_head.levels,
        )

    cur_ty = whnf(infer(constructor, manager), manager)
    assignment: Expr = constructor
    subgoals: list[Goal] = []

    if len(target_args) < inductive_decl.num_params:
        raise TacticError(
            f"Inductive goal has too few arguments for "
            f"{inductive_decl.name}: expected at least {inductive_decl.num_params}, "
            f"found {len(target_args)}."
        )

    for target_arg in target_args[: inductive_decl.num_params]:
        if not isinstance(cur_ty, EPi):
            raise TacticError(
                f"Constructor for '{inductive_decl.name}' has too few parameters."
            )
        assignment = app(assignment, target_arg)
        cur_ty = whnf(instantiate_bvar(cur_ty.body, target_arg), manager)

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


def _apply_named_constructor(
    manager: ProofManager,
    *,
    inductive_name: str,
    constructor_name: str,
    tactic_name: str,
) -> None:
    """Apply a specific constructor of an expected inductive goal."""
    head_name, inductive_decl, ctors = _resolve_inductive_goal(manager, tactic_name)
    if head_name != inductive_name:
        if tactic_name in {"left", "right"}:
            raise TacticError(
                f"{tactic_name} failed: "
                + f"Goal is not a disjunction. Found head '{head_name}'."
            )
        if tactic_name == "split":
            raise TacticError(
                f"split failed: Goal is not a conjunction. Found head '{head_name}'."
            )
        raise TacticError(
            f"{tactic_name} failed: "
            + f"Goal head '{head_name}' does not match '{inductive_name}'."
        )

    if all(ctor.name != constructor_name for ctor in ctors):
        raise TacticError(
            f"{tactic_name} failed: "
            + f"'{constructor_name}' is not a constructor of '{inductive_name}'."
        )

    constructor = const_(constructor_name, env=manager.env())
    _apply_constructor(manager, constructor, inductive_decl)


@catch_core_error
@requires_active_goal
def constructor(manager: ProofManager, index: int | None = None) -> None:
    """Apply a matching constructor, or the constructor at the given index."""
    head_name, inductive_decl, ctors = _resolve_inductive_goal(manager, "constructor")
    env = manager.env()

    if index is not None:
        if not (1 <= index <= len(ctors)):
            raise TacticError(
                f"Invalid constructor index {index} for '{head_name}'. "
                + f"Expected 1..{len(ctors)}."
            )
        target_name = ctors[index - 1].name
        _apply_constructor(manager, const_(target_name, env=env), inductive_decl)
        return

    matched_constructor_const: EConst | None = None
    for ctor_decl in ctors:
        ctor = const_(ctor_decl.name, env=env)
        c_type = whnf(infer(ctor, manager), manager)
        c_conclusion = c_type
        while isinstance(c_conclusion, EPi):
            c_conclusion = whnf(c_conclusion.body, manager)
        if expr_head_name(c_conclusion) == head_name:
            matched_constructor_const = ctor
            break

    if matched_constructor_const is None:
        raise TacticError(
            f"No constructor of '{head_name}' matches the goal structure."
        )

    _apply_constructor(manager, matched_constructor_const, inductive_decl)


@catch_core_error
@requires_active_goal
def left(manager: ProofManager) -> None:
    """Prove an `Or` goal by selecting the left constructor (`Or.inl`)."""
    _apply_named_constructor(
        manager,
        inductive_name=OR_SPEC.name,
        constructor_name=OR_SPEC.constructors[0][0],
        tactic_name="left",
    )


@catch_core_error
@requires_active_goal
def right(manager: ProofManager) -> None:
    """Prove an `Or` goal by selecting the right constructor (`Or.inr`)."""
    _apply_named_constructor(
        manager,
        inductive_name=OR_SPEC.name,
        constructor_name=OR_SPEC.constructors[1][0],
        tactic_name="right",
    )


@catch_core_error
@requires_active_goal
def split(manager: ProofManager) -> None:
    """Prove an `And` goal by applying `And.intro`."""
    _apply_named_constructor(
        manager,
        inductive_name=AND_SPEC.name,
        constructor_name=AND_SPEC.constructors[0][0],
        tactic_name="split",
    )
