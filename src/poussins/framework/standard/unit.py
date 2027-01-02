"""Unit: public-facing unit-value DSL."""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar

from ...core import const_
from ...library import UNIT_SPEC
from ..environment import _current_env
from ..inductive import Inductive, inductive_type


@dataclass(frozen=True, init=False)
@inductive_type(spec=UNIT_SPEC)
class Unit(Inductive):
    """Immutable wrapper for unit expressions."""

    UNIT_IDX: ClassVar[int] = 0

    @classmethod
    def unit(cls) -> Unit:
        """Construct the unique unit value."""
        env = cls.env()
        return cls(
            const_(
                cls.constructor_name(cls.UNIT_IDX),
                env=env if env is not None else _current_env.get(),
            )
        )
