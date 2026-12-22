"""Theorem, Lemma, Example: proof-carrying DSL objects."""
from __future__ import annotations

from typing import Final
from uuid import uuid4

from ..core import (
    AdmittedSpec,
    Environment,
    Expr,
    ProofManager,
    TheoremSpec,
    declare_admitted,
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
        self._admitted = False

        logger = get_logger(__name__)
        TacticMixin.__init__(
            self,
            manager=ProofManager(self.statement, self.env),
            logger=logger,
        )

        self.logger.info(
            "Starting proof '%s': %s",
            self.name,
            self.statement,
        )

    def qed(self) -> None:
        """Qualify the theorem.

        Verify that the proof is closed, extract the final proof term,
        and register it into the environment.
        """
        if self._admitted:
            raise FrameworkError(
                f"Theorem '{self.name}' was admitted and cannot be proved "
                + "in the same session; complete the proof in the source "
                + "and rerun."
            )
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
            "Theorem '%s' is proved: %s",
            self.name,
            term,
        )

    def admit(self) -> None:
        """Admit the theorem without a proof.

        Register the statement as an admitted (unproven) declaration and
        end the proof session, like Coq's ``Admitted``. Downstream proofs
        may use the name, and ``env.assumptions(...)`` reports the
        dependence. There is no resume: to complete the proof, edit the
        source and rerun.
        """
        if self._admitted:
            raise FrameworkError(f"Theorem '{self.name}' is already admitted.")
        if self.is_closed:
            raise FrameworkError(
                f"Theorem '{self.name}' is already proved; use qed() instead."
            )
        declare_admitted(
            self.env,
            AdmittedSpec(name=self.name, ty=self.statement),
        )
        self._admitted = True
        self.logger.info(
            "Theorem '%s' is admitted (unproven): %s",
            self.name,
            self.statement,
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

    def admit(self) -> None:
        """Reject admitting an anonymous example."""
        raise FrameworkError(
            "Example cannot be admitted: it has no name to register. "
            + "Use Theorem for a statement you want to admit."
        )
