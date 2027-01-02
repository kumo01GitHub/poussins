"""Fin: public-facing finite-index DSL."""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, override

from ...core import Expr, app, const_
from ...library import FIN_SPEC
from ..environment import _current_env
from ..inductive import Inductive, inductive_type


@dataclass(frozen=True, init=False)
@inductive_type(spec=FIN_SPEC)
class Fin(Inductive):
    """Immutable wrapper for finite-index expressions."""

    ZERO_IDX: ClassVar[int] = 0
    SUCC_IDX: ClassVar[int] = 1

    def __class_getitem__(cls, item: Inductive | Expr) -> type[Fin]:
        """Return a new class representing Fin of given index."""
        index_expr = cls.to_expr(item)

        @dataclass(frozen=True, init=False)
        class BoundFin(cls):
            @override
            @classmethod
            def type_ref(cls) -> Expr:
                return app(Fin.type_ref(), index_expr)

            @classmethod
            def zero(cls) -> BoundFin:
                env = cls.env()
                return cls(
                    app(
                        const_(
                            cls.constructor_name(cls.ZERO_IDX),
                            env=env if env is not None else _current_env.get(),
                        ),
                        index_expr,
                    )
                )

            @classmethod
            def succ(cls, value: Inductive | Expr) -> BoundFin:
                env = cls.env()
                return cls(
                    app(
                        const_(
                            cls.constructor_name(cls.SUCC_IDX),
                            env=env if env is not None else _current_env.get(),
                        ),
                        index_expr,
                        cls.to_expr(value),
                    )
                )

        return BoundFin
