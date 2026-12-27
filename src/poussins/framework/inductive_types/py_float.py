"""PyFloat: public-facing Python-float DSL.

``PyFloat`` is a separate class from ``Float`` (``float.py``),
not a subclass, and neither references the other. Both
currently point at the one ``Float`` declaration and
specification, but they may eventually be split into separate
declarations: splitting only the operations would tangle the
dependency reading needed for software correspondence. Since
the ``Float`` definitions already carry the Python reading,
every operation currently calls the same definition as
``Float``, duplicated here rather than shared, so a future
declaration split is a matter of renaming definitions inside
this file.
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
class PyFloat(Inductive):
    """Immutable wrapper for Python-float expressions.

    - ``PyFloat(1.5)``: a Float literal (the constructor
      ``Float.mk`` takes the binary64 fields -- sign, exponent,
      fraction -- so a value is not built in constructor form).
      The literal types only where ``Float`` is primitive, as in
      the standard environment. ``PyFloat.lit(1.5)`` is the same.
    - ``PyFloat("x")``: a variable. ``PyFloat(expr)`` wraps an
      expression.
    - ``PyFloat.mk(sign, exponent, fraction)``: constructor form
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
                "PyFloat expects a Python float, a variable name, or "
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
            raise TypeError("PyFloat.lit expects a Python float.")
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
    def add(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Self:
        """Construct Float.add a b."""
        return cls(cls._binary(FLOAT_ADD_SPEC.name, a, b))

    @classmethod
    def sub(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Self:
        """Construct Float.sub a b."""
        return cls(cls._binary(FLOAT_SUB_SPEC.name, a, b))

    @classmethod
    def mul(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Self:
        """Construct Float.mul a b."""
        return cls(cls._binary(FLOAT_MUL_SPEC.name, a, b))

    @classmethod
    def div(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Expr:
        """Construct Float.div a b, returning Result Float PyException."""
        return cls._binary(FLOAT_DIV_SPEC.name, a, b)

    @classmethod
    def floorDiv(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Expr:  # noqa: N802
        """Construct Float.floorDiv a b (Python ``a // b``), a Result."""
        return cls._binary(FLOAT_FLOOR_DIV_SPEC.name, a, b)

    @classmethod
    def mod(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Expr:
        """Construct Float.mod a b (Python ``a % b``), a Result."""
        return cls._binary(FLOAT_MOD_SPEC.name, a, b)

    @classmethod
    def eqb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct Float.eqb a b (NaN compares unequal, -0.0 = 0.0)."""
        return Bool(cls._binary(FLOAT_EQB_SPEC.name, a, b))

    @classmethod
    def leb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct Float.leb a b (every NaN comparison is false)."""
        return Bool(cls._binary(FLOAT_LEB_SPEC.name, a, b))

    @classmethod
    def ltb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct Float.ltb a b (every NaN comparison is false)."""
        return Bool(cls._binary(FLOAT_LTB_SPEC.name, a, b))

    @classmethod
    def geb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct Float.geb a b (NaN compares false, -0.0 >= 0.0)."""
        return Bool(cls._binary(FLOAT_GEB_SPEC.name, a, b))

    @classmethod
    def gtb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct Float.gtb a b (NaN compares false, -0.0 > 0.0 is false)."""
        return Bool(cls._binary(FLOAT_GTB_SPEC.name, a, b))

    @classmethod
    def neqb(cls, a: PyFloat | Expr, b: PyFloat | Expr) -> Bool:
        """Construct Float.neqb a b (NaN is unequal, -0.0 != 0.0 is false)."""
        return Bool(cls._binary(FLOAT_NEQB_SPEC.name, a, b))

    @classmethod
    def neg(cls, a: PyFloat | Expr) -> Self:
        """Construct Float.neg a (sign bit flipped, NaN included)."""
        return cls(cls._unary(FLOAT_NEG_SPEC.name, a))

    @classmethod
    def abs(cls, a: PyFloat | Expr) -> Self:
        """Construct Float.abs a (sign bit cleared, NaN included)."""
        return cls(cls._unary(FLOAT_ABS_SPEC.name, a))

    def __neg__(self) -> PyFloat:
        """Allow `-a` syntax (Float.neg) in Python DSL."""
        return PyFloat.neg(self)

    def __abs__(self) -> PyFloat:
        """Allow `abs(a)` syntax (Float.abs) in Python DSL."""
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
        """Allow `a / b` syntax (Float.div, a Result expression)."""
        return PyFloat.div(self, other)

    def __floordiv__(self, other: PyFloat | Expr) -> Expr:
        """Allow `a // b` syntax (Float.floorDiv, a Result expression)."""
        return PyFloat.floorDiv(self, other)

    def __mod__(self, other: PyFloat | Expr) -> Expr:
        """Allow `a % b` syntax (Float.mod, a Result expression)."""
        return PyFloat.mod(self, other)


