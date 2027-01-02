"""PyFloat: public-facing Python-float DSL.

Software wraps the base specification: ``PyFloat`` is its own
declaration, ``PyFloat.mk (value : Float)``, wrapping the
IEEE 754 binary64 ``Float`` (``float.py``). It is a separate
class, not a subclass. The surface is the usual one --
``PyFloat(1.5)``, ``PyFloat(Float(1.5))``, ``PyFloat.lit(1.5)``
-- while inside, every operation peels the wrapper, calls the
``Float`` operation, and wraps the result back. Where Python
deviates from IEEE, ``PyFloat.div`` / ``PyFloat.floorDiv`` /
``PyFloat.mod`` check the denominator in the wrapper
definition and return ``Result PyFloat PyException``, since
Python raises on a zero denominator. ``PyFloat.of_int`` is
Python ``float(int)`` and ``to_int`` is Python
``int(float)``, both returning a ``Result`` expression: an
oversized magnitude and an infinity are the
``overflowError`` result, a NaN the ``valueError`` result. ``PyFloat`` is not
primitive, but acceleration still fires underneath on the
wrapped literals. Display shows the wrapper, as in
``PyFloat.mk Float(1.5)``; ``whnf`` does not evaluate inside
the constructor argument, while normalization and
definitional equality do accelerate.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING, ClassVar, Self

from ...core import Expr, app, const_, lit
from ...library import (
    PY_FLOAT_ABS_SPEC,
    PY_FLOAT_ADD_SPEC,
    PY_FLOAT_DIV_SPEC,
    PY_FLOAT_DIVMOD_SPEC,
    PY_FLOAT_EQB_SPEC,
    PY_FLOAT_FLOOR_DIV_SPEC,
    PY_FLOAT_GEB_SPEC,
    PY_FLOAT_GTB_SPEC,
    PY_FLOAT_LEB_SPEC,
    PY_FLOAT_LTB_SPEC,
    PY_FLOAT_MOD_SPEC,
    PY_FLOAT_MUL_SPEC,
    PY_FLOAT_NEG_SPEC,
    PY_FLOAT_NEQB_SPEC,
    PY_FLOAT_OF_FLOAT_SPEC,
    PY_FLOAT_OF_INT_SPEC,
    PY_FLOAT_SPEC,
    PY_FLOAT_SUB_SPEC,
    PY_FLOAT_TO_FLOAT_SPEC,
    PY_INT_OF_FLOAT_SPEC,
)
from ..environment import _current_env
from ..inductive import Inductive, inductive_type
from ..standard.bool import Bool
from ..standard.float import Float

if TYPE_CHECKING:
    from .py_int import PyInt


@dataclass(frozen=True, init=False)
@inductive_type(spec=PY_FLOAT_SPEC)
class PyFloat(Inductive):
    """Immutable wrapper for Python-float expressions.

    - ``PyFloat(1.5)``: ``PyFloat.mk`` over a ``Float`` literal
      (the ``Float`` constructor takes the binary64 fields, so
      a value is not built in constructor form). The literal
      types only where ``Float`` is primitive, as in the
      standard environment. ``PyFloat.lit(1.5)`` is the same,
      and ``PyFloat(Float(1.5))`` wraps a ``Float`` value.
    - ``PyFloat("x")``: a variable. ``PyFloat(expr)`` wraps a
      ``PyFloat`` expression.
    - ``PyFloat.mk(value)``: constructor form over a ``Float``
      expression.

    There is no ``**`` operator: no power definition exists for
    ``PyFloat`` yet.
    """

    MK_IDX: ClassVar[int] = 0

    def __init__(self, value: float | Float | Expr | str) -> None:
        """Initialize a Python float."""
        if isinstance(value, float):
            value = PyFloat.mk(lit(value, as_="Float")).value
        elif isinstance(value, Float):
            value = PyFloat.mk(value).value
        elif not isinstance(value, (Expr, str)):
            raise TypeError(
                "PyFloat expects a Python float, a Float, a variable "
                f"name, or an Expr, got {type(value).__name__}."
            )
        super().__init__(value)

    @classmethod
    def lit(cls, value: float) -> Self:
        """Write a PyFloat literal from a Python float.

        This is ``PyFloat.mk`` over a ``Float`` literal, which
        only types in an environment where ``Float`` was
        registered as primitive through the Float bundle (as in
        the standard environment). In a non-primitive
        environment it is an error.
        """
        if not isinstance(value, float):
            raise TypeError("PyFloat.lit expects a Python float.")
        return cls.mk(lit(value, as_="Float"))

    @classmethod
    def literal(cls, value: float) -> Self:
        """Write a PyFloat literal; alias of ``lit``."""
        return cls.lit(value)

    # ``declare`` is inherited from ``Inductive``: it registers
    # the ordinary ``PyFloat`` wrapper from ``PY_FLOAT_SPEC``.
    # The wrapper is defined in the Python library and enters
    # the software environment; it is not primitive, and a
    # specification carries no primitive
    # information.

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
    def mk(cls, value: Float | Expr) -> Self:
        """Construct PyFloat.mk value, wrapping a Float expression."""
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
    def to_float(cls, a: PyFloat | Expr) -> Float:
        """Construct PyFloat.toFloat a, peeling to the mathematical Float."""
        return Float(cls._unary(PY_FLOAT_TO_FLOAT_SPEC.name, a))

    @classmethod
    def of_float(cls, value: Float | Expr) -> Self:
        """Construct PyFloat.ofFloat value, wrapping a mathematical Float."""
        return cls(cls._unary(PY_FLOAT_OF_FLOAT_SPEC.name, value))

    @classmethod
    def add(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Self:
        """Construct PyFloat.add a b."""
        return cls(cls._binary(PY_FLOAT_ADD_SPEC.name, a, b))

    @classmethod
    def sub(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Self:
        """Construct PyFloat.sub a b."""
        return cls(cls._binary(PY_FLOAT_SUB_SPEC.name, a, b))

    @classmethod
    def mul(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Self:
        """Construct PyFloat.mul a b."""
        return cls(cls._binary(PY_FLOAT_MUL_SPEC.name, a, b))

    @classmethod
    def div(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Expr:
        """Construct PyFloat.div a b, returning Result PyFloat PyException."""
        return cls._binary(PY_FLOAT_DIV_SPEC.name, a, b)

    @classmethod
    def floor_div(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Expr:
        """Construct PyFloat.floorDiv a b (Python ``a // b``), a Result."""
        return cls._binary(PY_FLOAT_FLOOR_DIV_SPEC.name, a, b)

    @classmethod
    def mod(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Expr:
        """Construct PyFloat.mod a b (Python ``a % b``), a Result."""
        return cls._binary(PY_FLOAT_MOD_SPEC.name, a, b)

    @classmethod
    def divmod(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Expr:
        """Construct PyFloat.divmod a b, Python ``divmod(a, b)``.

        Returns a ``Result (Prod PyFloat PyFloat) PyException``
        expression: the floor quotient and remainder as a pair,
        or the zero-divisor error.
        """
        return cls._binary(PY_FLOAT_DIVMOD_SPEC.name, a, b)

    @classmethod
    def eqb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct PyFloat.eqb a b (NaN compares unequal, -0.0 = 0.0)."""
        return Bool(cls._binary(PY_FLOAT_EQB_SPEC.name, a, b))

    @classmethod
    def leb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct PyFloat.leb a b (every NaN comparison is false)."""
        return Bool(cls._binary(PY_FLOAT_LEB_SPEC.name, a, b))

    @classmethod
    def ltb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct PyFloat.ltb a b (every NaN comparison is false)."""
        return Bool(cls._binary(PY_FLOAT_LTB_SPEC.name, a, b))

    @classmethod
    def geb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct PyFloat.geb a b (NaN compares false, -0.0 >= 0.0)."""
        return Bool(cls._binary(PY_FLOAT_GEB_SPEC.name, a, b))

    @classmethod
    def gtb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct PyFloat.gtb a b (NaN compares false, -0.0 > 0.0 is false)."""
        return Bool(cls._binary(PY_FLOAT_GTB_SPEC.name, a, b))

    @classmethod
    def neqb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct PyFloat.neqb a b (NaN is unequal, -0.0 != 0.0 is false)."""
        return Bool(cls._binary(PY_FLOAT_NEQB_SPEC.name, a, b))

    @classmethod
    def neg(cls, a: PyFloat | Expr) -> Self:
        """Construct PyFloat.neg a (sign bit flipped, NaN included)."""
        return cls(cls._unary(PY_FLOAT_NEG_SPEC.name, a))

    @classmethod
    def abs(cls, a: PyFloat | Expr) -> Self:
        """Construct PyFloat.abs a (sign bit cleared, NaN included)."""
        return cls(cls._unary(PY_FLOAT_ABS_SPEC.name, a))

    @classmethod
    def of_int(cls, a: PyInt | Expr) -> Expr:
        """Construct PyFloat.ofInt a, Python ``float(int)``.

        Returns a ``Result PyFloat PyException`` expression: an
        oversized magnitude is the ``overflowError`` result.
        """
        return cls._unary(PY_FLOAT_OF_INT_SPEC.name, a)

    def to_int(self) -> Expr:
        """Construct PyInt.ofFloat self, Python ``int(float)``.

        Returns a ``Result PyInt PyException`` expression:
        truncation toward zero, an infinity the
        ``overflowError`` result and a NaN the ``valueError``
        result.
        """
        return PyFloat._unary(PY_INT_OF_FLOAT_SPEC.name, self)

    def __neg__(self) -> PyFloat:
        """Allow `-a` syntax (PyFloat.neg) in Python DSL."""
        return PyFloat.neg(self)

    def __abs__(self) -> PyFloat:
        """Allow `abs(a)` syntax (PyFloat.abs) in Python DSL."""
        return PyFloat.abs(self)

    def __add__(self, other: PyFloat | Expr) -> PyFloat:
        """Allow `a + b` syntax in Python DSL."""
        return PyFloat.add(self, other)

    def __sub__(self, other: PyFloat | Expr) -> PyFloat:
        """Allow `a - b` syntax in Python DSL."""
        return PyFloat.sub(self, other)

    def __mul__(self, other: PyFloat | Expr) -> PyFloat:
        """Allow `a * b` syntax in Python DSL."""
        return PyFloat.mul(self, other)

    def __truediv__(self, other: PyFloat | Expr) -> Expr:
        """Allow `a / b` syntax (PyFloat.div, a Result expression)."""
        return PyFloat.div(self, other)

    def __floordiv__(self, other: PyFloat | Expr) -> Expr:
        """Allow `a // b` syntax (PyFloat.floorDiv, a Result expression)."""
        return PyFloat.floor_div(self, other)

    def __mod__(self, other: PyFloat | Expr) -> Expr:
        """Allow `a % b` syntax (PyFloat.mod, a Result expression)."""
        return PyFloat.mod(self, other)


