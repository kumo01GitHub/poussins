"""Option: public-facing optional-value DSL."""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, override

from ...core import Expr, app, const_
from ...library import OPTION_SPEC
from ..environment import _current_env
from ..inductive import Inductive, inductive_type


@dataclass(frozen=True, init=False)
@inductive_type(spec=OPTION_SPEC)
class Option(Inductive):
    """Immutable wrapper for optional-value expressions."""

    NONE_IDX: ClassVar[int] = 0
    SOME_IDX: ClassVar[int] = 1

    def __class_getitem__(cls, item: type[Inductive] | Expr) -> type[Option]:
        """Return a new class representing an option of the given item type."""
        elem_expr = (
            item.type_ref()
            if isinstance(item, type) and issubclass(item, Inductive)
            else item
        )
        universe_levels = Inductive.universe_levels_for((item,))

        @dataclass(frozen=True, init=False)
        class BoundOption(cls):
            @override
            @classmethod
            def type_ref(cls) -> Expr:
                env = cls.env()
                return app(
                    const_(
                        OPTION_SPEC.name,
                        env=env if env is not None else _current_env.get(),
                        univ_levels=universe_levels,
                    ),
                    elem_expr,
                )

            @classmethod
            def none(cls) -> BoundOption:
                env = cls.env()
                return cls(
                    app(
                        const_(
                            cls.constructor_name(cls.NONE_IDX),
                            env=env if env is not None else _current_env.get(),
                            univ_levels=universe_levels,
                        ),
                        elem_expr,
                    )
                )

            @classmethod
            def some(cls, value: Inductive | Expr) -> BoundOption:
                env = cls.env()
                return cls(
                    app(
                        const_(
                            cls.constructor_name(cls.SOME_IDX),
                            env=env if env is not None else _current_env.get(),
                            univ_levels=universe_levels,
                        ),
                        elem_expr,
                        cls.to_expr(value),
                    )
                )

        return BoundOption
