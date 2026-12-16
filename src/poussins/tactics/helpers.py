"""Shared helpers for tactic implementations."""

from __future__ import annotations

import uuid
from collections.abc import Callable
from functools import wraps
from typing import Concatenate

from ..core import (
    CoreError,
    EConst,
    ESort,
    Expr,
    Goal,
    ProofManager,
    UnivLevel,
    decompose_app,
    decompose_pi,
    infer,
    whnf,
)
from ..errors import TacticError
from ..library import EQ_SPEC


def require_current_goal(
    manager: ProofManager,
    *,
    tactic_name: str | None = None,
) -> Goal:
    """Return the current goal, or raise a tactic error when none is active."""
    msg = "No active goals remain."
    if tactic_name is not None:
        msg = f"{tactic_name} failed: No active goals remain."
    if manager.is_closed():
        raise TacticError(msg)
    current_goal = manager.current_goal()
    if current_goal is None:
        raise TacticError(msg)
    return current_goal


def requires_active_goal[**P, R](
    func: Callable[Concatenate[ProofManager, P], R],
) -> Callable[Concatenate[ProofManager, P], R]:
    """Require that the tactic has an active goal before executing the function."""

    @wraps(func)
    def wrapper(manager: ProofManager, *args: P.args, **kwargs: P.kwargs) -> R:
        require_current_goal(manager, tactic_name=func.__name__)
        return func(manager, *args, **kwargs)

    return wrapper


def catch_core_error[**P, R](func: Callable[P, R]) -> Callable[P, R]:
    """Catch `CoreError` from `_core` calls and re-raise it as `TacticError`."""

    @wraps(func)
    def wrapper(*args: P.args, **kwargs: P.kwargs) -> R:
        try:
            return func(*args, **kwargs)
        except CoreError as e:
            raise TacticError(str(e)) from e

    return wrapper


def generate_local_name(
    base: str,
    goal: Goal | None,
    used_names: set[str] | None = None,
) -> str:
    """Generate a non-colliding name for a goal's local context."""
    existing = {decl.name for decl in goal.local_context} if goal is not None else set()
    if used_names:
        existing |= used_names
    candidate = base
    counter = 0
    while candidate in existing:
        counter += 1
        candidate = f"{base}{counter}"
    return candidate


def generate_unique_name(prefix: str) -> str:
    """Generate a globally unique identifier name for synthesized expressions."""
    return f"#{prefix}.{uuid.uuid4().hex[:8]}"


def head_name(expr: Expr) -> str | None:
    """Return the head constant name of an application chain, if any."""
    head, _ = decompose_app(expr)
    if not isinstance(head, EConst):
        return None
    return head.name


def infer_sort_level(expr: Expr, manager: ProofManager) -> UnivLevel:
    """Infer the universe level `u` of `expr`'s type (`expr : Sort u`)."""
    ty = whnf(infer(expr, manager), manager)
    if not isinstance(ty, ESort):
        raise TacticError(f"Expected a type (Sort), got {ty!r}")
    return ty.level


def parse_eq_app(expr: Expr) -> tuple[Expr, Expr, Expr] | None:
    """Decode `Eq A lhs rhs` when the expression has that shape."""
    head, args = decompose_app(expr)
    if not isinstance(head, EConst):
        return None
    binders, _ = decompose_pi(EQ_SPEC.ty)
    if head.name != EQ_SPEC.name or len(args) != len(binders):
        return None
    return args[0], args[1], args[2]
