"""String: public-facing string DSL.

``String`` is a list of ``UnicodeCodePoint`` values, matching Python
``str`` values (including lone surrogates). A Python string is the
compact literal representation of the constructor form.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, override

from ...core import (
    SORT_TYPE,
    EConst,
    ELit,
    Expr,
    UnivLevel,
    app,
    const_,
    decompose_app,
    lam,
    lit,
    var,
)
from ...library import (
    STRING_APPEND_SPEC,
    STRING_LENGTH_SPEC,
    STRING_SPEC,
    UNICODE_CODE_POINT_SPEC,
)
from ...library.string import UNICODE_CODE_POINT_MAX
from ..environment import _current_env
from ..inductive import Inductive, inductive_type
from .nat import Nat


def _le_max_proof(code: int) -> Expr:
    """Synthesize the ``Nat.le code 0x10FFFF`` proof for a concrete code.

    ``Nat.le n m`` is ``Exists k, Nat.add n k = m``, so the proof is
    ``Exists.intro (0x10FFFF - code) (Eq.refl 0x10FFFF)``.
    """
    predicate = lam(
        (("k", const_("Nat")),),
        app(
            const_("Eq", univ_levels=(SORT_TYPE.level,)),
            const_("Nat"),
            app(const_("Nat.add"), lit(code, as_="Nat"), "k"),
            lit(UNICODE_CODE_POINT_MAX, as_="Nat"),
        ),
    )
    return app(
        const_("Exists.intro", univ_levels=(SORT_TYPE.level,)),
        const_("Nat"),
        predicate,
        lit(UNICODE_CODE_POINT_MAX - code, as_="Nat"),
        app(
            const_("Eq.refl", univ_levels=(SORT_TYPE.level,)),
            const_("Nat"),
            lit(UNICODE_CODE_POINT_MAX, as_="Nat"),
        ),
    )


def _nat_constructor_value(expr: Expr) -> int | None:
    """Return the value of a Nat.zero/Nat.succ chain, if it is one."""
    value = 0
    current = expr
    while True:
        head, args = decompose_app(current)
        if not isinstance(head, EConst):
            return None
        if head.name == "Nat.zero" and not args:
            return value
        if head.name == "Nat.succ" and len(args) == 1:
            value += 1
            if value > UNICODE_CODE_POINT_MAX:
                return value
            current = args[0]
            continue
        return None


@dataclass(frozen=True, init=False)
@inductive_type(spec=UNICODE_CODE_POINT_SPEC)
class UnicodeCodePoint(Inductive):
    """Immutable wrapper for Unicode code point expressions.

    The constructor is the entry point, like ``Quot``:

    - ``UnicodeCodePoint(97)`` / ``UnicodeCodePoint(0x61)``: a concrete
      code point; the ``le_max`` constraint proof is synthesized.
    - ``UnicodeCodePoint("c")``: a variable.
    - ``UnicodeCodePoint(expr, le_max=proof)``: built from a Nat
      expression (``Inductive`` or ``Expr``) whose value is not a
      concrete value; the constraint proof must be supplied, since
      it cannot be computed from a variable.
    """

    MK_IDX: ClassVar[int] = 0

    def __init__(
        self,
        value: int | str | Inductive | Expr,
        *,
        le_max: Inductive | Expr | None = None,
    ) -> None:
        """Construct a code point, a variable, or wrap an expression."""
        if isinstance(value, str):
            if le_max is not None:
                raise TypeError(
                    "le_max cannot be given for a UnicodeCodePoint variable."
                )
            object.__setattr__(self, "value", var(value))
            return

        code: int | None = None
        if isinstance(value, bool):
            raise TypeError("UnicodeCodePoint does not accept bool.")
        if isinstance(value, int):
            code = value
        elif isinstance(value, (Inductive, Expr)):
            expr = self.to_expr(value)
            if isinstance(expr, ELit):
                if not isinstance(expr.lit, int):
                    raise TypeError(
                        "UnicodeCodePoint expression must be a Nat literal, "
                        "got a String literal."
                    )
                code = expr.lit
            else:
                code = _nat_constructor_value(expr)

        if code is not None:
            if not 0 <= code <= UNICODE_CODE_POINT_MAX:
                raise ValueError(
                    f"Unicode code point must be in "
                    f"0..0x{UNICODE_CODE_POINT_MAX:X}, got {code}."
                )
            value_expr: Expr = lit(code, as_="Nat")
            proof_expr = (
                self.to_expr(le_max) if le_max is not None else _le_max_proof(code)
            )
        else:
            if le_max is None:
                raise TypeError(
                    "Building a UnicodeCodePoint from a Nat expression "
                    "requires the le_max constraint proof: "
                    "UnicodeCodePoint(expr, le_max=proof)."
                )
            value_expr = self.to_expr(value)
            proof_expr = self.to_expr(le_max)

        env = UnicodeCodePoint.env()
        object.__setattr__(
            self,
            "value",
            app(
                const_(
                    self.constructor_name(self.MK_IDX),
                    env=env if env is not None else _current_env.get(),
                ),
                value_expr,
                proof_expr,
            ),
        )

    # ``declare`` is inherited from ``Inductive``: it registers the
    # ordinary, non-primitive ``UnicodeCodePoint`` from its spec.

    @classmethod
    def mk(
        cls,
        value: int | str | Inductive | Expr,
        *,
        le_max: Inductive | Expr | None = None,
    ) -> UnicodeCodePoint:
        """Construct a code point; alias of the constructor, like Quot."""
        return cls(value, le_max=le_max)

    @classmethod
    def from_char(cls, char: str) -> UnicodeCodePoint:
        """Construct a code point from a one-character Python string."""
        if len(char) != 1:
            raise ValueError(
                f"from_char expects exactly one character, got {len(char)}."
            )
        return cls(ord(char))


@dataclass(frozen=True, init=False)
class String(Inductive):
    """Immutable wrapper for string expressions.

    ``String("s")`` is a variable, like the other inductive wrappers;
    use ``String.lit("hello")`` to write a string literal.
    """

    @classmethod
    @override
    def type_ref(cls) -> Expr:
        env = cls.env()
        return const_(
            STRING_SPEC.name,
            env=env if env is not None else _current_env.get(),
        )

    @classmethod
    @override
    def universe_level(cls) -> UnivLevel:
        return SORT_TYPE.level

    @classmethod
    def lit(cls, value: str) -> String:
        """Write a string literal from a Python string."""
        return cls(lit(value, as_="String"))

    @classmethod
    def literal(cls, value: str) -> String:
        """Write a string literal; alias of ``lit``."""
        return cls.lit(value)

    @classmethod
    def append(cls, a: String | Expr, b: String | Expr) -> String:
        """Construct String.append a b."""
        env = cls.env()
        return cls(
            app(
                const_(
                    STRING_APPEND_SPEC.name,
                    env=env if env is not None else _current_env.get(),
                ),
                cls.to_expr(a),
                cls.to_expr(b),
            )
        )

    @classmethod
    def length(cls, s: String | Expr) -> Nat:
        """Construct String.length s, a Nat.

        There is no ``__len__``: Python ``len`` must return an
        ``int``, so it cannot return this expression.
        """
        env = cls.env()
        return Nat(
            app(
                const_(
                    STRING_LENGTH_SPEC.name,
                    env=env if env is not None else _current_env.get(),
                ),
                cls.to_expr(s),
            )
        )

    def __add__(self, other: String | Expr) -> String:
        """Allow `a + b` syntax (String.append) in Python DSL."""
        return String.append(self, other)

