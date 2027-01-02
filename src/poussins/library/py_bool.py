"""Python-boolean wrapper declarations.

Software wraps mathematics: ``PyBool`` is its own inductive
declaration, ``PyBool.mk (value : Bool)``, wrapping the
mathematical ``Bool``. Python ``bool`` is a subclass of
``int``, so the extension of ``PyInt`` is expressed by the
bridges: ``PyBool.toPyInt`` reads ``True`` as ``1`` and
``False`` as ``0`` (Python ``int(True) == 1``), and
``PyBool.ofPyInt`` is Python ``bool(int)``, true exactly for a
non-zero integer. ``PyBool.toBool`` / ``PyBool.ofBool`` are
the bridges to and from the mathematical side.

The operations are the Python readings that stay inside
``bool``: ``&`` / ``|`` / ``^`` on two booleans return a
boolean, and ``not`` returns a boolean. Arithmetic on a
boolean (``True + 1``) is ``int`` arithmetic in Python, so it
goes through ``PyBool.toPyInt`` rather than duplicating the
``PyInt`` operations here. The specifications are defined in
Python and enter only the software environment, as ordinary,
non-primitive declarations. The framework wrapper is
``PyBool`` in ``poussins.framework.software``.
"""

from __future__ import annotations

from ..core import (
    SORT_TYPE,
    DefinitionSpec,
    InductiveSpec,
    app,
    cases_on_name,
    const_,
    lam,
    lit,
    pi,
)


def _def_spec(name, ty, value):
    return DefinitionSpec(name=name, ty=ty, value=value)


def _bool_ty():
    return const_("Bool")


def _bool_cases_on_to(result, major, true_case, false_case):
    return app(
        const_(cases_on_name("Bool"), univ_levels=(1,)),
        lam((("_", _bool_ty()),), result),
        major,
        true_case,
        false_case,
    )


def _py_bool_ty():
    return const_("PyBool")


def _py_int_ty():
    return const_("PyInt")


PY_BOOL_SPEC = InductiveSpec(
    name="PyBool",
    ty=SORT_TYPE,
    constructors=((
        "PyBool.mk",
        pi((("value", _bool_ty()),), _py_bool_ty()),
    ),),
)


# Peel a `PyBool` with `PyBool.casesOn`, binding the wrapped
# `Bool` as `binder` in `body`.
def _peel(result, major, binder, body):
    return app(
        const_(cases_on_name("PyBool"), univ_levels=(1,)),
        lam((("_", _py_bool_ty()),), result),
        major,
        lam(((binder, _bool_ty()),), body),
    )


def _wrap(value):
    return app(const_("PyBool.mk"), value)


def _binary_bool_op(bool_op_name):
    return lam(
        (("a", _py_bool_ty()), ("b", _py_bool_ty())),
        _peel(
            _py_bool_ty(),
            "a",
            "x",
            _peel(
                _py_bool_ty(),
                "b",
                "y",
                _wrap(app(const_(bool_op_name), "x", "y")),
            ),
        ),
    )


def _binary_ty():
    return pi((("a", _py_bool_ty()), ("b", _py_bool_ty())), _py_bool_ty())


# The bridge to the mathematical side: peel the wrapper.
PY_BOOL_TO_BOOL_SPEC = _def_spec(
    "PyBool.toBool",
    pi((("a", _py_bool_ty()),), _bool_ty()),
    lam(
        (("a", _py_bool_ty()),),
        _peel(_bool_ty(), "a", "value", "value"),
    ),
)

# The bridge from the mathematical side: wrap the value.
PY_BOOL_OF_BOOL_SPEC = _def_spec(
    "PyBool.ofBool",
    pi((("value", _bool_ty()),), _py_bool_ty()),
    lam((("value", _bool_ty()),), _wrap("value")),
)

# Python `int(bool)`: `True` is `1`, `False` is `0`. This is
# where Python's `bool` being an `int` subclass shows.
PY_BOOL_TO_PY_INT_SPEC = _def_spec(
    "PyBool.toPyInt",
    pi((("a", _py_bool_ty()),), _py_int_ty()),
    lam(
        (("a", _py_bool_ty()),),
        _peel(
            _py_int_ty(),
            "a",
            "value",
            _bool_cases_on_to(
                _py_int_ty(),
                "value",
                app(const_("PyInt.mk"), lit(1, as_="Int")),
                app(const_("PyInt.mk"), lit(0, as_="Int")),
            ),
        ),
    ),
)

# Python `bool(int)`: true exactly for a non-zero integer,
# through the canonical `Int.neqb` against zero.
PY_BOOL_OF_PY_INT_SPEC = _def_spec(
    "PyBool.ofPyInt",
    pi((("a", _py_int_ty()),), _py_bool_ty()),
    lam(
        (("a", _py_int_ty()),),
        _wrap(
            app(
                const_("Int.neqb"),
                app(const_("PyInt.toInt"), "a"),
                lit(0, as_="Int"),
            )
        ),
    ),
)

PY_BOOL_AND_SPEC = _def_spec("PyBool.and", _binary_ty(), _binary_bool_op("Bool.and"))
PY_BOOL_OR_SPEC = _def_spec("PyBool.or", _binary_ty(), _binary_bool_op("Bool.or"))
PY_BOOL_XOR_SPEC = _def_spec("PyBool.xor", _binary_ty(), _binary_bool_op("Bool.xor"))

PY_BOOL_NOT_SPEC = _def_spec(
    "PyBool.not",
    pi((("a", _py_bool_ty()),), _py_bool_ty()),
    lam(
        (("a", _py_bool_ty()),),
        _peel(
            _py_bool_ty(),
            "a",
            "value",
            _wrap(app(const_("Bool.not"), "value")),
        ),
    ),
)

# Python `bool == int`: compare through the `int` reading, so
# `True == 1` and `False == 0`, through the canonical
# `Int.eqb` underneath.
PY_BOOL_EQB_PY_INT_SPEC = _def_spec(
    "PyBool.eqbPyInt",
    pi((("a", _py_bool_ty()), ("b", _py_int_ty())), _bool_ty()),
    lam(
        (("a", _py_bool_ty()), ("b", _py_int_ty())),
        app(
            const_("Int.eqb"),
            app(const_("PyInt.toInt"), app(const_("PyBool.toPyInt"), "a")),
            app(const_("PyInt.toInt"), "b"),
        ),
    ),
)

__all__ = [
    "PY_BOOL_SPEC",
    "PY_BOOL_TO_BOOL_SPEC",
    "PY_BOOL_OF_BOOL_SPEC",
    "PY_BOOL_TO_PY_INT_SPEC",
    "PY_BOOL_OF_PY_INT_SPEC",
    "PY_BOOL_AND_SPEC",
    "PY_BOOL_OR_SPEC",
    "PY_BOOL_XOR_SPEC",
    "PY_BOOL_NOT_SPEC",
    "PY_BOOL_EQB_PY_INT_SPEC",
]
