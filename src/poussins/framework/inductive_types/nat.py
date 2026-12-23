"""Nat: public-facing natural number DSL.

This wraps the internal Expr AST for natural numbers so proofs can be written
in a more ergonomic way.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar

from ..._core import _nat_prim
from ...core import Expr, app, const_
from ...library import (
    NAT_ADD_SPEC,
    NAT_DIV_SPEC,
    NAT_MOD_SPEC,
    NAT_MUL_SPEC,
    NAT_SPEC,
    NAT_SUB_SPEC,
)
from ..environment import STANDARD_ENV
from ..inductive import Inductive, inductive_type


@dataclass(frozen=True, init=False)
@inductive_type(spec=NAT_SPEC)
class Nat(Inductive):
    """Immutable wrapper for natural number expressions."""

    ZERO_IDX: ClassVar[int] = 0
    SUCC_IDX: ClassVar[int] = 1

    def __init__(self, value: int | Expr | str) -> None:
        """Initialize a natural number.

        A Python ``int`` becomes a primitive ``Nat`` value, which the
        kernel only types in an environment where ``Nat`` was
        registered as primitive through the Nat bundle (as in the
        standard environment). A string is a variable.
        """
        if isinstance(value, bool):
            raise TypeError("Nat does not accept bool.")
        if isinstance(value, int):
            if value < 0:
                raise ValueError("Natural numbers must be non-negative.")
            if value > 2**64 - 1:
                raise ValueError(
                    "Nat primitive values are limited to 2**64 - 1; "
                    "build larger values from Nat.succ instead."
                )
            value = _nat_prim(value)
        super().__init__(value)

    # ``declare`` is inherited from ``Inductive``: it registers the
    # ordinary, non-primitive ``Nat`` from ``NAT_SPEC``. Primitive
    # ``Nat`` is only available by naming the bundle separately,
    # ``environment(primitives=[NAT_PRIMITIVE])``; a specification
    # carries no primitive information.

    @classmethod
    def zero(cls) -> Nat:
        """Construct zero."""
        env = cls.env()
        return cls(
            const_(
                cls.constructor_name(cls.ZERO_IDX),
                env=env if env is not None else STANDARD_ENV,
            )
        )

    @classmethod
    def succ(cls, n: Nat | Expr) -> Nat:
        """Construct the successor of a natural number."""
        env = cls.env()
        return cls(
            app(
                const_(
                    cls.constructor_name(cls.SUCC_IDX),
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(n),
            )
        )

    @classmethod
    def add(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.add n m."""
        env = cls.env()
        return cls(
            app(
                const_(
                    NAT_ADD_SPEC.name,
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(n),
                cls.to_expr(m),
            )
        )

    @classmethod
    def sub(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.sub n m."""
        env = cls.env()
        return cls(
            app(
                const_(
                    NAT_SUB_SPEC.name,
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(n),
                cls.to_expr(m),
            )
        )

    @classmethod
    def mul(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.mul n m."""
        env = cls.env()
        return cls(
            app(
                const_(
                    NAT_MUL_SPEC.name,
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(n),
                cls.to_expr(m),
            )
        )

    @classmethod
    def div(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.div n m."""
        env = cls.env()
        return cls(
            app(
                const_(
                    NAT_DIV_SPEC.name,
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(n),
                cls.to_expr(m),
            )
        )

    @classmethod
    def mod(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.mod n m."""
        env = cls.env()
        return cls(
            app(
                const_(
                    NAT_MOD_SPEC.name,
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(n),
                cls.to_expr(m),
            )
        )

    def __add__(self, other: Nat | Expr) -> Nat:
        """Allow `n + m` syntax in Python DSL."""
        return Nat.add(self, other)

    def __sub__(self, other: Nat | Expr) -> Nat:
        """Allow `n - m` syntax in Python DSL."""
        return Nat.sub(self, other)

    def __mul__(self, other: Nat | Expr) -> Nat:
        """Allow `n * m` syntax in Python DSL."""
        return Nat.mul(self, other)

    def __truediv__(self, other: Nat | Expr) -> Nat:
        """Allow `n / m` syntax in Python DSL."""
        return Nat.div(self, other)

    def __floordiv__(self, other: Nat | Expr) -> Nat:
        """Allow `n // m` syntax in Python DSL."""
        return Nat.div(self, other)

    def __mod__(self, other: Nat | Expr) -> Nat:
        """Allow `n % m` syntax in Python DSL."""
        return Nat.mod(self, other)
