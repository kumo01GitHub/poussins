"""Tactics for simplifying expressions in the current goal or hypothesis."""
from __future__ import annotations

from collections.abc import Collection

from .._core import (
    DefinitionDecl,
    EApp,
    EConst,
    ELam,
    ELet,
    EPi,
    Expr,
    ProofManager,
    app,
    instantiate_bvar,
    instantiate_univ_level,
    lam,
    let_,
    normalize,
    pi,
    var,
)
from ..errors import TacticError
from .helpers import (
    catch_core_error,
    generate_unique_name,
    require_current_goal,
    requires_active_goal,
)


def _unfold_definition(expr: Expr, decl: DefinitionDecl) -> Expr:
    """Replace occurrences of `decl` with its universe-instantiated value."""
    if isinstance(expr, EConst) and expr.name == decl.name:
        return instantiate_univ_level(decl.value, decl.level_params, expr.levels)
    if isinstance(expr, EApp):
        return app(
            _unfold_definition(expr.f, decl),
            _unfold_definition(expr.arg, decl),
        )
    if isinstance(expr, ELam):
        fresh = generate_unique_name("unfold.lam")
        dom = _unfold_definition(expr.t, decl)
        opened = instantiate_bvar(expr.body, var(fresh))
        return lam([(fresh, dom)], _unfold_definition(opened, decl))
    if isinstance(expr, EPi):
        fresh = generate_unique_name("unfold.pi")
        dom = _unfold_definition(expr.t, decl)
        opened = instantiate_bvar(expr.body, var(fresh))
        return pi([(fresh, dom)], _unfold_definition(opened, decl))
    if isinstance(expr, ELet):
        fresh = generate_unique_name("unfold.let")
        ty = _unfold_definition(expr.t, decl)
        val = _unfold_definition(expr.value, decl)
        opened = instantiate_bvar(expr.body, var(fresh))
        return let_(fresh, ty, val, _unfold_definition(opened, decl))
    return expr


def _run_simpl(
    manager: ProofManager,
    tactic_name: str,
    hyp_name: str | None = None,
    unfolding: Collection[str] | None = None,
) -> None:
    current_goal = require_current_goal(manager, tactic_name=tactic_name)
    allowed = list(unfolding) if unfolding is not None else None

    if hyp_name is None:
        target_expr = current_goal.statement
    else:
        target_expr = current_goal.get_local_hypothesis(hyp_name)
        if target_expr is None:
            raise TacticError(f"Hypothesis '{hyp_name}' not found.")

    new_expr = normalize(target_expr, manager, unfolding=allowed)
    if new_expr == target_expr:
        location = f"hypothesis '{hyp_name}'" if hyp_name is not None else "goal"
        raise TacticError(f"{tactic_name} made no progress on {location}.")

    if hyp_name is None:
        manager.change_goal(new_expr)
    else:
        manager.change_hypothesis(hyp_name, new_expr)


@catch_core_error
@requires_active_goal
def simpl(
    manager: ProofManager,
    hyp_name: str | None = None,
    unfolding: Collection[str] | None = None,
) -> None:
    """Simplify the current goal or a local hypothesis by fully evaluating its terms."""
    _run_simpl(manager, tactic_name="simpl", hyp_name=hyp_name, unfolding=unfolding)


@catch_core_error
@requires_active_goal
def dsimp(
    manager: ProofManager,
    hyp_name: str | None = None,
    unfolding: Collection[str] | None = None,
) -> None:
    """Definitional simplify without expanding unnecessary definitions."""
    _run_simpl(
        manager,
        tactic_name="dsimp",
        hyp_name=hyp_name,
        unfolding=unfolding if unfolding is not None else (),
    )


@catch_core_error
@requires_active_goal
def unfold(
    manager: ProofManager,
    def_name: str,
    hyp_name: str | None = None,
) -> None:
    """Unfold a specific definition without evaluation."""
    current_goal = require_current_goal(manager, tactic_name="unfold")
    decl = manager.env().get(def_name)
    if not isinstance(decl, DefinitionDecl):
        raise TacticError(f"'{def_name}' is not a valid definition in the environment.")

    if hyp_name is None:
        target_expr = current_goal.statement
    else:
        target_expr = current_goal.get_local_hypothesis(hyp_name)
        if target_expr is None:
            raise TacticError(f"Hypothesis '{hyp_name}' not found.")

    new_expr = _unfold_definition(target_expr, decl)
    if new_expr == target_expr:
        raise TacticError(f"Did not find occurrences of definition '{def_name}'.")

    if hyp_name is None:
        manager.change_goal(new_expr)
    else:
        manager.change_hypothesis(hyp_name, new_expr)
