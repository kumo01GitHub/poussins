"""Theorem, Lemma, Example: proof-carrying DSL objects."""
from __future__ import annotations

from typing import Final
from uuid import uuid4

from ..core import (
    Environment,
    Expr,
    ProofManager,
    TheoremSpec,
    declare_theorem,
    environment,
)
from ..errors import FrameworkError
from ..utils.logging import get_logger
from .prop import Prop
from .tactic_mixin import TacticMixin


class Theorem(TacticMixin):
    """A named proposition together with an interactive proof session."""

    def __init__(
        self,
        name: str,
        statement: Prop | Expr,
        env: Environment,
    ) -> None:
        """Create a theorem."""
        self.name: Final[str] = name
        self.statement: Final[Expr] = Prop.to_expr(statement)
        self.env: Final[Environment] = env

        logger = get_logger(__name__)
        TacticMixin.__init__(
            self,
            manager=ProofManager(self.statement, self.env),
            logger=logger,
        )

        self.logger.info(
            "Started theorem=%s statement=%s",
            self.name,
            self.statement,
        )

    def qed(self) -> None:
        """Qualify the theorem.

        Verify that the proof is closed, extract the final proof term,
        and register it into the environment.
        """
        if not self.is_closed:
            raise FrameworkError(
                f"Theorem '{self.name}' cannot be closed: The proof is not finished."
            )
        term = self.manager.current_term()
        if term is None:
            raise FrameworkError(
                f"Theorem '{self.name}' internal error: "
                + "Failed to extract a valid proof term."
            )
        declare_theorem(
            self.env,
            TheoremSpec(
                name=self.name,
                ty=self.statement,
                value=term,
            ),
        )
        self.logger.info(
            "Proved theorem=%s statement=%s term=%s",
            self.name,
            self.statement,
            term,
        )


# Stylistic aliases for Theorem.
Lemma = Theorem
Proposition = Theorem
Corollary = Theorem
Fact = Theorem
Remark = Theorem
Property = Theorem


class Example(Theorem):
    """An anonymous proof for exploration or testing.

    Like Theorem but without a name and without registering to Environment.
    """

    def __init__(
        self,
        statement: Prop | Expr,
        env: Environment,
    ) -> None:
        """Create an anonymous theorem."""
        Theorem.__init__(
            self,
            name=f"__example:{uuid4()}__",
            statement=statement,
            env=environment(base=env),
        )
