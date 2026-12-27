"""PyString: public-facing Python-string DSL.

Software wraps the base type: ``PyString`` is its own
declaration, ``PyString.mk (value : String)``, wrapping
``String`` (a coded character sequence, ``string.py``). It is a
separate class, not a subclass. The surface is the usual one --
``PyString("abc")``, ``PyString(String.lit("abc"))``,
``PyString.lit("abc")`` -- while inside, the Python-specific
operations (indexing, slicing, repetition) follow Python
semantics exactly: negative indices count from the end, slices
clamp, and an out-of-range index or a zero slice step is a
``Result PyString PyException`` expression, since Python
raises. The method names carry no ``py`` prefix: the class name
already says which reading is meant. ``PyString`` is not
primitive, but acceleration still fires underneath on the
wrapped ``String`` literals. Display shows the wrapper, as in
``PyString.mk String("abc")``.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import ClassVar, Self

from ...core import Expr, app, const_, lit, var
from ...library import (
    PY_STRING_APPEND_SPEC,
    PY_STRING_GET_ITEM_SPEC,
    PY_STRING_LENGTH_SPEC,
    PY_STRING_OF_STRING_SPEC,
    PY_STRING_REPEAT_SPEC,
    PY_STRING_SLICE_SPEC,
    PY_STRING_SPEC,
    PY_STRING_TO_STRING_SPEC,
)
from ..environment import STANDARD_ENV
from ..inductive import Inductive, inductive_type
from .nat import Nat
from .option import Option
from .py_int import PyInt
from .string import String


@dataclass(frozen=True, init=False)
@inductive_type(spec=PY_STRING_SPEC)
class PyString(Inductive):
    """Immutable wrapper for Python-string expressions.

    - ``PyString("abc")``: ``PyString.mk`` over a ``String``
      literal. ``PyString(String.lit("abc"))`` wraps a
      ``String`` value the same way.
    - ``PyString.lit("abc")``: the same literal construction,
      named like the other ``lit`` entry points.
    - ``PyString.var("s")``: a variable. ``PyString(expr)``
      wraps a ``PyString`` expression.

    Unlike ``String("s")``, which is a variable, a Python
    string given to ``PyString`` is the value itself, like
    ``PyInt(3)``.
    """

    MK_IDX: ClassVar[int] = 0

    def __init__(self, value: str | String | Expr) -> None:
        """Initialize a Python string."""
        if isinstance(value, str):
            value = PyString.mk(lit(value, as_="String")).value
        elif isinstance(value, String):
            value = PyString.mk(value).value
        super().__init__(value)

    @classmethod
    def var(cls, name: str) -> Self:
        """Write a PyString variable."""
        return cls(var(name))

    @classmethod
    def lit(cls, value: str) -> Self:
        """Write a PyString literal from a Python string.

        This is ``PyString.mk`` over a ``String`` literal, which
        only types in an environment where ``String`` was
        registered as primitive through the String bundle (as in
        the standard environment).
        """
        if not isinstance(value, str):
            raise TypeError("PyString.lit expects a Python str.")
        return cls.mk(lit(value, as_="String"))

    @classmethod
    def literal(cls, value: str) -> Self:
        """Write a PyString literal; alias of ``lit``."""
        return cls.lit(value)

    # ``declare`` is inherited from ``Inductive``: it registers
    # the ordinary ``PyString`` wrapper from ``PY_STRING_SPEC``.
    # The wrapper accompanies the String bundle; it is not
    # primitive, and a specification carries no primitive
    # information.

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
    def mk(cls, value: String | Expr) -> Self:
        """Construct PyString.mk value, wrapping a String expression."""
        env = cls.env()
        return cls(
            app(
                const_(
                    cls.constructor_name(cls.MK_IDX),
                    env=env if env is not None else STANDARD_ENV,
                ),
                cls.to_expr(value),
            )
        )

    @classmethod
    def to_string(cls, s: PyString | Expr) -> String:
        """Construct PyString.toString s, peeling to the base String."""
        return String(cls._unary(PY_STRING_TO_STRING_SPEC.name, s))

    @classmethod
    def of_string(cls, value: String | Expr) -> Self:
        """Construct PyString.ofString value, wrapping a base String."""
        return cls(cls._unary(PY_STRING_OF_STRING_SPEC.name, value))

    @classmethod
    def append(cls, s: PyString | Expr, t: PyString | Expr) -> Self:
        """Construct PyString.append s t."""
        return cls(cls._binary(PY_STRING_APPEND_SPEC.name, s, t))

    @classmethod
    def length(cls, s: PyString | Expr) -> Nat:
        """Construct PyString.length s, a Nat.

        There is no ``__len__``: Python ``len`` must return an
        ``int``, so it cannot return this expression.
        """
        return Nat(cls._unary(PY_STRING_LENGTH_SPEC.name, s))

    @classmethod
    def get_item(cls, s: PyString | Expr, i: int | PyInt | Expr) -> Expr:
        """Construct PyString.getItem s i, Python indexing ``s[i]``.

        Returns ``Result PyString PyException``: a negative
        index counts from the end, and an out-of-range index is
        the ``PyException.indexError`` result, since Python
        raises.
        """
        index = PyInt(i) if isinstance(i, int) else i
        return cls._binary(PY_STRING_GET_ITEM_SPEC.name, s, index)

    @classmethod
    def slice(
        cls,
        s: PyString | Expr,
        start: int | PyInt | Inductive | Expr | None = None,
        stop: int | PyInt | Inductive | Expr | None = None,
        step: int | PyInt | Inductive | Expr | None = None,
    ) -> Expr:
        """Construct PyString.slice s start stop step.

        Bounds are ``Option PyInt`` in the definition; here a
        Python ``int`` or ``PyInt`` is wrapped in ``some`` and
        ``None`` is the omitted bound. Returns
        ``Result PyString PyException``: indices clamp as in
        Python, and a zero step is the
        ``PyException.valueError`` result.
        """
        env = cls.env()
        return app(
            const_(
                PY_STRING_SLICE_SPEC.name,
                env=env if env is not None else STANDARD_ENV,
            ),
            cls.to_expr(s),
            cls._bound(start),
            cls._bound(stop),
            cls._bound(step),
        )

    @classmethod
    def _bound(cls, bound: int | PyInt | Inductive | Expr | None) -> Expr:
        """Build an ``Option PyInt`` bound expression."""
        if bound is None:
            return Option[PyInt].none().value
        if isinstance(bound, bool):
            raise TypeError("PyString slice bound does not accept bool.")
        if isinstance(bound, int):
            return Option[PyInt].some(PyInt(bound)).value
        if isinstance(bound, PyInt):
            return Option[PyInt].some(bound).value
        return cls.to_expr(bound)

    @classmethod
    def repeat(cls, s: PyString | Expr, n: int | PyInt | Expr) -> Self:
        """Construct PyString.repeat s n, Python repetition ``s * n``.

        A non-positive count is the empty string, as in Python.
        """
        count = PyInt(n) if isinstance(n, int) else n
        return cls(cls._binary(PY_STRING_REPEAT_SPEC.name, s, count))

    def __add__(self, other: PyString | Expr) -> PyString:
        """Allow `a + b` syntax (PyString.append) in Python DSL."""
        return PyString.append(self, other)

    def __mul__(self, other: int | PyInt | Expr) -> PyString:
        """Allow `a * n` syntax (PyString.repeat) in Python DSL."""
        return PyString.repeat(self, other)

    def __getitem__(self, key: int | PyInt | slice | Expr) -> Expr:
        """Allow `a[i]` and `a[start:stop:step]` syntax.

        Both return a ``Result PyString PyException``
        expression, since Python indexing and slicing can
        raise.
        """
        if isinstance(key, slice):
            return PyString.slice(self, key.start, key.stop, key.step)
        return PyString.get_item(self, key)
