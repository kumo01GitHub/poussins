"""Introduce a hypothesis by destructing a proof term according to a pattern."""
from __future__ import annotations

from .._core import EFVar, Expr, ProofManager, infer
from .cases import RCasesPattern, rcases
from .exact import exact
from .have import have
from .helpers import (
    catch_core_error,
    generate_local_name,
    require_current_goal,
    requires_active_goal,
)


@catch_core_error
@requires_active_goal
def obtain(
    manager: ProofManager,
    pattern: RCasesPattern,
    term: Expr,
) -> None:
    """Introduce a hypothesis by destructing a proof term according to a pattern."""
    if isinstance(term, EFVar):
        rcases(manager, hyp_name=term.name, pattern=pattern)
        return

    current_goal = require_current_goal(manager, tactic_name="obtain")
    name = generate_local_name("_obtain", current_goal)
    inferred_type = infer(term, manager)

    have(manager, name=name, term=inferred_type)
    exact(manager, term)
    rcases(manager, hyp_name=name, pattern=pattern)
