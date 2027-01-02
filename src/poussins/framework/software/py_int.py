"""PyInt: public-facing Python-integer DSL.

Software wraps mathematics: ``PyInt`` is its own declaration,
``PyInt.mk (value : Int)``, wrapping the mathematical ``Int``
(``int.py``). It is a separate class, not a subclass. The
surface is the usual one -- ``PyInt(3)``, ``PyInt(Int(3))``,
``PyInt.lit(3)`` -- while inside, every operation peels the
wrapper, calls the ``Int`` operation, and wraps the result
back. Where the Python reading differs -- division, modulo,
and shifts -- the definitions return ``Result PyInt
PyException``. ``PyInt.pow`` crosses to ``PyFloat`` at a
negative exponent and returns ``Result (Sum PyInt PyFloat)
PyException``. The method
names carry no ``py`` prefix: the class name already says
which reading is meant. ``PyInt.of_float`` is Python
``int(float)`` and ``to_float`` is Python ``float(int)``,
both returning a ``Result`` expression: an infinity and an
oversized magnitude are the ``overflowError`` result, a NaN
the ``valueError`` result. ``PyInt`` is not primitive, but
acceleration still fires underneath on the wrapped literals.
Display shows the wrapper, as in ``PyInt.mk Int(3)``; ``whnf``
does not evaluate inside the constructor argument, while
normalization and definitional equality do accelerate.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, Self

from ...core import Expr, app, const_, lit
from ...library import (
    PY_INT_ABS_SPEC,
    PY_INT_ADD_SPEC,
    PY_INT_DIV_SPEC,
    PY_INT_DIVMOD_SPEC,
    PY_INT_EQB_SPEC,
    PY_INT_GCD_SPEC,
    PY_INT_GEB_SPEC,
    PY_INT_GTB_SPEC,
    PY_INT_LAND_SPEC,
    PY_INT_LEB_SPEC,
    PY_INT_LOR_SPEC,
    PY_INT_LTB_SPEC,
    PY_INT_MOD_SPEC,
    PY_INT_MUL_SPEC,
    PY_INT_NEG_SPEC,
    PY_INT_NEQB_SPEC,
    PY_INT_OF_FLOAT_SPEC,
    PY_INT_OF_INT_SPEC,
    PY_INT_POW_SPEC,
    PY_INT_SHIFT_LEFT_SPEC,
    PY_INT_SHIFT_RIGHT_SPEC,
    PY_INT_SPEC,
    PY_INT_SUB_SPEC,
    PY_INT_TO_INT_SPEC,
    PY_INT_XOR_SPEC,
)
from ..environment import _current_env
from ..inductive import Inductive, inductive_type
from ..standard.bool import Bool
from ..standard.int import Int
from ..standard.nat import Nat
from .py_float import PyFloat


@dataclass(frozen=True, init=False)
@inductive_type(spec=PY_INT_SPEC)
class PyInt(Inductive):
    """Immutable wrapper for Python-integer expressions.

    - ``PyInt(3)`` / ``PyInt(-3)``: ``PyInt.mk`` over the
      ordinary constructor form of ``Int``, usable in any
      environment. ``PyInt(Int(3))`` and ``PyInt(Int.lit(3))``
      wrap an ``Int`` value the same way.
    - ``PyInt.lit(-3)``: ``PyInt.mk`` over an ``Int`` literal,
      which types only where ``Int`` is primitive, as in the
      standard environment.
    - ``PyInt("x")``: a variable. ``PyInt(expr)`` wraps a
      ``PyInt`` expression.
    """

    MK_IDX: ClassVar[int] = 0

    def __init__(self, value: int | Int | Expr | str) -> None:
        """Initialize a Python integer."""
        if isinstance(value, bool):
            raise TypeError("PyInt does not accept bool.")
        if isinstance(value, int):
            value = PyInt.mk(Int(value)).value
        elif isinstance(value, Int):
            value = PyInt.mk(value).value
        super().__init__(value)

    @classmethod
    def lit(cls, value: int) -> Self:
        """Write a PyInt literal from a Python int.

        This is ``PyInt.mk`` over an ``Int`` literal, which only
        types in an environment where ``Int`` was registered as
        primitive through the Int bundle (as in the standard
        environment). In a non-primitive environment it is an
        error; there is no fallback to constructor form. Use
        ``PyInt(value)`` for ordinary constructor-form
        construction.
        """
        if isinstance(value, bool) or not isinstance(value, int):
            raise TypeError("PyInt.lit expects a Python int.")
        return cls.mk(lit(value, as_="Int"))

    @classmethod
    def literal(cls, value: int) -> Self:
        """Write a PyInt literal; alias of ``lit``."""
        return cls.lit(value)

    # ``declare`` is inherited from ``Inductive``: it registers
    # the ordinary ``PyInt`` wrapper from ``PY_INT_SPEC``. The
    # wrapper is defined in the Python library and enters the
    # software environment; it is not primitive,
    # and a specification carries no primitive information.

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
    def mk(cls, value: Int | Expr) -> Self:
        """Construct PyInt.mk value, wrapping an Int expression."""
        env = cls.env()
        return cls(
            app(
                const_(
                    cls.constructor_name(cls.MK_IDX),
                    env=env if env is not None else _current_env.get(),
                ),
                cls.to_expr(value),
            )
        )

    @classmethod
    def of_nat(cls, n: Nat | Expr) -> Self:
        """Construct PyInt.mk (Int.ofNat n), the non-negative n."""
        return cls.mk(Int.of_nat(n))

    @classmethod
    def neg_succ(cls, n: Nat | Expr) -> Self:
        """Construct PyInt.mk (Int.negSucc n), the integer -(n + 1)."""
        return cls.mk(Int.neg_succ(n))

    @classmethod
    def to_int(cls, a: PyInt | Expr) -> Int:
        """Construct PyInt.toInt a, peeling to the mathematical Int."""
        return Int(cls._unary(PY_INT_TO_INT_SPEC.name, a))

    @classmethod
    def of_int(cls, value: Int | Expr) -> Self:
        """Construct PyInt.ofInt value, wrapping a mathematical Int."""
        return cls(cls._unary(PY_INT_OF_INT_SPEC.name, value))

    @classmethod
    def add(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct PyInt.add a b."""
        return cls(cls._binary(PY_INT_ADD_SPEC.name, a, b))

    @classmethod
    def sub(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct PyInt.sub a b."""
        return cls(cls._binary(PY_INT_SUB_SPEC.name, a, b))

    @classmethod
    def mul(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct PyInt.mul a b."""
        return cls(cls._binary(PY_INT_MUL_SPEC.name, a, b))

    @classmethod
    def div(cls, a: PyInt | Expr, b: PyInt | Expr) -> Expr:
        """Construct PyInt.div a b, returning Result PyInt PyException.

        Python raises on a zero divisor, so the result is the
        ``Result`` expression, not a ``PyInt``.
        """
        return cls._binary(PY_INT_DIV_SPEC.name, a, b)

    @classmethod
    def mod(cls, a: PyInt | Expr, b: PyInt | Expr) -> Expr:
        """Construct PyInt.mod a b, returning Result PyInt PyException."""
        return cls._binary(PY_INT_MOD_SPEC.name, a, b)

    @classmethod
    def divmod(cls, a: PyInt | Expr, b: PyInt | Expr) -> Expr:
        """Construct PyInt.divmod a b, Python ``divmod(a, b)``.

        Returns a ``Result (Prod PyInt PyInt) PyException``
        expression: the quotient and remainder as a pair, or
        the zero-divisor error.
        """
        return cls._binary(PY_INT_DIVMOD_SPEC.name, a, b)

    @classmethod
    def pow(cls, a: PyInt | Expr, b: PyInt | Expr) -> Expr:
        """Construct PyInt.pow a b, Python ``a ** b``.

        Returns a ``Result (Sum PyInt PyFloat) PyException``
        expression: a non-negative exponent gives the exact
        ``PyInt`` power as ``Sum.inl``, a negative exponent
        gives the correctly rounded ``PyFloat`` reciprocal
        power as ``Sum.inr``, and a zero base at a negative
        exponent gives the ``PyException.zeroDivisionError``
        result.
        """
        return cls._binary(PY_INT_POW_SPEC.name, a, b)

    @classmethod
    def eqb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct PyInt.eqb a b."""
        return Bool(cls._binary(PY_INT_EQB_SPEC.name, a, b))

    @classmethod
    def leb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct PyInt.leb a b."""
        return Bool(cls._binary(PY_INT_LEB_SPEC.name, a, b))

    @classmethod
    def ltb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct PyInt.ltb a b."""
        return Bool(cls._binary(PY_INT_LTB_SPEC.name, a, b))

    @classmethod
    def geb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct PyInt.geb a b."""
        return Bool(cls._binary(PY_INT_GEB_SPEC.name, a, b))

    @classmethod
    def gtb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct PyInt.gtb a b."""
        return Bool(cls._binary(PY_INT_GTB_SPEC.name, a, b))

    @classmethod
    def neqb(cls, a: PyInt | Expr, b: PyInt | Expr) -> Bool:
        """Construct PyInt.neqb a b."""
        return Bool(cls._binary(PY_INT_NEQB_SPEC.name, a, b))

    @classmethod
    def neg(cls, a: PyInt | Expr) -> Self:
        """Construct PyInt.neg a."""
        return cls(cls._unary(PY_INT_NEG_SPEC.name, a))

    @classmethod
    def abs(cls, a: PyInt | Expr) -> Self:
        """Construct PyInt.abs a, a non-negative Int."""
        return cls(cls._unary(PY_INT_ABS_SPEC.name, a))

    @classmethod
    def gcd(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct PyInt.gcd a b, a non-negative Int."""
        return cls(cls._binary(PY_INT_GCD_SPEC.name, a, b))

    @classmethod
    def land(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct PyInt.land a b."""
        return cls(cls._binary(PY_INT_LAND_SPEC.name, a, b))

    @classmethod
    def lor(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct PyInt.lor a b."""
        return cls(cls._binary(PY_INT_LOR_SPEC.name, a, b))

    @classmethod
    def xor(cls, a: PyInt | Expr, b: PyInt | Expr) -> Self:
        """Construct PyInt.xor a b."""
        return cls(cls._binary(PY_INT_XOR_SPEC.name, a, b))

    @classmethod
    def shift_left(cls, a: PyInt | Expr, n: PyInt | Expr) -> Expr:
        """Construct PyInt.shiftLeft a n, with a PyInt shift amount.

        Returns ``Result PyInt PyException``; a negative shift count
        is the ``PyException.valueError`` result.
        """
        return cls._binary(PY_INT_SHIFT_LEFT_SPEC.name, a, n)

    @classmethod
    def of_float(cls, a: PyFloat | Expr) -> Expr:
        """Construct PyInt.ofFloat a, Python ``int(float)``.

        Returns a ``Result PyInt PyException`` expression:
        truncation toward zero, an infinity the
        ``overflowError`` result and a NaN the ``valueError``
        result.
        """
        return cls._unary(PY_INT_OF_FLOAT_SPEC.name, a)

    def to_float(self) -> Expr:
        """Construct PyFloat.ofInt self, Python ``float(int)``.

        Returns a ``Result PyFloat PyException`` expression: an
        oversized magnitude is the ``overflowError`` result.
        """
        return PyFloat.of_int(self)

    @classmethod
    def shift_right(cls, a: PyInt | Expr, n: PyInt | Expr) -> Expr:
        """Construct PyInt.shiftRight a n, with a PyInt shift amount.

        Returns ``Result PyInt PyException``; a negative shift count
        is the ``PyException.valueError`` result.
        """
        return cls._binary(PY_INT_SHIFT_RIGHT_SPEC.name, a, n)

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
        """Allow `a // b` syntax (PyInt.div, a Result expression)."""
        return PyInt.div(self, other)

    def __mod__(self, other: PyInt | Expr) -> Expr:
        """Allow `a % b` syntax (PyInt.mod, a Result expression)."""
        return PyInt.mod(self, other)

    def __pow__(self, other: PyInt | Expr) -> Expr:
        """Allow `a ** b` syntax (PyInt.pow, a Result expression)."""
        return PyInt.pow(self, other)

    def __neg__(self) -> PyInt:
        """Allow `-a` syntax (PyInt.neg) in Python DSL."""
        return PyInt.neg(self)

    def __abs__(self) -> PyInt:
        """Allow `abs(a)` syntax (PyInt.abs) in Python DSL."""
        return PyInt.abs(self)

    def __and__(self, other: PyInt | Expr) -> PyInt:
        """Allow `a & b` syntax (PyInt.land) in Python DSL."""
        return PyInt.land(self, other)

    def __or__(self, other: PyInt | Expr) -> PyInt:
        """Allow `a | b` syntax (PyInt.lor) in Python DSL."""
        return PyInt.lor(self, other)

    def __xor__(self, other: PyInt | Expr) -> PyInt:
        """Allow `a ^ b` syntax (PyInt.xor) in Python DSL."""
        return PyInt.xor(self, other)

    def __lshift__(self, other: PyInt | Expr) -> Expr:
        """Allow `a << n` syntax (PyInt.shiftLeft, a Result)."""
        return PyInt.shift_left(self, other)

    def __rshift__(self, other: PyInt | Expr) -> Expr:
        """Allow `a >> n` syntax (PyInt.shiftRight, a Result)."""
        return PyInt.shift_right(self, other)


