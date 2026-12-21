"""String: public-facing string DSL.

``String`` is a list of ``UnicodeCodePoint`` values, matching Python
``str`` values (including lone surrogates). A Python string literal is
the compact representation of the constructor form.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, override

from ...core import SORT_TYPE, Expr, UnivLevel, app, const_, lit
from ...library import STRING_SPEC, UNICODE_CODE_POINT_SPEC
from ..environment import STANDARD_ENV
from ..inductive import Inductive, inductive_type


@dataclass(frozen=True, init=False)
@inductive_type(spec=UNICODE_CODE_POINT_SPEC)
class UnicodeCodePoint(Inductive):
    """Immutable wrapper for Unicode code point expressions."""

    MK_IDX: ClassVar[int] = 0

    @classmethod
    def mk(cls, n: Inductive | Expr, proof: Inductive | Expr) -> UnicodeCodePoint:
        """Construct a code point from a natural number and a bound proof."""
        env = cls.env()
        return cls(
            app(
                const_(
                    cls.constructor_name(cls.MK_IDX),
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(n),
                cls.to_expr(proof),
            )
        )


@dataclass(frozen=True, init=False)
class String(Inductive):
    """Immutable wrapper for string expressions.

    ``String("s")`` is a variable, like the other inductive wrappers;
    use ``String.literal("hello")`` for a string literal.
    """

    @classmethod
    @override
    def type_ref(cls) -> Expr:
        env = cls.env()
        return const_(
            STRING_SPEC.name,
            env=env if env is not None else STANDARD_ENV,
        )

    @classmethod
    @override
    def universe_level(cls) -> UnivLevel:
        return SORT_TYPE.level

    @classmethod
    def literal(cls, value: str) -> String:
        """Construct a string literal from a Python string."""
        return cls(lit(value))
