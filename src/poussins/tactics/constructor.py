"""Tactic for applying inductive constructors."""

from __future__ import annotations

from .._core import (
    ConstructorDecl,
    EConst,
    EPi,
    InductiveDecl,
    ProofManager,
    const_,
    infer,
    whnf,
)
from ..errors import TacticError
from ..library import AND_IND_SPEC, OR_IND_SPEC
from .apply import apply
from .helpers import (
    catch_core_error,
    const_head_name,
    require_current_goal,
    requires_active_goal,
)


def _resolve_inductive_goal(
    manager: ProofManager,
    tactic_name: str,
) -> tuple[str, InductiveDecl, list[ConstructorDecl]]:
    """Resolve the goal's head inductive declaration and its constructors."""
    current_goal = require_current_goal(manager, tactic_name=tactic_name)
    goal_type = whnf(current_goal.statement, manager)
    head_name = const_head_name(goal_type)
    if head_name is None:
        raise TacticError(
            "Goal type head must be a constant, "
            + f"found {type(goal_type).__name__}: {goal_type}"
        )

    env = manager.env()
    inductive_decl = env.get(head_name)
    if not isinstance(inductive_decl, InductiveDecl):
        raise TacticError(f"'{head_name}' is not an inductive type.")

    ctors = env.get_ctors(head_name)
    if not ctors:
        raise TacticError(f"Inductive type '{head_name}' has no constructors.")

    return head_name, inductive_decl, ctors


def _apply_named_constructor(
    manager: ProofManager,
    *,
    inductive_name: str,
    constructor_name: str,
    tactic_name: str,
) -> None:
    """Apply a specific constructor of an expected inductive goal."""
    head_name, _, ctors = _resolve_inductive_goal(manager, tactic_name)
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

    apply(manager, const_(constructor_name, env=manager.env()))


@catch_core_error
@requires_active_goal
def constructor(manager: ProofManager, index: int | None = None) -> None:
    """Apply a matching constructor, or the constructor at the given index."""
    head_name, _, ctors = _resolve_inductive_goal(manager, "constructor")
    env = manager.env()

    if index is not None:
        if not (1 <= index <= len(ctors)):
            raise TacticError(
                f"Invalid constructor index {index} for '{head_name}'. "
                + f"Expected 1..{len(ctors)}."
            )
        target_name = ctors[index - 1].name
        apply(manager, const_(target_name, env=env))
        return

    matched_constructor_const: EConst | None = None
    for ctor_decl in ctors:
        ctor = const_(ctor_decl.name, env=env)
        c_type = whnf(infer(ctor, manager), manager)
        c_conclusion = c_type
        while isinstance(c_conclusion, EPi):
            c_conclusion = whnf(c_conclusion.body, manager)
        if const_head_name(c_conclusion) == head_name:
            matched_constructor_const = ctor
            break

    if matched_constructor_const is None:
        raise TacticError(
            f"No constructor of '{head_name}' matches the goal structure."
        )

    apply(manager, matched_constructor_const)


@catch_core_error
@requires_active_goal
def left(manager: ProofManager) -> None:
    """Prove an `Or` goal by selecting the left constructor (`Or.inl`)."""
    _apply_named_constructor(
        manager,
        inductive_name=OR_IND_SPEC.name,
        constructor_name=OR_IND_SPEC.constructors[0][0],
        tactic_name="left",
    )


@catch_core_error
@requires_active_goal
def right(manager: ProofManager) -> None:
    """Prove an `Or` goal by selecting the right constructor (`Or.inr`)."""
    _apply_named_constructor(
        manager,
        inductive_name=OR_IND_SPEC.name,
        constructor_name=OR_IND_SPEC.constructors[1][0],
        tactic_name="right",
    )


@catch_core_error
@requires_active_goal
def split(manager: ProofManager) -> None:
    """Prove an `And` goal by applying `And.intro`."""
    _apply_named_constructor(
        manager,
        inductive_name=AND_IND_SPEC.name,
        constructor_name=AND_IND_SPEC.constructors[0][0],
        tactic_name="split",
    )
