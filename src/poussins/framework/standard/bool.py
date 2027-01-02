"""Bool: public-facing boolean DSL.

This wraps the internal Expr AST for boolean values so data-level
booleans can be manipulated ergonomically from Python.

``Bool.and`` / ``Bool.or`` / ``Bool.not`` / ``Bool.xor`` are the
mathematical boolean operations on the two constructors. They
are not the Python reading of ``and`` / ``or`` / ``not``, which
short-circuits and returns an operand; here both operands are
``Bool`` values and the result is a ``Bool``. The method names
carry a trailing underscore (``and_`` / ``or_`` / ``not_``)
because the bare words are Python keywords. There is no
``__invert__``: Python ``~True`` is ``-2``, a different meaning.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar

from ...core import Expr, app, const_
from ...library import (
    BOOL_AND_SPEC,
    BOOL_NOT_SPEC,
    BOOL_OR_SPEC,
    BOOL_SPEC,
    BOOL_XOR_SPEC,
)
from ..environment import _current_env
from ..inductive import Inductive, inductive_type


@dataclass(frozen=True, init=False)
@inductive_type(spec=BOOL_SPEC)
class Bool(Inductive):
    """Immutable wrapper for boolean expressions."""

    TRUE_IDX: ClassVar[int] = 0
    FALSE_IDX: ClassVar[int] = 1

    @classmethod
    def true(cls) -> Bool:
        """Construct the true boolean value."""
        env = cls.env()
        return cls(
            const_(
                cls.constructor_name(cls.TRUE_IDX),
                env=env if env is not None else _current_env.get(),
            )
        )

    @classmethod
    def false(cls) -> Bool:
        """Construct the false boolean value."""
        env = cls.env()
        return cls(
            const_(
                cls.constructor_name(cls.FALSE_IDX),
                env=env if env is not None else _current_env.get(),
            )
        )

    @classmethod
    def _binary(cls, name: str, a: Bool | Expr, b: Bool | Expr) -> Bool:
        env = cls.env()
        return cls(
            app(
                const_(name, env=env if env is not None else _current_env.get()),
                cls.to_expr(a),
                cls.to_expr(b),
            )
        )

    @classmethod
    def and_(cls, a: Bool | Expr, b: Bool | Expr) -> Bool:
        """Construct Bool.and a b (mathematical conjunction)."""
        return cls._binary(BOOL_AND_SPEC.name, a, b)

    @classmethod
    def or_(cls, a: Bool | Expr, b: Bool | Expr) -> Bool:
        """Construct Bool.or a b (mathematical disjunction)."""
        return cls._binary(BOOL_OR_SPEC.name, a, b)

    @classmethod
    def not_(cls, a: Bool | Expr) -> Bool:
        """Construct Bool.not a (mathematical negation)."""
        env = cls.env()
        return cls(
            app(
                const_(
                    BOOL_NOT_SPEC.name,
                    env=env if env is not None else _current_env.get(),
                ),
                cls.to_expr(a),
            )
        )

    @classmethod
    def xor(cls, a: Bool | Expr, b: Bool | Expr) -> Bool:
        """Construct Bool.xor a b (exclusive disjunction)."""
        return cls._binary(BOOL_XOR_SPEC.name, a, b)

    def __and__(self, other: Bool | Expr) -> Bool:
        """Allow `a & b` syntax (Bool.and) in Python DSL."""
        return Bool.and_(self, other)

    def __or__(self, other: Bool | Expr) -> Bool:
        """Allow `a | b` syntax (Bool.or) in Python DSL."""
        return Bool.or_(self, other)

    def __xor__(self, other: Bool | Expr) -> Bool:
        """Allow `a ^ b` syntax (Bool.xor) in Python DSL."""
        return Bool.xor(self, other)
