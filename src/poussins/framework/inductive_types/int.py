"""Int and PyInt: public-facing integer DSL.

``Int`` wraps the mathematical integer operations (``Int.div`` /
``Int.mod`` are floor division with ``Int.div a 0 = 0``).
``PyInt`` is the same ``Int`` type and specification, but the
operations whose Python reading differs -- division, modulo, and
shifts -- call the Python-semantics definitions (``Int.pyDiv`` /
``Int.pyMod`` / ``Int.pyShiftLeft`` / ``Int.pyShiftRight``), which
return ``Result Int PyException``. The method names on ``PyInt``
carry no ``py`` prefix: the class name already says which reading
is meant. This split is the foothold for describing Python
programs; the underlying type does not change.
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
    INT_POW_SPEC,
    INT_PY_DIV_SPEC,
    INT_PY_MOD_SPEC,
    INT_PY_SHIFT_LEFT_SPEC,
    INT_PY_SHIFT_RIGHT_SPEC,
    INT_SHIFT_LEFT_SPEC,
    INT_SHIFT_RIGHT_SPEC,
    INT_SPEC,
    INT_SUB_SPEC,
    INT_XOR_SPEC,
)
from ..environment import STANDARD_ENV
from ..inductive import Inductive, inductive_type
from .bool import Bool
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
                expr = type(self).ofNat(Nat(value)).value
            else:
                expr = type(self).negSucc(Nat(-value - 1)).value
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
            const_(name, env=env if env is not None else STANDARD_ENV),
            cls.to_expr(a),
            cls.to_expr(b),
        )

    @classmethod
    def _unary(cls, name: str, a: Inductive | Expr) -> Expr:
        env = cls.env()
        return app(
            const_(name, env=env if env is not None else STANDARD_ENV),
            cls.to_expr(a),
        )

    @classmethod
    def ofNat(cls, n: Nat | Expr) -> Self:  # noqa: N802 - named after the definition
        """Construct Int.ofNat n, the non-negative integer n."""
        env = cls.env()
        return cls(
            app(
                const_(
                    cls.constructor_name(cls.OF_NAT_IDX),
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(n),
            )
        )

    @classmethod
    def negSucc(cls, n: Nat | Expr) -> Self:  # noqa: N802 - named after the definition
        """Construct Int.negSucc n, the integer -(n + 1)."""
        env = cls.env()
        return cls(
            app(
                const_(
                    cls.constructor_name(cls.NEG_SUCC_IDX),
                    env=env if env is not None else STANDARD_ENV,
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
    def shiftLeft(cls, a: Int | Expr, n: Nat | Expr) -> Self:  # noqa: N802 - named after the definition
        """Construct Int.shiftLeft a n, with a Nat shift amount."""
        return cls(cls._binary(INT_SHIFT_LEFT_SPEC.name, a, n))

    @classmethod
    def shiftRight(cls, a: Int | Expr, n: Nat | Expr) -> Self:  # noqa: N802 - named after the definition
        """Construct Int.shiftRight a n, with a Nat shift amount."""
        return cls(cls._binary(INT_SHIFT_RIGHT_SPEC.name, a, n))

    def __add__(self, other: Int | Expr) -> Self:
        """Allow `a + b` syntax in Python DSL."""
        return type(self).add(self, other)

    def __sub__(self, other: Int | Expr) -> Self:
        """Allow `a - b` syntax in Python DSL."""
        return type(self).sub(self, other)

    def __mul__(self, other: Int | Expr) -> Self:
        """Allow `a * b` syntax in Python DSL."""
        return type(self).mul(self, other)

    def __floordiv__(self, other: Int | Expr) -> Self | Expr:
        """Allow `a // b` syntax; on PyInt this is the Python reading."""
        return type(self).div(self, other)

    def __mod__(self, other: Int | Expr) -> Self | Expr:
        """Allow `a % b` syntax; on PyInt this is the Python reading."""
        return type(self).mod(self, other)

    def __pow__(self, other: Nat | Expr) -> Self:
        """Allow `a ** n` syntax, with a Nat exponent."""
        return type(self).pow(self, other)

    def __neg__(self) -> Self:
        """Allow `-a` syntax (Int.neg) in Python DSL."""
        return type(self).neg(self)

    def __abs__(self) -> Self:
        """Allow `abs(a)` syntax (Int.abs) in Python DSL."""
        return type(self).abs(self)

    def __and__(self, other: Int | Expr) -> Self:
        """Allow `a & b` syntax (Int.land) in Python DSL."""
        return type(self).land(self, other)

    def __or__(self, other: Int | Expr) -> Self:
        """Allow `a | b` syntax (Int.lor) in Python DSL."""
        return type(self).lor(self, other)

    def __xor__(self, other: Int | Expr) -> Self:
        """Allow `a ^ b` syntax (Int.xor) in Python DSL."""
        return type(self).xor(self, other)

    def __lshift__(self, other: Nat | Int | Expr) -> Self | Expr:
        """Allow `a << n` syntax; on PyInt n is an Int amount."""
        return type(self).shiftLeft(self, other)  # type: ignore[arg-type]

    def __rshift__(self, other: Nat | Int | Expr) -> Self | Expr:
        """Allow `a >> n` syntax; on PyInt n is an Int amount."""
        return type(self).shiftRight(self, other)  # type: ignore[arg-type]


class PyInt(Int):
    """An ``Int`` read with Python semantics where they differ.

    Same type and specification as ``Int``; construction is the
    same. ``div`` / ``mod`` / ``shiftLeft`` / ``shiftRight`` call
    the Python-semantics definitions and return a ``Result``
    expression (``Result Int PyException``), since Python raises
    on a zero divisor and on a negative shift count. ``pow``
    stays ``Int.pow`` with a ``Nat`` exponent: Python ``**`` with
    a negative exponent returns a ``float``, so there is no
    Python-reading power inside ``Int``. The remaining operations
    agree between the two readings and share the definitions.
    """

    @classmethod
    def div(cls, a: Int | Expr, b: Int | Expr) -> Expr:  # type: ignore[override]
        """Construct Int.pyDiv a b, returning Result Int PyException."""
        return cls._binary(INT_PY_DIV_SPEC.name, a, b)

    @classmethod
    def mod(cls, a: Int | Expr, b: Int | Expr) -> Expr:  # type: ignore[override]
        """Construct Int.pyMod a b, returning Result Int PyException."""
        return cls._binary(INT_PY_MOD_SPEC.name, a, b)

    @classmethod
    def shiftLeft(cls, a: Int | Expr, n: Int | Expr) -> Expr:  # type: ignore[override]  # noqa: N802 - named after the definition
        """Construct Int.pyShiftLeft a n, with an Int shift amount.

        Returns ``Result Int PyException``; a negative shift count
        is the ``PyException.valueError`` result.
        """
        return cls._binary(INT_PY_SHIFT_LEFT_SPEC.name, a, n)

    @classmethod
    def shiftRight(cls, a: Int | Expr, n: Int | Expr) -> Expr:  # type: ignore[override]  # noqa: N802 - named after the definition
        """Construct Int.pyShiftRight a n, with an Int shift amount.

        Returns ``Result Int PyException``; a negative shift count
        is the ``PyException.valueError`` result.
        """
        return cls._binary(INT_PY_SHIFT_RIGHT_SPEC.name, a, n)
