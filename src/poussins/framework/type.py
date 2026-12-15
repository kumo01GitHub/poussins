"""Type expression wrapper."""
from __future__ import annotations

from dataclasses import dataclass
from typing import override

from .._core import SORT_TYPE, Expr, UnivLevel, sort, univ_level, var
from .bound_var import BindableMixin


@dataclass(frozen=True, init=False)
class Type(BindableMixin):
    """Immutable wrapper for type expressions."""

    value: Expr
    level: UnivLevel

    def __init__(
        self,
        value: Expr | str,
        level: UnivLevel | int | str = SORT_TYPE.level,
    ) -> None:
        """Initialize a type expression."""
        object.__setattr__(
            self,
            "value",
            value if isinstance(value, Expr) else var(value),
        )
        object.__setattr__(self, "level", univ_level(level))

    @property
    @override
    def bound_type(self) -> Expr:
        """Return the type of the bound variable."""
        return sort(self.level)

    @property
    @override
    def bound_value(self) -> Expr:
        """Return the value of the bound variable."""
        return self.value
