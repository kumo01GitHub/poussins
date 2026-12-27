"""Mixin class providing method-style tactic access for Theorems."""
from __future__ import annotations

import contextvars
import functools
import logging
from abc import ABC
from collections.abc import Callable
from logging import Logger
from typing import Concatenate, Final

from ..core import Expr, ProofManager, const_, var
from ..tactics import (
    CasesPatterns,
    RCasesPattern,
    apply,
    assumption,
    cases,
    change,
    clear,
    constructor,
    contradiction,
    dsimp,
    exact,
    exfalso,
    exists,
    have,
    induction,
    intro,
    intros,
    left,
    obtain,
    rcases,
    refine,
    reflexivity,
    revert,
    rewrite,
    rfl,
    right,
    rw,
    simpl,
    specialize,
    split,
    suffices,
    symm,
    symmetry,
    trans,
    transitivity,
    unfold,
    use,
)
from .inductive import Inductive
from .prop import Prop

type ExprLike = Expr | Prop | Inductive | str

# Innermost open transaction id per ProofManager (by identity), for the
# current execution context. A nested tactic call passes the id as the
# parent, making the nesting explicit to the session; a tactic on a
# different manager starts its own outermost transaction.
_current_transaction_ids: contextvars.ContextVar[dict[int, int] | None] = (
    contextvars.ContextVar("poussins_transaction_ids", default=None)
)


def log_tactic[**TacticParams](
    func: Callable[Concatenate[TacticMixin, TacticParams], None],
) -> Callable[Concatenate[TacticMixin, TacticParams], None]:
    """Run a tactic method as one transaction, with execution logging.

    One tactic execution appends exactly one history entry on success, and
    leaves the proof state unchanged on failure, however many manager
    transitions the tactic performs internally. Nested tactic method calls
    nest as savepoints inside the outermost transaction.
    """

    @functools.wraps(func)
    def wrapper(
        self: TacticMixin,
        *args: TacticParams.args,
        **kwargs: TacticParams.kwargs,
    ) -> None:
        self.logger.debug(
            "Executing %s(args=%r, kwargs=%r)",
            func.__name__,
            args,
            kwargs,
        )
        transaction_ids = dict(_current_transaction_ids.get() or {})
        parent_transaction_id = transaction_ids.get(id(self.manager))
        transaction_id = self.manager.begin(parent_transaction_id)
        transaction_ids[id(self.manager)] = transaction_id
        reset = _current_transaction_ids.set(transaction_ids)
        try:
            try:
                result = func(self, *args, **kwargs)
            except BaseException:
                self.manager.rollback(transaction_id)
                raise
            self.manager.commit(transaction_id)
        finally:
            _current_transaction_ids.reset(reset)
        if self.logger.isEnabledFor(logging.INFO):
            current_goal = self.manager.current_goal()
            if current_goal is None:
                self.logger.info("After '%s': closed", func.__name__)
            else:
                self.logger.info(
                    "After '%s' %s: %s",
                    func.__name__,
                    current_goal.id,
                    current_goal,
                )
        return result

    return wrapper


class TacticMixin(ABC):
    """Mixin class providing method-style tactic access for Theorems."""

    manager: Final[ProofManager]
    logger: Final[Logger]

    def __init__(self, manager: ProofManager, logger: Logger) -> None:
        """Initialize the TacticMixin with a logger and proof manager."""
        self.manager = manager
        self.logger = logger

    @property
    def is_closed(self) -> bool:
        """Return whether the proof has no remaining goals."""
        return self.manager.is_closed()

    def undo(self) -> None:
        """Revert the proof to the previous state."""
        self.manager.undo()

    def _to_expr(self, term: ExprLike) -> Expr:
        if isinstance(term, Expr):
            return term
        elif isinstance(term, Prop):
            return Prop.to_expr(term)
        elif isinstance(term, Inductive):
            return Inductive.to_expr(term)
        elif isinstance(term, str):
            current_goal = self.manager.current_goal()
            if current_goal is None:
                raise ValueError(
                    f"Cannot convert string '{term}' to expression: "
                    + "No active goal to resolve local context."
                )
            elif current_goal.has_local_hypothesis(term):
                return var(term)
            else:
                env = self.manager.env()
                if env.has(term):
                    return const_(term, env=env)
            raise ValueError(
                f"Cannot convert string '{term}' to expression: "
                + "Not a local hypothesis or declared constant."
            )
        raise TypeError(f"Unsupported expression-like term: {type(term)}")

    # ------------------------------------------------------------------ #
    #  1. Forward Reasoning & Context
    # ------------------------------------------------------------------ #
    @log_tactic
    def intro(self, as_: str) -> None:
        """Introduce a hypothesis with the given name into the local context."""
        intro(self.manager, as_)

    @log_tactic
    def intros(self, as_: list[str]) -> None:
        """Introduce multiple hypotheses into the local context."""
        intros(self.manager, as_)

    @log_tactic
    def have(self, as_: str, type_: ExprLike) -> None:
        """Introduce an intermediate assertion (have h : P)."""
        have(self.manager, as_, self._to_expr(type_))

    @log_tactic
    def obtain(self, pattern: RCasesPattern, via: ExprLike) -> None:
        """Introduce a new witness and immediately destructure it using rcases."""
        obtain(self.manager, pattern, self._to_expr(via))

    @log_tactic
    def specialize(self, at: str, via: ExprLike) -> None:
        """Specialize a hypothesis in the local context with an argument."""
        specialize(self.manager, at, self._to_expr(via))

    @log_tactic
    def revert(self, at: str | list[str]) -> None:
        """Revert one or more hypotheses from the local context back into the goal."""
        revert(self.manager, at)

    @log_tactic
    def clear(self, at: str) -> None:
        """Remove a local hypothesis from the current goal context."""
        clear(self.manager, at)

    # ------------------------------------------------------------------
    # 2. Backward Reasoning & Goal Reduction
    # ------------------------------------------------------------------

    @log_tactic
    def apply(self, via: ExprLike) -> None:
        """Apply a theorem, hypothesis, or expression to the current goal."""
        apply(self.manager, self._to_expr(via))

    @log_tactic
    def exact(self, via: ExprLike) -> None:
        """Close the current goal with the given expression."""
        exact(self.manager, self._to_expr(via))

    @log_tactic
    def refine(self, expr: Expr) -> None:
        """Refine current goal using an expression that may contain metavariables."""
        refine(self.manager, expr)

    @log_tactic
    def assumption(self) -> None:
        """Solve the current goal using a matching hypothesis."""
        assumption(self.manager)

    @log_tactic
    def suffices(self, as_: str, type_: ExprLike) -> None:
        """Introduce an intermediate assertion (suffices h : P)."""
        suffices(self.manager, as_, self._to_expr(type_))

    @log_tactic
    def constructor(self, index: int | None = None) -> None:
        """Apply an inductive constructor to the current goal."""
        constructor(self.manager, index)

    @log_tactic
    def left(self) -> None:
        """Select the left branch of a disjunction goal."""
        left(self.manager)

    @log_tactic
    def right(self) -> None:
        """Select the right branch of a disjunction goal."""
        right(self.manager)

    @log_tactic
    def split(self) -> None:
        """Split a conjunction goal into two subgoals."""
        split(self.manager)

    @log_tactic
    def use(self, via: ExprLike) -> None:
        """Refine the current goal of the form `Exists A P` by providing a witness."""
        use(self.manager, self._to_expr(via))

    @log_tactic
    def exists(self, via: ExprLike) -> None:
        """Refine the current goal of the form `Exists A P` by providing a witness."""
        exists(self.manager, self._to_expr(via))

    # ------------------------------------------------------------------
    # 3. Destructuring & Case Analysis
    # ------------------------------------------------------------------

    @log_tactic
    def cases(self, at: str, with_: CasesPatterns = None) -> None:
        """Case-split on an inductive hypothesis."""
        cases(self.manager, at, with_)

    @log_tactic
    def rcases(self, at, with_: RCasesPattern) -> None:
        """Destruct a hypothesis recursively using a nested pattern structure."""
        rcases(self.manager, at, with_)

    @log_tactic
    def induction(self, at: str) -> None:
        """Perform induction on a hypothesis in the local context."""
        induction(self.manager, at)

    # ------------------------------------------------------------------
    # 4. Equality, Reduction & Unfolding
    # ------------------------------------------------------------------

    @log_tactic
    def reflexivity(self) -> None:
        """Solve the current goal if it is an equality of definitionally equal terms."""
        reflexivity(self.manager)

    @log_tactic
    def rfl(self) -> None:
        """Solve the current goal if it is an equality of definitionally equal terms."""
        rfl(self.manager)

    @log_tactic
    def symmetry(self) -> None:
        """Swap the left and right sides of an equality goal."""
        symmetry(self.manager)

    @log_tactic
    def symm(self) -> None:
        """Swap the left and right sides of an equality goal."""
        symm(self.manager)

    @log_tactic
    def transitivity(self, via: ExprLike) -> None:
        """Split an equality goal into two subgoals using a middle term."""
        transitivity(self.manager, self._to_expr(via))

    @log_tactic
    def trans(self, via: ExprLike) -> None:
        """Split an equality goal into two subgoals using a middle term."""
        trans(self.manager, self._to_expr(via))

    @log_tactic
    def rewrite(
        self,
        via: ExprLike,
        *,
        symm: bool = False,
        at: str | None = None,
        on: ExprLike | None = None,
    ) -> None:
        """Rewrite occurrences of LHS with RHS in current goal using hypothesis."""
        rewrite(
            self.manager,
            self._to_expr(via),
            symm,
            at,
            self._to_expr(on) if on is not None else None,
        )

    @log_tactic
    def rw(
        self,
        via: ExprLike,
        *,
        symm: bool = False,
        at: str | None = None,
        on: ExprLike | None = None,
    ) -> None:
        """Rewrite occurrences of LHS with RHS in current goal using hypothesis."""
        rw(
            self.manager,
            self._to_expr(via),
            symm,
            at,
            self._to_expr(on) if on is not None else None,
        )

    @log_tactic
    def unfold(self, def_name: str, *, at: str | None = None) -> None:
        """Unfold a specific definition in the current goal or hypothesis."""
        unfold(self.manager, def_name, at)

    @log_tactic
    def simpl(
        self,
        *,
        at: str | None = None,
        unfolding: set[str] | None = None,
    ) -> None:
        """Simplify the current goal using definitional unfolding."""
        simpl(self.manager, at, unfolding)

    @log_tactic
    def dsimp(
        self,
        *,
        at: str | None = None,
        unfolding: set[str] | None = None,
    ) -> None:
        """Definitional simplify without expanding unnecessary definitions."""
        dsimp(self.manager, at, unfolding)

    @log_tactic
    def change(self, via: ExprLike, *, at: str | None = None) -> None:
        """Replace the current goal with a definitionally equal expression."""
        change(self.manager, self._to_expr(via), at)

    # ------------------------------------------------------------------
    # 5. Automation, Contradiction & Decision
    # ------------------------------------------------------------------

    @log_tactic
    def exfalso(self) -> None:
        """Switch the current goal to False."""
        exfalso(self.manager)

    @log_tactic
    def contradiction(self) -> None:
        """Close the current goal if local hypotheses contain a contradiction."""
        contradiction(self.manager)
