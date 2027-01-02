"""Vector: public-facing length-indexed vector DSL."""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, override

from ...core import Expr, app, const_
from ...library import VECTOR_SPEC
from ..environment import _current_env
from ..inductive import Inductive, inductive_type


@dataclass(frozen=True, init=False)
@inductive_type(spec=VECTOR_SPEC)
class Vector(Inductive):
    """Immutable wrapper for length-indexed vector expressions."""

    NIL_IDX: ClassVar[int] = 0
    CONS_IDX: ClassVar[int] = 1

    def __class_getitem__(
        cls,
        item: tuple[type[Inductive] | Expr, Inductive | Expr],
    ) -> type[Vector]:
        """Return a new class representing a vector of given item type and length."""
        elem_item, length_item = item
        elem_expr = (
            elem_item.type_ref()
            if isinstance(elem_item, type) and issubclass(elem_item, Inductive)
            else elem_item
        )
        length_expr = cls.to_expr(length_item)
        universe_levels = Inductive.universe_levels_for((elem_item,))

        @dataclass(frozen=True, init=False)
        class BoundVector(cls):
            @override
            @classmethod
            def type_ref(cls) -> Expr:
                env = cls.env()
                return app(
                    const_(
                        VECTOR_SPEC.name,
                        env=env if env is not None else _current_env.get(),
                        univ_levels=universe_levels,
                    ),
                    elem_expr,
                    length_expr,
                )

            @classmethod
            def nil(cls) -> BoundVector:
                env = cls.env()
                return cls(
                    app(
                        const_(
                            cls.constructor_name(cls.NIL_IDX),
                            env=env if env is not None else _current_env.get(),
                            univ_levels=universe_levels,
                        ),
                        elem_expr,
                    )
                )

            @classmethod
            def cons(
                cls,
                length: Inductive | Expr,
                head: Inductive | Expr,
                tail: BoundVector | Expr,
            ) -> BoundVector:
                env = cls.env()
                return cls(
                    app(
                        const_(
                            cls.constructor_name(cls.CONS_IDX),
                            env=env if env is not None else _current_env.get(),
                            univ_levels=universe_levels,
                        ),
                        elem_expr,
                        cls.to_expr(length),
                        cls.to_expr(head),
                        cls.to_expr(tail),
                    )
                )

        return BoundVector
