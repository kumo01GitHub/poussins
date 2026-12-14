"""Tactic for removing a local hypothesis or binding from the current goal context."""
from __future__ import annotations

from .._core import (
    Expr,
    LocalDecl,
    ProofManager,
    collect_fvar_names,
    lam,
    let_,
    subgoal,
)
from ..errors import TacticError
from .helpers import catch_core_error, require_current_goal, requires_active_goal


def _decl_uses_fvar(decl: LocalDecl, name: str) -> bool:
    """Return True if `name` appears free in `decl.ty` or `decl.value`."""
    if name in collect_fvar_names(decl.ty):
        return True
    if decl.value is not None and name in collect_fvar_names(decl.value):
        return True
    return False


@catch_core_error
@requires_active_goal
def clear(manager: ProofManager, hyp_name: str) -> None:
    """Remove a local hypothesis or local binding from the current goal context."""
    current_goal = require_current_goal(manager, tactic_name="clear")
    ctx = current_goal.local_context

    hyp_idx = next(
        (i for i in range(len(ctx) - 1, -1, -1) if ctx[i].name == hyp_name),
        None,
    )
    if hyp_idx is None:
        raise TacticError(f"Hypothesis '{hyp_name}' not found in local context.")

    if hyp_name in collect_fvar_names(current_goal.statement):
        raise TacticError(
            f"Cannot clear '{hyp_name}' because it is still used in the target."
        )

    for i, decl in enumerate(ctx):
        if i != hyp_idx and _decl_uses_fvar(decl, hyp_name):
            raise TacticError(
                f"Cannot clear '{hyp_name}' because '{decl.name}' depends on it."
            )

    target_decl = ctx[hyp_idx]
    remaining_ctx = [decl for i, decl in enumerate(ctx) if i != hyp_idx]
    next_goal, mvar = subgoal(current_goal.statement, local_context=remaining_ctx)

    if target_decl.is_let() and target_decl.value is not None:
        assignment: Expr = let_(
            target_decl.name,
            target_decl.ty,
            target_decl.value,
            mvar,
        )
    else:
        assignment = lam([(target_decl.name, target_decl.ty)], mvar)

    manager.refine_goal(assignment, [next_goal])
