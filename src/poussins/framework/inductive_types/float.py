"""Float and PyFloat: public-facing floating-point DSL.

``Float`` follows Python ``float`` semantics: arithmetic rounds
to nearest even, and ``Float.div`` / ``Float.floorDiv`` /
``Float.mod`` (Python ``/`` / ``//`` / ``%``) return
``Result Float PyException`` because Python raises
``ZeroDivisionError`` for a zero denominator. ``PyFloat`` is the
same ``Float`` type and specification; since the ``Float``
definitions already carry the Python reading, every operation
currently calls the same definition. The separate class is the
foothold for describing Python programs, mirroring ``PyInt``.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, Self

from ...core import Expr, app, const_, lit
from ...library import (
    FLOAT_ABS_SPEC,
    FLOAT_ADD_SPEC,
    FLOAT_DIV_SPEC,
    FLOAT_EQB_SPEC,
    FLOAT_FLOOR_DIV_SPEC,
    FLOAT_GEB_SPEC,
    FLOAT_GTB_SPEC,
    FLOAT_LEB_SPEC,
    FLOAT_LTB_SPEC,
    FLOAT_MOD_SPEC,
    FLOAT_MUL_SPEC,
    FLOAT_NEG_SPEC,
    FLOAT_NEQB_SPEC,
    FLOAT_SPEC,
    FLOAT_SUB_SPEC,
)
from ..environment import STANDARD_ENV
from ..inductive import Inductive, inductive_type
from .bool import Bool
from .nat import Nat


@dataclass(frozen=True, init=False)
@inductive_type(spec=FLOAT_SPEC)
class Float(Inductive):
    """Immutable wrapper for floating-point expressions.

    - ``Float(1.5)``: a Float literal (the constructor
      ``Float.mk`` takes the binary64 fields -- sign, exponent,
      fraction -- so a value is not built in constructor form).
      The literal types only where ``Float`` is primitive, as in
      the standard environment. ``Float.lit(1.5)`` is the same.
    - ``Float("x")``: a variable. ``Float(expr)`` wraps an
      expression.
    - ``Float.mk(sign, exponent, fraction)``: constructor form
      from the binary64 fields.

    There is no ``**`` operator: no power definition exists for
    ``Float`` yet.
    """

    MK_IDX: ClassVar[int] = 0

    def __init__(self, value: float | Expr | str) -> None:
        """Initialize a float."""
        if isinstance(value, float):
            value = lit(value, as_="Float")
        elif not isinstance(value, (Expr, str)):
            raise TypeError(
                "Float expects a Python float, a variable name, or "
                f"an Expr, got {type(value).__name__}."
            )
        super().__init__(value)

    @classmethod
    def lit(cls, value: float) -> Self:
        """Write a Float literal from a Python float.

        The literal only types in an environment where ``Float``
        was registered as primitive through the Float bundle (as
        in the standard environment). In a non-primitive
        environment it is an error.
        """
        if not isinstance(value, float):
            raise TypeError("Float.lit expects a Python float.")
        return cls(lit(value, as_="Float"))

    @classmethod
    def literal(cls, value: float) -> Self:
        """Write a Float literal; alias of ``lit``."""
        return cls.lit(value)

    # ``declare`` is inherited from ``Inductive``: it registers the
    # ordinary, non-primitive ``Float`` from ``FLOAT_SPEC``.
    # Primitive ``Float`` is only available by naming the bundle
    # separately, ``environment(primitives=[FLOAT_PRIMITIVE])``; a
    # specification carries no primitive information.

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
    def mk(
        cls,
        sign: Bool | Expr,
        exponent: Nat | Expr,
        fraction: Nat | Expr,
    ) -> Self:
        """Construct Float.mk sign exponent fraction (binary64 fields)."""
        env = cls.env()
        return cls(
            app(
                const_(
                    cls.constructor_name(cls.MK_IDX),
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(sign),
                cls.to_expr(exponent),
                cls.to_expr(fraction),
            )
        )

    @classmethod
    def add(cls, a: Float | Expr, b: Float | Expr) -> Self:
        """Construct Float.add a b."""
        return cls(cls._binary(FLOAT_ADD_SPEC.name, a, b))

    @classmethod
    def sub(cls, a: Float | Expr, b: Float | Expr) -> Self:
        """Construct Float.sub a b."""
        return cls(cls._binary(FLOAT_SUB_SPEC.name, a, b))

    @classmethod
    def mul(cls, a: Float | Expr, b: Float | Expr) -> Self:
        """Construct Float.mul a b."""
        return cls(cls._binary(FLOAT_MUL_SPEC.name, a, b))

    @classmethod
    def div(cls, a: Float | Expr, b: Float | Expr) -> Expr:
        """Construct Float.div a b, returning Result Float PyException."""
        return cls._binary(FLOAT_DIV_SPEC.name, a, b)

    @classmethod
    def floorDiv(cls, a: Float | Expr, b: Float | Expr) -> Expr:  # noqa: N802
        """Construct Float.floorDiv a b (Python ``a // b``), a Result."""
        return cls._binary(FLOAT_FLOOR_DIV_SPEC.name, a, b)

    @classmethod
    def mod(cls, a: Float | Expr, b: Float | Expr) -> Expr:
        """Construct Float.mod a b (Python ``a % b``), a Result."""
        return cls._binary(FLOAT_MOD_SPEC.name, a, b)

    @classmethod
    def eqb(cls, a: Float | Expr, b: Float | Expr) -> Bool:
        """Construct Float.eqb a b (NaN compares unequal, -0.0 = 0.0)."""
        return Bool(cls._binary(FLOAT_EQB_SPEC.name, a, b))

    @classmethod
    def leb(cls, a: Float | Expr, b: Float | Expr) -> Bool:
        """Construct Float.leb a b (every NaN comparison is false)."""
        return Bool(cls._binary(FLOAT_LEB_SPEC.name, a, b))

    @classmethod
    def ltb(cls, a: Float | Expr, b: Float | Expr) -> Bool:
        """Construct Float.ltb a b (every NaN comparison is false)."""
        return Bool(cls._binary(FLOAT_LTB_SPEC.name, a, b))

    @classmethod
    def geb(cls, a: Float | Expr, b: Float | Expr) -> Bool:
        """Construct Float.geb a b (NaN compares false, -0.0 >= 0.0)."""
        return Bool(cls._binary(FLOAT_GEB_SPEC.name, a, b))

    @classmethod
    def gtb(cls, a: Float | Expr, b: Float | Expr) -> Bool:
        """Construct Float.gtb a b (NaN compares false, -0.0 > 0.0 is false)."""
        return Bool(cls._binary(FLOAT_GTB_SPEC.name, a, b))

    @classmethod
    def neqb(cls, a: Float | Expr, b: Float | Expr) -> Bool:
        """Construct Float.neqb a b (NaN is unequal, -0.0 != 0.0 is false)."""
        return Bool(cls._binary(FLOAT_NEQB_SPEC.name, a, b))

    @classmethod
    def neg(cls, a: Float | Expr) -> Self:
        """Construct Float.neg a (sign bit flipped, NaN included)."""
        return cls(cls._unary(FLOAT_NEG_SPEC.name, a))

    @classmethod
    def abs(cls, a: Float | Expr) -> Self:
        """Construct Float.abs a (sign bit cleared, NaN included)."""
        return cls(cls._unary(FLOAT_ABS_SPEC.name, a))

    def __neg__(self) -> Self:
        """Allow `-a` syntax (Float.neg) in Python DSL."""
        return type(self).neg(self)

    def __abs__(self) -> Self:
        """Allow `abs(a)` syntax (Float.abs) in Python DSL."""
        return type(self).abs(self)

    def __add__(self, other: Float | Expr) -> Self:
        """Allow `a + b` syntax in Python DSL."""
        return type(self).add(self, other)

    def __sub__(self, other: Float | Expr) -> Self:
        """Allow `a - b` syntax in Python DSL."""
        return type(self).sub(self, other)

    def __mul__(self, other: Float | Expr) -> Self:
        """Allow `a * b` syntax in Python DSL."""
        return type(self).mul(self, other)

    def __truediv__(self, other: Float | Expr) -> Expr:
        """Allow `a / b` syntax (Float.div, a Result expression)."""
        return type(self).div(self, other)

    def __floordiv__(self, other: Float | Expr) -> Expr:
        """Allow `a // b` syntax (Float.floorDiv, a Result expression)."""
        return type(self).floorDiv(self, other)

    def __mod__(self, other: Float | Expr) -> Expr:
        """Allow `a % b` syntax (Float.mod, a Result expression)."""
        return type(self).mod(self, other)


class PyFloat(Float):
    """A ``Float`` read as a Python ``float``.

    Same type and specification as ``Float``; construction is the
    same. The ``Float`` definitions already follow Python
    semantics (including ``Float.div`` / ``Float.floorDiv`` /
    ``Float.mod`` returning ``Result``), so
    every operation currently calls the same definition as
    ``Float``. The class exists so Python-program descriptions
    can name the reading, mirroring ``PyInt``.
    """
