"""PyInt: public-facing Python-integer DSL.

``PyInt`` is a separate class from ``Int`` (``int.py``), not a
subclass, and neither references the other. Both currently point
at the one ``Int`` declaration and specification, but they may
eventually be split into separate declarations: splitting only
the operations would tangle the dependency reading needed for
software correspondence. Where the Python reading differs --
division, modulo, and shifts -- ``PyInt`` calls the
Python-semantics definitions (``Int.pyDiv`` / ``Int.pyMod`` /
``Int.pyShiftLeft`` / ``Int.pyShiftRight``), which return
``Result Int PyException``. The method names carry no ``py``
prefix: the class name already says which reading is meant.
The remaining operations agree between the two readings and
currently call the same definitions, duplicated here rather
than shared, so a future declaration split is a matter of
renaming definitions inside this file.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, Self

from ...core import Expr, app, const_, lit
from ...library import (
    INT_ABS_SPEC,
    INT_ADD_SPEC,
    INT_EQB_SPEC,
    INT_GCD_SPEC,
    INT_GEB_SPEC,
    INT_GTB_SPEC,
    INT_LAND_SPEC,
    INT_LEB_SPEC,
    INT_LOR_SPEC,
    INT_LTB_SPEC,
    INT_MUL_SPEC,
    INT_NEG_SPEC,
    INT_NEQB_SPEC,
    INT_POW_SPEC,
    INT_PY_DIV_SPEC,
    INT_PY_MOD_SPEC,
    INT_PY_SHIFT_LEFT_SPEC,
    INT_PY_SHIFT_RIGHT_SPEC,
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
class PyInt(Inductive):
    """Immutable wrapper for Python-integer expressions.

    - ``PyInt(3)`` / ``PyInt(-3)``: ordinary constructor form
      (``Int.ofNat`` / ``Int.negSucc`` over a constructor-form
      ``Nat``), usable in any environment.
    - ``PyInt.lit(-3)``: integer literal, which types only where
      ``Int`` is primitive, as in the standard environment.
    - ``PyInt("x")``: a variable. ``PyInt(expr)`` wraps an expression.
    """

    OF_NAT_IDX: ClassVar[int] = 0
    NEG_SUCC_IDX: ClassVar[int] = 1

    def __init__(self, value: int | Expr | str) -> None:
        """Initialize an integer."""
        if isinstance(value, bool):
            raise TypeError("PyInt does not accept bool.")
        if isinstance(value, int):
            if value >= 0:
                expr = PyInt.ofNat(Nat(value)).value
            else:
                expr = PyInt.negSucc(Nat(-value - 1)).value
            value = expr
        super().__init__(value)

    @classmethod
    def lit(cls, value: int) -> Self:
        """Write an Int literal from a Python int.

        The literal only types in an environment where ``Int`` was
        registered as primitive through the Int bundle (as in the
        standard environment). In a non-primitive environment it is
        an error; there is no fallback to constructor form. Use
        ``PyInt(value)`` for ordinary constructor-form construction.
        """
        if isinstance(value, bool) or not isinstance(value, int):
            raise TypeError("PyInt.lit expects a Python int.")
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
    def add(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct Int.add a b."""
        return cls(cls._binary(INT_ADD_SPEC.name, a, b))

    @classmethod
    def sub(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct Int.sub a b."""
        return cls(cls._binary(INT_SUB_SPEC.name, a, b))

    @classmethod
    def mul(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct Int.mul a b."""
        return cls(cls._binary(INT_MUL_SPEC.name, a, b))

    @classmethod
    def div(cls, a: PyInt | Expr, b: PyInt | Expr) -> Expr:
        """Construct Int.pyDiv a b, returning Result Int PyException.

        Python raises on a zero divisor, so the result is the
        ``Result`` expression, not a ``PyInt``.
        """
        return cls._binary(INT_PY_DIV_SPEC.name, a, b)

    @classmethod
    def mod(cls, a: PyInt | Expr, b: PyInt | Expr) -> Expr:
        """Construct Int.pyMod a b, returning Result Int PyException."""
        return cls._binary(INT_PY_MOD_SPEC.name, a, b)

    @classmethod
    def pow(cls, a: PyInt | Expr, n: Nat | Expr) -> Self:
        """Construct Int.pow a n, with a Nat exponent.

        Python ``**`` with a negative exponent returns a
        ``float``, so there is no Python-reading power inside
        ``Int``; the exponent stays a ``Nat``.
        """
        return cls(cls._binary(INT_POW_SPEC.name, a, n))

    @classmethod
    def eqb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct Int.eqb a b."""
        return Bool(cls._binary(INT_EQB_SPEC.name, a, b))

    @classmethod
    def leb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct Int.leb a b."""
        return Bool(cls._binary(INT_LEB_SPEC.name, a, b))

    @classmethod
    def ltb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct Int.ltb a b."""
        return Bool(cls._binary(INT_LTB_SPEC.name, a, b))

    @classmethod
    def geb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct Int.geb a b."""
        return Bool(cls._binary(INT_GEB_SPEC.name, a, b))

    @classmethod
    def gtb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct Int.gtb a b."""
        return Bool(cls._binary(INT_GTB_SPEC.name, a, b))

    @classmethod
    def neqb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct Int.neqb a b."""
        return Bool(cls._binary(INT_NEQB_SPEC.name, a, b))

    @classmethod
    def neg(cls, a: PyInt | Expr) -> Self:
        """Construct Int.neg a."""
        return cls(cls._unary(INT_NEG_SPEC.name, a))

    @classmethod
    def abs(cls, a: PyInt | Expr) -> Self:
        """Construct Int.abs a, a non-negative Int."""
        return cls(cls._unary(INT_ABS_SPEC.name, a))

    @classmethod
    def gcd(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct Int.gcd a b, a non-negative Int."""
        return cls(cls._binary(INT_GCD_SPEC.name, a, b))

    @classmethod
    def land(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct Int.land a b."""
        return cls(cls._binary(INT_LAND_SPEC.name, a, b))

    @classmethod
    def lor(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct Int.lor a b."""
        return cls(cls._binary(INT_LOR_SPEC.name, a, b))

    @classmethod
    def xor(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct Int.xor a b."""
        return cls(cls._binary(INT_XOR_SPEC.name, a, b))

    @classmethod
    def shiftLeft(cls, a: PyInt | Expr, n: PyInt | Expr) -> Expr:  # noqa: N802 - named after the definition
        """Construct Int.pyShiftLeft a n, with an Int shift amount.

        Returns ``Result Int PyException``; a negative shift count
        is the ``PyException.valueError`` result.
        """
        return cls._binary(INT_PY_SHIFT_LEFT_SPEC.name, a, n)

    @classmethod
    def shiftRight(cls, a: PyInt | Expr, n: PyInt | Expr) -> Expr:  # noqa: N802 - named after the definition
        """Construct Int.pyShiftRight a n, with an Int shift amount.

        Returns ``Result Int PyException``; a negative shift count
        is the ``PyException.valueError`` result.
        """
        return cls._binary(INT_PY_SHIFT_RIGHT_SPEC.name, a, n)

    def __add__(self, other: PyInt | Expr) -> PyInt:
        """Allow `a + b` syntax in Python DSL."""
        return PyInt.add(self, other)

    def __sub__(self, other: PyInt | Expr) -> PyInt:
        """Allow `a - b` syntax in Python DSL."""
        return PyInt.sub(self, other)

    def __mul__(self, other: PyInt | Expr) -> PyInt:
        """Allow `a * b` syntax in Python DSL."""
        return PyInt.mul(self, other)

    def __floordiv__(self, other: PyInt | Expr) -> Expr:
        """Allow `a // b` syntax (Int.pyDiv, a Result expression)."""
        return PyInt.div(self, other)

    def __mod__(self, other: PyInt | Expr) -> Expr:
        """Allow `a % b` syntax (Int.pyMod, a Result expression)."""
        return PyInt.mod(self, other)

    def __pow__(self, other: Nat | Expr) -> PyInt:
        """Allow `a ** n` syntax, with a Nat exponent."""
        return PyInt.pow(self, other)

    def __neg__(self) -> PyInt:
        """Allow `-a` syntax (Int.neg) in Python DSL."""
        return PyInt.neg(self)

    def __abs__(self) -> PyInt:
        """Allow `abs(a)` syntax (Int.abs) in Python DSL."""
        return PyInt.abs(self)

    def __and__(self, other: PyInt | Expr) -> PyInt:
        """Allow `a & b` syntax (Int.land) in Python DSL."""
        return PyInt.land(self, other)

    def __or__(self, other: PyInt | Expr) -> PyInt:
        """Allow `a | b` syntax (Int.lor) in Python DSL."""
        return PyInt.lor(self, other)

    def __xor__(self, other: PyInt | Expr) -> PyInt:
        """Allow `a ^ b` syntax (Int.xor) in Python DSL."""
        return PyInt.xor(self, other)

    def __lshift__(self, other: PyInt | Expr) -> Expr:
        """Allow `a << n` syntax (Int.pyShiftLeft, a Result)."""
        return PyInt.shiftLeft(self, other)

    def __rshift__(self, other: PyInt | Expr) -> Expr:
        """Allow `a >> n` syntax (Int.pyShiftRight, a Result)."""
        return PyInt.shiftRight(self, other)


