"""PyBool: public-facing Python-boolean DSL.

Software wraps mathematics: ``PyBool`` is its own declaration,
``PyBool.mk (value : Bool)``, wrapping the mathematical
``Bool``. It is a separate class, not a subclass. Python
``bool`` is a subclass of ``int``, so the extension of
``PyInt`` is expressed by the bridges: ``to_py_int`` reads
``True`` as ``1`` and ``False`` as ``0``, ``of_py_int`` is
Python ``bool(int)``, and ``eqb_py_int`` is Python
``bool == int``. Arithmetic on a boolean is ``int``
arithmetic in Python, so it goes through ``to_py_int``.
The method names carry a trailing underscore (``and_`` /
``or_`` / ``not_``) because the bare words are Python
keywords, as on ``Bool``.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, Self

from ...core import Expr, app, const_
from ...library import (
    PY_BOOL_AND_SPEC,
    PY_BOOL_EQB_PY_INT_SPEC,
    PY_BOOL_NOT_SPEC,
    PY_BOOL_OF_BOOL_SPEC,
    PY_BOOL_OF_PY_INT_SPEC,
    PY_BOOL_OR_SPEC,
    PY_BOOL_SPEC,
    PY_BOOL_TO_BOOL_SPEC,
    PY_BOOL_TO_PY_INT_SPEC,
    PY_BOOL_XOR_SPEC,
)
from ..environment import _current_env
from ..inductive import Inductive, inductive_type
from ..standard.bool import Bool
from .py_int import PyInt


@dataclass(frozen=True, init=False)
@inductive_type(spec=PY_BOOL_SPEC)
class PyBool(Inductive):
    """Immutable wrapper for Python-boolean expressions.

    - ``PyBool(True)`` / ``PyBool(False)``: ``PyBool.mk`` over
      the ``Bool`` constructor.
    - ``PyBool(Bool.true())``: wrap a ``Bool`` value.
    - ``PyBool("x")``: a variable. ``PyBool(expr)`` wraps a
      ``PyBool`` expression.
    """

    MK_IDX: ClassVar[int] = 0

    def __init__(self, value: bool | Bool | Expr | str) -> None:
        """Initialize a Python boolean."""
        if isinstance(value, bool):
            value = PyBool.mk(Bool.true() if value else Bool.false()).value
        elif isinstance(value, Bool):
            value = PyBool.mk(value).value
        super().__init__(value)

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
    def mk(cls, value: Bool | Expr) -> Self:
        """Construct PyBool.mk value, wrapping a Bool expression."""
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
    def true(cls) -> Self:
        """Construct the Python True value."""
        return cls.mk(Bool.true())

    @classmethod
    def false(cls) -> Self:
        """Construct the Python False value."""
        return cls.mk(Bool.false())

    @classmethod
    def to_bool(cls, a: PyBool | Expr) -> Bool:
        """Construct PyBool.toBool a, peeling to the mathematical Bool."""
        return Bool(cls._unary(PY_BOOL_TO_BOOL_SPEC.name, a))

    @classmethod
    def of_bool(cls, value: Bool | Expr) -> Self:
        """Construct PyBool.ofBool value, wrapping a mathematical Bool."""
        return cls(cls._unary(PY_BOOL_OF_BOOL_SPEC.name, value))

    @classmethod
    def to_py_int(cls, a: PyBool | Expr) -> PyInt:
        """Construct PyBool.toPyInt a, Python int(bool): True is 1."""
        return PyInt(cls._unary(PY_BOOL_TO_PY_INT_SPEC.name, a))

    @classmethod
    def of_py_int(cls, a: PyInt | Expr) -> Self:
        """Construct PyBool.ofPyInt a, Python bool(int)."""
        return cls(cls._unary(PY_BOOL_OF_PY_INT_SPEC.name, a))

    @classmethod
    def and_(cls, a: PyBool | Expr, b: PyBool | Expr) -> Self:
        """Construct PyBool.and a b, Python a & b on booleans."""
        return cls(cls._binary(PY_BOOL_AND_SPEC.name, a, b))

    @classmethod
    def or_(cls, a: PyBool | Expr, b: PyBool | Expr) -> Self:
        """Construct PyBool.or a b, Python a | b on booleans."""
        return cls(cls._binary(PY_BOOL_OR_SPEC.name, a, b))

    @classmethod
    def xor(cls, a: PyBool | Expr, b: PyBool | Expr) -> Self:
        """Construct PyBool.xor a b, Python a ^ b on booleans."""
        return cls(cls._binary(PY_BOOL_XOR_SPEC.name, a, b))

    @classmethod
    def not_(cls, a: PyBool | Expr) -> Self:
        """Construct PyBool.not a, Python not a."""
        return cls(cls._unary(PY_BOOL_NOT_SPEC.name, a))

    @classmethod
    def eqb_py_int(cls, a: PyBool | Expr, b: PyInt | Expr) -> Bool:
        """Construct PyBool.eqbPyInt a b, Python bool == int."""
        return Bool(cls._binary(PY_BOOL_EQB_PY_INT_SPEC.name, a, b))

    def __and__(self, other: PyBool | Expr) -> PyBool:
        """Allow `a & b` syntax (PyBool.and) in Python DSL."""
        return PyBool.and_(self, other)

    def __or__(self, other: PyBool | Expr) -> PyBool:
        """Allow `a | b` syntax (PyBool.or) in Python DSL."""
        return PyBool.or_(self, other)

    def __xor__(self, other: PyBool | Expr) -> PyBool:
        """Allow `a ^ b` syntax (PyBool.xor) in Python DSL."""
        return PyBool.xor(self, other)
