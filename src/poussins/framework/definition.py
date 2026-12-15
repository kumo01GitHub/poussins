"""Definition in the framework."""
from __future__ import annotations

from dataclasses import dataclass

from .._core import (
    DefinitionSpec,
    Environment,
    Expr,
    declare_definition,
)


@dataclass(frozen=True, init=False)
class Definition:
    """Represent a definition in the framework."""

    name: str
    type: Expr
    value: Expr
    is_opaque: bool

    def __init__(
        self,
        name: str,
        type_: Expr,
        value: Expr,
        is_opaque: bool = False,
    ) -> None:
        """Create a definition."""
        object.__setattr__(self, "name", name)
        object.__setattr__(self, "type", type_)
        object.__setattr__(self, "value", value)
        object.__setattr__(self, "is_opaque", is_opaque)

    @staticmethod
    def to_expr(value: Definition | Expr) -> Expr:
        """Return the underlying expression."""
        return value.value if isinstance(value, Definition) else value

    def declare(self, env: Environment) -> None:
        """Declare the definition in the environment."""
        declare_definition(
            env,
            DefinitionSpec(
                name=self.name,
                ty=self.type,
                value=self.value,
                is_opaque=self.is_opaque,
            ),
        )
