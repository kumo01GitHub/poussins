"""List: public-facing list-value DSL."""

from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, override

from ...core import Expr, app, const_
from ...library import LIST_SPEC
from ..environment import _current_env
from ..inductive import Inductive, inductive_type


@dataclass(frozen=True, init=False)
@inductive_type(spec=LIST_SPEC)
class List(Inductive):
    """Immutable wrapper for list expressions."""

    NIL_IDX: ClassVar[int] = 0
    CONS_IDX: ClassVar[int] = 1

    def __class_getitem__(cls, item: type[Inductive] | Expr) -> type[List]:
        """Return a new class representing a list of the given item type."""
        elem_expr = (
            item.type_ref()
            if isinstance(item, type) and issubclass(item, Inductive)
            else item
        )
        universe_levels = Inductive.universe_levels_for((item,))

        @dataclass(frozen=True, init=False)
        class BoundList(cls):
            @override
            @classmethod
            def type_ref(cls) -> Expr:
                env = cls.env()
                return app(
                    const_(
                        LIST_SPEC.name,
                        env=env if env is not None else _current_env.get(),
                        univ_levels=universe_levels,
                    ),
                    elem_expr,
                )

            @classmethod
            def nil(cls) -> BoundList:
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
                head: Inductive | Expr,
                tail: BoundList | Expr,
            ) -> BoundList:
                env = cls.env()
                return cls(
                    app(
                        const_(
                            cls.constructor_name(cls.CONS_IDX),
                            env=env if env is not None else _current_env.get(),
                            univ_levels=universe_levels,
                        ),
                        elem_expr,
                        cls.to_expr(head),
                        cls.to_expr(tail),
                    )
                )

        return BoundList
