"""Nat: public-facing natural number DSL.

This wraps the internal Expr AST for natural numbers so proofs can be written
in a more ergonomic way.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar

from ...core import Expr, app, const_, lit
from ...library import (
    NAT_ADD_SPEC,
    NAT_DIV_SPEC,
    NAT_EQB_SPEC,
    NAT_GCD_SPEC,
    NAT_GEB_SPEC,
    NAT_GTB_SPEC,
    NAT_LAND_SPEC,
    NAT_LEB_SPEC,
    NAT_LOR_SPEC,
    NAT_LTB_SPEC,
    NAT_MOD_SPEC,
    NAT_MUL_SPEC,
    NAT_NEQB_SPEC,
    NAT_POW_SPEC,
    NAT_PRED_SPEC,
    NAT_SHIFT_LEFT_SPEC,
    NAT_SHIFT_RIGHT_SPEC,
    NAT_SPEC,
    NAT_SUB_SPEC,
    NAT_XOR_SPEC,
)
from ..environment import STANDARD_ENV
from ..inductive import Inductive, inductive_type
from .bool import Bool


@dataclass(frozen=True, init=False)
@inductive_type(spec=NAT_SPEC)
class Nat(Inductive):
    """Immutable wrapper for natural number expressions."""

    ZERO_IDX: ClassVar[int] = 0
    SUCC_IDX: ClassVar[int] = 1

    def __init__(self, value: int | Expr | str) -> None:
        """Initialize a natural number."""
        if isinstance(value, int):
            if value < 0:
                raise ValueError("Natural numbers must be non-negative.")
            expr: Expr = Nat.zero().value
            for _ in range(value):
                expr = Nat.succ(expr).value
            value = expr
        super().__init__(value)

    @classmethod
    def lit(cls, value: int) -> Nat:
        """Write a Nat literal from a Python int.

        The literal only types in an environment where ``Nat`` was
        registered as primitive through the Nat bundle (as in the
        standard environment). In a non-primitive environment it is
        an error; there is no fallback to constructor form. Use
        ``Nat(value)`` for ordinary constructor-form construction.
        """
        return cls(lit(value, as_="Nat"))

    @classmethod
    def literal(cls, value: int) -> Nat:
        """Write a Nat literal; alias of ``lit``."""
        return cls.lit(value)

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

    @classmethod
    def _binary(cls, name: str, n: Nat | Expr, m: Nat | Expr) -> Expr:
        env = cls.env()
        return app(
            const_(name, env=env if env is not None else STANDARD_ENV),
            cls.to_expr(n),
            cls.to_expr(m),
        )

    @classmethod
    def pow(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.pow n m."""
        return cls(cls._binary(NAT_POW_SPEC.name, n, m))

    @classmethod
    def eqb(cls, n: Nat | Expr, m: Nat | Expr) -> Bool:
        """Construct Nat.eqb n m."""
        return Bool(cls._binary(NAT_EQB_SPEC.name, n, m))

    @classmethod
    def leb(cls, n: Nat | Expr, m: Nat | Expr) -> Bool:
        """Construct Nat.leb n m."""
        return Bool(cls._binary(NAT_LEB_SPEC.name, n, m))

    @classmethod
    def ltb(cls, n: Nat | Expr, m: Nat | Expr) -> Bool:
        """Construct Nat.ltb n m."""
        return Bool(cls._binary(NAT_LTB_SPEC.name, n, m))

    @classmethod
    def geb(cls, n: Nat | Expr, m: Nat | Expr) -> Bool:
        """Construct Nat.geb n m."""
        return Bool(cls._binary(NAT_GEB_SPEC.name, n, m))

    @classmethod
    def gtb(cls, n: Nat | Expr, m: Nat | Expr) -> Bool:
        """Construct Nat.gtb n m."""
        return Bool(cls._binary(NAT_GTB_SPEC.name, n, m))

    @classmethod
    def neqb(cls, n: Nat | Expr, m: Nat | Expr) -> Bool:
        """Construct Nat.neqb n m."""
        return Bool(cls._binary(NAT_NEQB_SPEC.name, n, m))

    @classmethod
    def pred(cls, n: Nat | Expr) -> Nat:
        """Construct Nat.pred n (pred 0 = 0)."""
        env = cls.env()
        return cls(
            app(
                const_(
                    NAT_PRED_SPEC.name,
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(n),
            )
        )

    @classmethod
    def gcd(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.gcd n m."""
        return cls(cls._binary(NAT_GCD_SPEC.name, n, m))

    @classmethod
    def land(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.land n m."""
        return cls(cls._binary(NAT_LAND_SPEC.name, n, m))

    @classmethod
    def lor(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.lor n m."""
        return cls(cls._binary(NAT_LOR_SPEC.name, n, m))

    @classmethod
    def xor(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:
        """Construct Nat.xor n m."""
        return cls(cls._binary(NAT_XOR_SPEC.name, n, m))

    @classmethod
    def shiftLeft(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:  # noqa: N802 - named after the definition
        """Construct Nat.shiftLeft n m."""
        return cls(cls._binary(NAT_SHIFT_LEFT_SPEC.name, n, m))

    @classmethod
    def shiftRight(cls, n: Nat | Expr, m: Nat | Expr) -> Nat:  # noqa: N802 - named after the definition
        """Construct Nat.shiftRight n m."""
        return cls(cls._binary(NAT_SHIFT_RIGHT_SPEC.name, n, m))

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

    def __pow__(self, other: Nat | Expr) -> Nat:
        """Allow `n ** m` syntax in Python DSL."""
        return Nat.pow(self, other)

    def __and__(self, other: Nat | Expr) -> Nat:
        """Allow `n & m` syntax (Nat.land) in Python DSL."""
        return Nat.land(self, other)

    def __or__(self, other: Nat | Expr) -> Nat:
        """Allow `n | m` syntax (Nat.lor) in Python DSL."""
        return Nat.lor(self, other)

    def __xor__(self, other: Nat | Expr) -> Nat:
        """Allow `n ^ m` syntax (Nat.xor) in Python DSL."""
        return Nat.xor(self, other)

    def __lshift__(self, other: Nat | Expr) -> Nat:
        """Allow `n << m` syntax in Python DSL."""
        return Nat.shiftLeft(self, other)

    def __rshift__(self, other: Nat | Expr) -> Nat:
        """Allow `n >> m` syntax in Python DSL."""
        return Nat.shiftRight(self, other)
