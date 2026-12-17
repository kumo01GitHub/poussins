"""Revert one or more hypotheses from the local context back into the goal."""
from __future__ import annotations

from ..core import (
    Expr,
    LocalDecl,
    ProofManager,
    app,
    occurs_in_fvar,
    pi,
    subgoal,
    var,
)
from ..errors import TacticError
from .helpers import (
    catch_core_error,
    require_current_goal,
    requires_active_goal,
)


@catch_core_error
@requires_active_goal
def revert(manager: ProofManager, hyp_names: str | list[str]) -> None:
    """Revert one or more hypotheses from the local context back into the goal."""
    targets = [hyp_names] if isinstance(hyp_names, str) else list(hyp_names)
    if not targets:
        raise TacticError("No hypothesis names provided.")

    current_goal = require_current_goal(manager, tactic_name="revert")
    working_context: list[LocalDecl] = list(current_goal.local_context)
    reverted_binders: list[tuple[str, Expr]] = []
    reverted_args: list[Expr] = []

    for hyp_name in targets:
        hyp_idx = next(
            (
                i
                for i in range(len(working_context) - 1, -1, -1)
                if working_context[i].is_hypothesis()
                and working_context[i].name == hyp_name
            ),
            None,
        )
        if hyp_idx is None:
            raise TacticError(
                f"Hypothesis '{hyp_name}' not found in local context."
            )

        trailing = working_context[hyp_idx + 1 :]
        if any(decl.name == hyp_name for decl in trailing):
            raise TacticError(
                f"Cannot revert '{hyp_name}' because it is shadowed by "
                "a later declaration."
            )

        for decl in trailing:
            if occurs_in_fvar(hyp_name, decl.ty) or (
                decl.value is not None and occurs_in_fvar(hyp_name, decl.value)
            ):
                raise TacticError(
                    f"Cannot revert '{hyp_name}' because '{decl.name}' depends on it."
                )

        hyp_decl = working_context[hyp_idx]
        working_context = [*working_context[:hyp_idx], *trailing]
        reverted_binders.append((hyp_name, hyp_decl.ty))
        reverted_args.append(var(hyp_name))

    new_statement = pi(list(reversed(reverted_binders)), current_goal.statement)
    new_goal, mvar = subgoal(new_statement, local_context=working_context)
    manager.refine_goal(app(mvar, *reverted_args), [new_goal])
