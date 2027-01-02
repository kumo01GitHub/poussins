"""Int: public-facing integer DSL.

``Int`` wraps the mathematical integer operations (``Int.div`` /
``Int.mod`` are floor division with ``Int.div a 0 = 0``).
``Int.of_float`` truncates a ``Float`` toward zero as an
``Option Int`` expression, ``Option.none`` for an infinity
or a NaN; ``to_float`` converts to binary64, nearest even,
with a signed infinity when the magnitude is too large. The
Python-reading counterpart is ``PyInt`` in ``py_int.py``, a
separate class that does not reference this one: the two may
eventually point at separate declarations, so neither is built
on the other.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, Self

from ...core import Expr, app, const_, lit
from ...library import (
    INT_ABS_SPEC,
    INT_ADD_SPEC,
    INT_DIV_SPEC,
    INT_EQB_SPEC,
    INT_GCD_SPEC,
    INT_GEB_SPEC,
    INT_GTB_SPEC,
    INT_LAND_SPEC,
    INT_LEB_SPEC,
    INT_LOR_SPEC,
    INT_LTB_SPEC,
    INT_MOD_SPEC,
    INT_MUL_SPEC,
    INT_NEG_SPEC,
    INT_NEQB_SPEC,
    INT_OF_FLOAT_SPEC,
    INT_POW_SPEC,
    INT_SHIFT_LEFT_SPEC,
    INT_SHIFT_RIGHT_SPEC,
    INT_SPEC,
    INT_SUB_SPEC,
    INT_XOR_SPEC,
)
from ..environment import _current_env
from ..inductive import Inductive, inductive_type
from .bool import Bool
from .float import Float
from .nat import Nat


@dataclass(frozen=True, init=False)
@inductive_type(spec=INT_SPEC)
class Int(Inductive):
    """Immutable wrapper for integer expressions.

    - ``Int(3)`` / ``Int(-3)``: ordinary constructor form
      (``Int.ofNat`` / ``Int.negSucc`` over a constructor-form
      ``Nat``), usable in any environment.
    - ``Int.lit(-3)``: integer literal, which types only where
      ``Int`` is primitive, as in the standard environment.
    - ``Int("x")``: a variable. ``Int(expr)`` wraps an expression.
    """

    OF_NAT_IDX: ClassVar[int] = 0
    NEG_SUCC_IDX: ClassVar[int] = 1

    def __init__(self, value: int | Expr | str) -> None:
        """Initialize an integer."""
        if isinstance(value, bool):
            raise TypeError("Int does not accept bool.")
        if isinstance(value, int):
            if value >= 0:
                expr = Int.of_nat(Nat(value)).value
            else:
                expr = Int.neg_succ(Nat(-value - 1)).value
            value = expr
        super().__init__(value)

    @classmethod
    def lit(cls, value: int) -> Self:
        """Write an Int literal from a Python int.

        The literal only types in an environment where ``Int`` was
        registered as primitive through the Int bundle (as in the
        standard environment). In a non-primitive environment it is
        an error; there is no fallback to constructor form. Use
        ``Int(value)`` for ordinary constructor-form construction.
        """
        if isinstance(value, bool) or not isinstance(value, int):
            raise TypeError("Int.lit expects a Python int.")
        return cls(lit(value, as_="Int"))

    @classmethod
    def literal(cls, value: int) -> Self:
        """Write an Int literal; alias of ``lit``."""
        return cls.lit(value)

    # ``declare`` is inherited from ``Inductive``: it registers the
    # ordinary, non-primitive ``Int`` from ``INT_SPEC``. Primitive
    # ``Int`` is only available by naming the bundle separately,
    # ``environment(primitives=[INT_PRIMITIVE])``; a specification
    # carries no primitive information.

    @classmethod
    def _binary(cls, name: str, a: Inductive | Expr, b: Inductive | Expr) -> Expr:
        env = cls.env()
        return app(
            const_(name, env=env if env is not None else _current_env.get()),
            cls.to_expr(a),
            cls.to_expr(b),
        )

    @classmethod
    def _unary(cls, name: str, a: Inductive | Expr) -> Expr:
        env = cls.env()
        return app(
            const_(name, env=env if env is not None else _current_env.get()),
            cls.to_expr(a),
        )

    @classmethod
    def of_nat(cls, n: Nat | Expr) -> Self:
        """Construct Int.ofNat n, the non-negative integer n."""
        env = cls.env()
        return cls(
            app(
                const_(
                    cls.constructor_name(cls.OF_NAT_IDX),
                    env=env if env is not None else _current_env.get(),
                ),
                cls.to_expr(n),
            )
        )

    @classmethod
    def neg_succ(cls, n: Nat | Expr) -> Self:
        """Construct Int.negSucc n, the integer -(n + 1)."""
        env = cls.env()
        return cls(
            app(
                const_(
                    cls.constructor_name(cls.NEG_SUCC_IDX),
                    env=env if env is not None else _current_env.get(),
                ),
                cls.to_expr(n),
            )
        )

    @classmethod
    def add(cls, a: Int | Expr, b: Int | Expr) -> Self:
        """Construct Int.add a b."""
        return cls(cls._binary(INT_ADD_SPEC.name, a, b))

    @classmethod
    def sub(cls, a: Int | Expr, b: Int | Expr) -> Self:
        """Construct Int.sub a b."""
        return cls(cls._binary(INT_SUB_SPEC.name, a, b))

    @classmethod
    def mul(cls, a: Int | Expr, b: Int | Expr) -> Self:
        """Construct Int.mul a b."""
        return cls(cls._binary(INT_MUL_SPEC.name, a, b))

    @classmethod
    def div(cls, a: Int | Expr, b: Int | Expr) -> Self:
        """Construct Int.div a b (floor division; div by zero is 0)."""
        return cls(cls._binary(INT_DIV_SPEC.name, a, b))

    @classmethod
    def mod(cls, a: Int | Expr, b: Int | Expr) -> Self:
        """Construct Int.mod a b (floor modulo; mod by zero is 0)."""
        return cls(cls._binary(INT_MOD_SPEC.name, a, b))

    @classmethod
    def pow(cls, a: Int | Expr, n: Nat | Expr) -> Self:
        """Construct Int.pow a n, with a Nat exponent."""
        return cls(cls._binary(INT_POW_SPEC.name, a, n))

    @classmethod
    def eqb(cls, a: Int | Expr, b: Int | Expr) -> Bool:
        """Construct Int.eqb a b."""
        return Bool(cls._binary(INT_EQB_SPEC.name, a, b))

    @classmethod
    def leb(cls, a: Int | Expr, b: Int | Expr) -> Bool:
        """Construct Int.leb a b."""
        return Bool(cls._binary(INT_LEB_SPEC.name, a, b))

    @classmethod
    def ltb(cls, a: Int | Expr, b: Int | Expr) -> Bool:
        """Construct Int.ltb a b."""
        return Bool(cls._binary(INT_LTB_SPEC.name, a, b))

    @classmethod
    def geb(cls, a: Int | Expr, b: Int | Expr) -> Bool:
        """Construct Int.geb a b."""
        return Bool(cls._binary(INT_GEB_SPEC.name, a, b))

    @classmethod
    def gtb(cls, a: Int | Expr, b: Int | Expr) -> Bool:
        """Construct Int.gtb a b."""
        return Bool(cls._binary(INT_GTB_SPEC.name, a, b))

    @classmethod
    def neqb(cls, a: Int | Expr, b: Int | Expr) -> Bool:
        """Construct Int.neqb a b."""
        return Bool(cls._binary(INT_NEQB_SPEC.name, a, b))

    @classmethod
    def neg(cls, a: Int | Expr) -> Self:
        """Construct Int.neg a."""
        return cls(cls._unary(INT_NEG_SPEC.name, a))

    @classmethod
    def abs(cls, a: Int | Expr) -> Self:
        """Construct Int.abs a, a non-negative Int."""
        return cls(cls._unary(INT_ABS_SPEC.name, a))

    @classmethod
    def gcd(cls, a: Int | Expr, b: Int | Expr) -> Self:
        """Construct Int.gcd a b, a non-negative Int."""
        return cls(cls._binary(INT_GCD_SPEC.name, a, b))

    @classmethod
    def land(cls, a: Int | Expr, b: Int | Expr) -> Self:
        """Construct Int.land a b."""
        return cls(cls._binary(INT_LAND_SPEC.name, a, b))

    @classmethod
    def lor(cls, a: Int | Expr, b: Int | Expr) -> Self:
        """Construct Int.lor a b."""
        return cls(cls._binary(INT_LOR_SPEC.name, a, b))

    @classmethod
    def xor(cls, a: Int | Expr, b: Int | Expr) -> Self:
        """Construct Int.xor a b."""
        return cls(cls._binary(INT_XOR_SPEC.name, a, b))

    @classmethod
    def shift_left(cls, a: Int | Expr, n: Nat | Expr) -> Self:
        """Construct Int.shiftLeft a n, with a Nat shift amount."""
        return cls(cls._binary(INT_SHIFT_LEFT_SPEC.name, a, n))

    @classmethod
    def of_float(cls, a: Float | Expr) -> Expr:
        """Construct Int.ofFloat a, an Option Int expression.

        Truncation toward zero; ``Option.none`` for an infinity
        or a NaN.
        """
        return cls._unary(INT_OF_FLOAT_SPEC.name, a)

    def to_float(self) -> Float:
        """Construct Float.ofInt self (nearest even, infinity if large)."""
        return Float.of_int(self)

    @classmethod
    def shift_right(cls, a: Int | Expr, n: Nat | Expr) -> Self:
        """Construct Int.shiftRight a n, with a Nat shift amount."""
        return cls(cls._binary(INT_SHIFT_RIGHT_SPEC.name, a, n))

    def __add__(self, other: Int | Expr) -> Int:
        """Allow `a + b` syntax in Python DSL."""
        return Int.add(self, other)

    def __sub__(self, other: Int | Expr) -> Int:
        """Allow `a - b` syntax in Python DSL."""
        return Int.sub(self, other)

    def __mul__(self, other: Int | Expr) -> Int:
        """Allow `a * b` syntax in Python DSL."""
        return Int.mul(self, other)

    def __floordiv__(self, other: Int | Expr) -> Int:
        """Allow `a // b` syntax in Python DSL."""
        return Int.div(self, other)

    def __mod__(self, other: Int | Expr) -> Int:
        """Allow `a % b` syntax in Python DSL."""
        return Int.mod(self, other)

    def __pow__(self, other: Nat | Expr) -> Int:
        """Allow `a ** n` syntax, with a Nat exponent."""
        return Int.pow(self, other)

    def __neg__(self) -> Int:
        """Allow `-a` syntax (Int.neg) in Python DSL."""
        return Int.neg(self)

    def __abs__(self) -> Int:
        """Allow `abs(a)` syntax (Int.abs) in Python DSL."""
        return Int.abs(self)

    def __and__(self, other: Int | Expr) -> Int:
        """Allow `a & b` syntax (Int.land) in Python DSL."""
        return Int.land(self, other)

    def __or__(self, other: Int | Expr) -> Int:
        """Allow `a | b` syntax (Int.lor) in Python DSL."""
        return Int.lor(self, other)

    def __xor__(self, other: Int | Expr) -> Int:
        """Allow `a ^ b` syntax (Int.xor) in Python DSL."""
        return Int.xor(self, other)

    def __lshift__(self, other: Nat | Expr) -> Int:
        """Allow `a << n` syntax, with a Nat shift amount."""
        return Int.shift_left(self, other)

    def __rshift__(self, other: Nat | Expr) -> Int:
        """Allow `a >> n` syntax, with a Nat shift amount."""
        return Int.shift_right(self, other)


