"""Inductive type expressions."""
from __future__ import annotations

from abc import ABC
from dataclasses import dataclass
from typing import ClassVar, cast, override

from ..core import (
    EConst,
    Environment,
    ESort,
    Expr,
    InductiveDecl,
    InductiveSpec,
    UnivLevel,
    app,
    const_,
    declare_inductive,
    decompose_app,
    decompose_pi,
    instantiate_univ_level,
    var,
)
from ..errors import FrameworkError
from ..library import EQ_SPEC
from .bound_var import BindableMixin
from .environment import _current_env


@dataclass(frozen=True)
class Inductive(BindableMixin, ABC):
    """Immutable wrapper for inductive type expressions."""

    SPEC: ClassVar[InductiveSpec | None] = None
    _env: ClassVar[Environment | None] = None

    value: Expr

    def __init__(self, value: Expr | str) -> None:
        """Initialize an inductive type."""
        if isinstance(value, Expr):
            object.__setattr__(self, "value", value)
        else:
            object.__setattr__(self, "value", var(value))

    @classmethod
    def _require_spec(cls) -> InductiveSpec:
        if cls.SPEC is None:
            raise FrameworkError(
                f"{cls.__name__} does not define SPEC. "
                + "Use a concrete Inductive subclass that defines SPEC, "
                + "or define one with @inductive_type."
            )
        return cls.SPEC

    @classmethod
    def declare(cls, env: Environment) -> None:
        """Declare the inductive type in the environment."""
        spec = cls._require_spec()
        declare_inductive(env, spec)
        cls._env = env

    @classmethod
    def env(cls) -> Environment | None:
        """Return the environment in which this inductive type is declared."""
        return getattr(cls, "_env", None)

    @staticmethod
    def to_expr(value: Inductive | Expr) -> Expr:
        """Return the underlying expression."""
        return value.value if isinstance(value, Inductive) else value

    @classmethod
    def spec(cls) -> InductiveSpec:
        """Return the inductive specification for this class."""
        return cls._require_spec()

    @classmethod
    def constructor_name(cls, index: int) -> str:
        """Return constructor name by index from this inductive spec."""
        return cls.spec().constructors[index][0]

    @classmethod
    def type_ref(cls) -> Expr:
        """Return the type expression of this inductive type."""
        env = cls.env()
        return const_(
            cls.spec().name,
            env=env if env is not None else _current_env.get(),
        )

    @classmethod
    def universe_level(cls) -> UnivLevel:
        """Return the instantiated universe of this inductive type."""
        _, tail = decompose_pi(cls.spec().ty)
        if not isinstance(tail, ESort):
            raise TypeError(
                f"Inductive result must be a sort, got {type(tail).__name__}."
            )

        head, _ = decompose_app(cls.type_ref())
        env = cls.env() or _current_env.get()
        decl = env.get(head.name) if isinstance(head, EConst) else None
        if not isinstance(decl, InductiveDecl):
            raise TypeError(f"Cannot resolve inductive universe for '{cls.__name__}'.")

        resolved = instantiate_univ_level(
            tail,
            decl.level_params,
            head.levels if isinstance(head, EConst) else [],
        )
        if not isinstance(resolved, ESort):
            raise TypeError(
                f"Instantiated inductive result must be a sort, got "
                f"{type(resolved).__name__}."
            )
        return resolved.level

    @staticmethod
    def universe_levels_for(
        items: tuple[type[Inductive] | Expr, ...],
    ) -> tuple[UnivLevel, ...] | None:
        """Resolve universes when every item is an inductive type class."""
        if not all(
            isinstance(item, type) and issubclass(item, Inductive) for item in items
        ):
            return None
        return tuple(
            cast(type[Inductive], item).universe_level() for item in items
        )

    @property
    def type(self) -> Expr:
        """Return the type expression of this inductive type instance."""
        return self.type_ref()

    @classmethod
    def eq(
        cls,
        left: Inductive | Expr,
        right: Inductive | Expr,
    ) -> Expr:
        """Return the equality proposition between two inductive values."""
        env = cls.env()
        eq_levels = [cls.universe_level()]
        return app(
            const_(
                EQ_SPEC.name,
                env=env if env is not None else _current_env.get(),
                univ_levels=eq_levels,
            ),
            cls.type_ref(),
            cls.to_expr(left),
            cls.to_expr(right),
        )

    @property
    @override
    def bound_type(self) -> Expr:
        """Return the type of the bound variable."""
        return self.type

    @property
    @override
    def bound_value(self) -> Expr:
        """Return the value of the bound variable."""
        return self.value


def inductive_type[T: Inductive](spec: InductiveSpec):
    """Define an inductive type class with the given specification."""

    def decorator(cls: type[T]) -> type[T]:
        cls.SPEC = spec
        cls._env = None
        return cls

    return decorator
