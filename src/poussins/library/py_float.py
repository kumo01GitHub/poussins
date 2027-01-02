"""Python-float wrapper declarations.

Software wraps the base specification: ``PyFloat`` is its own
inductive declaration, ``PyFloat.mk (value : Float)``, wrapping
the IEEE 754 binary64 ``Float``. The specifications are defined in Python. A
specification carries no primitive information; the wrapper
enters an environment as ordinary, non-primitive declarations
(the software environment, not the standard environment), and
acceleration fires underneath on the wrapped ``Float`` literals.

``PyFloat.div`` / ``PyFloat.floorDiv`` / ``PyFloat.mod``
return ``Result PyFloat PyException`` and ``PyFloat.divmod``
the pair ``Result (Prod PyFloat PyFloat) PyException``,
following Python: the
wrapper definitions check the denominator, since IEEE ``Float``
division is closed and floor division and modulo have no IEEE
counterpart. ``PyFloat.toFloat`` / ``PyFloat.ofFloat`` are the
bridges to and from the base side. ``PyFloat.ofInt`` is Python
``float(int)``, returning ``Result PyFloat PyException``: an
oversized magnitude is the ``overflowError`` result instead of
the signed infinity ``Float.ofInt`` returns. The framework wrapper is
``PyFloat`` in ``poussins.framework.software``.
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
    let_,
    lit,
    pi,
)


def _def_spec(name, ty, value):
    return DefinitionSpec(name=name, ty=ty, value=value)


def _bool_const(value):
    return const_("Bool.true" if value else "Bool.false")


def _result_ok(ty, value):
    return app(
        const_("Result.ok", univ_levels=(1, 1)),
        ty,
        const_("PyException"),
        value,
    )


def _bool_ty():
    return const_("Bool")


def _float_ty():
    return const_("Float")


def _bool_cases_on_to(result, major, true_case, false_case):
    return app(
        const_(cases_on_name("Bool"), univ_levels=(1,)),
        lam((("_", _bool_ty()),), result),
        major,
        true_case,
        false_case,
    )


def _py_float_ty():
    return const_("PyFloat")

def _result_py_float_exception_ty():
    return app(
        const_("Result", univ_levels=(1, 1)),
        _py_float_ty(), const_("PyException")
    )

def _prod_py_float_ty():
    return app(
        const_("Prod", univ_levels=(1, 1)),
        _py_float_ty(), _py_float_ty()
    )

def _py_int_ty():
    return const_("PyInt")

def _result_prod_py_float_exception_ty():
    return app(
        const_("Result", univ_levels=(1, 1)),
        _prod_py_float_ty(), const_("PyException")
    )

PY_FLOAT_SPEC = InductiveSpec(
    name="PyFloat",
    ty=SORT_TYPE,
    constructors=((
        "PyFloat.mk",
        pi((("value", _float_ty()),), _py_float_ty()),
    ),),
)

# Peel a `PyFloat` with `PyFloat.casesOn`, binding the wrapped `Float`
# as `binder` in `body`.
def _peel(result, major, binder, body):
    return app(
        const_(cases_on_name("PyFloat"), univ_levels=(1,)),

            lam((("_", _py_float_ty()),), result),
            major,
            lam(((binder, _float_ty()),), body),

    )

def _wrap(value):
    return app(const_("PyFloat.mk"), value)

def _float_op(name, a, b):
    return app(const_(name), a, b)

# `fun a b => PyFloat.mk (Float.<op> a.value b.value)`.
def _binary_wrap(float_op_name):
    return lam(
        (("a", _py_float_ty()), ("b", _py_float_ty())),
        _peel(
            _py_float_ty(),
            "a",
            "x",
            _peel(
                _py_float_ty(),
                "b",
                "y",
                _wrap(_float_op(float_op_name, "x", "y")),
            ),
        ),
    )

# `fun a b => Float.<op> a.value b.value` for `Bool`-returning
# comparisons.
def _binary_bool(float_op_name):
    return lam(
        (("a", _py_float_ty()), ("b", _py_float_ty())),
        _peel(
            _bool_ty(),
            "a",
            "x",
            _peel(
                _bool_ty(),
                "b",
                "y",
                _float_op(float_op_name, "x", "y"),
            ),
        ),
    )

# `Result.error` carrying the named `PyException` constructor
# with the given message, at `Result ok_ty PyException`.
def _result_error(ok_ty, constructor, message):
    return app(
        const_("Result.error", univ_levels=(1, 1)),

            ok_ty,
            const_("PyException"),
            app(
                const_(constructor),
                lit(message, as_="String")
            ),

    )

# `fun a b => if Float.eqb b.value 0.0 then error else
# ok <value>`, returning `Result ok_ty PyException`, where
# `value` is built from the peeled operands `x` and `y`. The
# zero-denominator check is the Python deviation; `Float.eqb`
# identifies `-0.0` with `0.0` and is False for NaN, matching
# Python's check.
def _binary_checked(ok_ty, value, message):
    zero = app(
        const_("Float.mk"),
        const_("Bool.false"), const_("Nat.zero"), const_("Nat.zero")
    )
    result_ty = app(
        const_("Result", univ_levels=(1, 1)),
        ok_ty, const_("PyException")
    )
    error = _result_error(ok_ty, "PyException.zeroDivisionError", message)
    return lam(
        (("a", _py_float_ty()), ("b", _py_float_ty())),
        _peel(
            result_ty,
            "a",
            "x",
            _peel(
                result_ty,
                "b",
                "y",
                _bool_cases_on_to(
                    result_ty,
                    _float_op("Float.eqb", "y", zero),
                    error,
                    _result_ok(ok_ty, value),
                ),
            ),
        ),
    )

def _float_const(sign, exponent, fraction):
    return app(
        const_("Float.mk"),

            _bool_const(sign),
            lit(exponent, as_="Nat"),
            lit(fraction, as_="Nat"),

    )

def _bool_not(a):
    return _bool_cases_on_to(_bool_ty(), a, _bool_const(False), _bool_const(True))

def _bool_and(a, b):
    return _bool_cases_on_to(_bool_ty(), a, b, _bool_const(False))

def _bool_xor(a, b):
    return _bool_cases_on_to(_bool_ty(), a, _bool_not(b), b)

def _let_(name, value, body):
    return let_(
        name,
        _float_ty(),
        value,
        body,
    )

# The truncated remainder of the peeled operands `x` and
# `y` (exact, with the sign of `x`), recovered from the
# IEEE `Float.remainder`: the two differ only when the
# quotient rounded to nearest even steps past the truncated
# quotient, which is exactly when the IEEE remainder is
# non-zero with the opposite sign to `x`, and then adding
# `|y|` with the sign of `x` restores the truncated
# remainder. That addition is exact, since its result is
# the truncated remainder itself, which is representable.
# A zero IEEE remainder already carries the sign of `x`, an
# infinite `y` returns `x`, and a NaN remainder (an
# infinite `x`) passes through the sign check or the
# addition as the canonical NaN.
def _truncated_remainder():
    zero = _float_const(False, 0, 0)
    same_sign = _bool_not(_bool_xor(
        _float_op("Float.ltb", "r", zero),
        _float_op("Float.ltb", "x", zero),
    ))
    staged = _bool_cases_on_to(
        _float_ty(),
        _float_op("Float.eqb", "r", zero),
        "r",
        _bool_cases_on_to(
            _float_ty(),
            same_sign,
            "r",
            _float_op(
                "Float.add",
                "r",
                _float_op(
                    "Float.mul",
                    _float_op(
                        "Float.div",
                        "x",
                        app(const_("Float.abs"), "x"),
                    ),
                    app(const_("Float.abs"), "y"),
                ),
            ),
        ),
    )
    return _let_(
        "r",
        _float_op("Float.remainder", "x", "y"),
        staged,
    )

# The Python floor-division computation on the peeled
# operands `x` and `y`, composed from the canonical `Float`
# operations: the truncated remainder, the rounded quotient
# `(x - remainder) / y`, a step down when the remainder is
# non-zero and the signs differ, then the floor stage (the
# floor, plus one when the fractional part exceeds one half
# a zero result takes the sign of the quotient). This is the
# Python computation itself, not the exact floor rounded:
# for a quotient beyond `2 ^ 53` the two can differ,
# and Python's result is the specification here.
def _floor_div_value():
    zero = _float_const(False, 0, 0)
    one = _float_const(False, 1023, 0)
    half = _float_const(False, 1022, 0)
    adjust = _bool_and(
        _bool_not(_float_op("Float.eqb", "mod0", zero)),
        _bool_xor(
            _float_op("Float.ltb", "x", zero),
            _float_op("Float.ltb", "y", zero),
        ),
    )
    div = _bool_cases_on_to(
        _float_ty(),
        adjust,
        _float_op("Float.sub", "div0", one),
        "div0",
    )
    staged = _bool_cases_on_to(
        _float_ty(),
        _float_op("Float.eqb", "div", zero),
        # A signed zero with the sign of the quotient. The
        # quotient itself is finite here: an infinite quotient
        # leaves `div` infinite, not zero.
        _float_op(
            "Float.mul",
            _float_op("Float.div", "x", "y"),
            zero,
        ),
        _bool_cases_on_to(
            _float_ty(),
            _float_op(
                "Float.ltb",
                half,
                _float_op("Float.sub", "div", "q"),
            ),
            _float_op("Float.add", "q", one),
            "q",
        ),
    )
    return _let_(
        "mod0",
        _truncated_remainder(),
        _let_(
            "div0",
            _float_op(
                "Float.div",
                _float_op("Float.sub", "x", "mod0"),
                "y",
            ),
            _let_(
                "div",
                div,
                _let_("q", app(const_("Float.floor"), "div"), staged),
            ),
        ),
    )

# The Python modulo computation on the peeled operands `x`
# and `y`, composed from the canonical `Float` operations:
# the truncated remainder, plus `y` when the remainder is
# non-zero and the signs differ; a zero remainder takes the
# sign of `y`. This is the Python computation itself, not
# the exact modulo rounded: the sign adjustment addition
# can differ in the last bit, and Python's result is the
# specification here.
def _mod_value():
    zero = _float_const(False, 0, 0)
    adjust = _bool_and(
        _bool_not(_float_op("Float.eqb", "mod0", zero)),
        _bool_xor(
            _float_op("Float.ltb", "x", zero),
            _float_op("Float.ltb", "y", zero),
        ),
    )
    staged = _bool_cases_on_to(
        _float_ty(),
        _float_op("Float.eqb", "mod0", zero),
        # A signed zero with the sign of `y`. `y` is non-zero
        # here but may be infinite, so the sign is read with
        # `Float.ltb` rather than through a unit ratio.
        _bool_cases_on_to(
            _float_ty(),
            _float_op("Float.ltb", "y", zero),
            _float_const(True, 0, 0),
            zero,
        ),
        _bool_cases_on_to(
            _float_ty(),
            adjust,
            _float_op("Float.add", "mod0", "y"),
            "mod0",
        ),
    )
    return _let_("mod0", _truncated_remainder(), staged)

def _binary_ty():
    return pi(
        (("a", _py_float_ty()), ("b", _py_float_ty())),
        _py_float_ty(),
    )

def _comparison_ty():
    return pi((("a", _py_float_ty()), ("b", _py_float_ty())), _bool_ty())

def _result_ty():
    return pi(
        (("a", _py_float_ty()), ("b", _py_float_ty())),
        _result_py_float_exception_ty(),
    )

# The bridge to the base side: peel the wrapper.
PY_FLOAT_TO_FLOAT_SPEC = (
    _def_spec(
        "PyFloat.toFloat",
        pi((("a", _py_float_ty()),), _float_ty()),
        lam(
            (("a", _py_float_ty()),),
            _peel(_float_ty(), "a", "value", "value"),
        ),
    )
)

# The bridge from the base side: wrap the value.
PY_FLOAT_OF_FLOAT_SPEC = (
    _def_spec(
        "PyFloat.ofFloat",
        pi((("value", _float_ty()),), _py_float_ty()),
        lam((("value", _float_ty()),), _wrap("value")),
    )
)

PY_FLOAT_ADD_SPEC = _def_spec("PyFloat.add", _binary_ty(), _binary_wrap("Float.add"))
PY_FLOAT_SUB_SPEC = _def_spec("PyFloat.sub", _binary_ty(), _binary_wrap("Float.sub"))
PY_FLOAT_MUL_SPEC = _def_spec("PyFloat.mul", _binary_ty(), _binary_wrap("Float.mul"))
PY_FLOAT_EQB_SPEC = _def_spec(
    "PyFloat.eqb", _comparison_ty(), _binary_bool("Float.eqb")
)
PY_FLOAT_LEB_SPEC = _def_spec(
    "PyFloat.leb", _comparison_ty(), _binary_bool("Float.leb")
)
PY_FLOAT_LTB_SPEC = _def_spec(
    "PyFloat.ltb", _comparison_ty(), _binary_bool("Float.ltb")
)
PY_FLOAT_GEB_SPEC = _def_spec(
    "PyFloat.geb", _comparison_ty(), _binary_bool("Float.geb")
)
PY_FLOAT_GTB_SPEC = _def_spec(
    "PyFloat.gtb", _comparison_ty(), _binary_bool("Float.gtb")
)
PY_FLOAT_NEQB_SPEC = _def_spec(
    "PyFloat.neqb", _comparison_ty(), _binary_bool("Float.neqb")
)
PY_FLOAT_NEG_SPEC = (
    _def_spec(
        "PyFloat.neg",
        pi((("a", _py_float_ty()),), _py_float_ty()),
        lam(
            (("a", _py_float_ty()),),
            _peel(
                _py_float_ty(),
                "a",
                "value",
                _wrap(app(const_("Float.neg"), "value")),
            ),
        ),
    )
)

PY_FLOAT_ABS_SPEC = (
    _def_spec(
        "PyFloat.abs",
        pi((("a", _py_float_ty()),), _py_float_ty()),
        lam(
            (("a", _py_float_ty()),),
            _peel(
                _py_float_ty(),
                "a",
                "value",
                _wrap(app(const_("Float.abs"), "value")),
            ),
        ),
    )
)

PY_FLOAT_DIV_SPEC = (
    _def_spec(
        "PyFloat.div",
        _result_ty(),
        _binary_checked(
            _py_float_ty(),
            _wrap(_float_op("Float.div", "x", "y")),
            "float division by zero",
        ),
    )
)

PY_FLOAT_FLOOR_DIV_SPEC = (
    _def_spec(
        "PyFloat.floorDiv",
        _result_ty(),
        _binary_checked(
            _py_float_ty(),
            _wrap(_floor_div_value()),
            "float floor division by zero",
        ),
    )
)

PY_FLOAT_MOD_SPEC = (
    _def_spec(
        "PyFloat.mod",
        _result_ty(),
        _binary_checked(_py_float_ty(), _wrap(_mod_value()), "float modulo"),
    )
)

PY_FLOAT_DIVMOD_SPEC = (
    _def_spec(
        "PyFloat.divmod",
        pi(
            (("a", _py_float_ty()), ("b", _py_float_ty())),
            _result_prod_py_float_exception_ty(),
        ),
        _binary_checked(
            _prod_py_float_ty(),
            app(
                const_("Prod.mk", univ_levels=(1, 1)),

                    _py_float_ty(),
                    _py_float_ty(),
                    _wrap(_floor_div_value()),
                    _wrap(_mod_value()),

            ),
            "float divmod()",
        ),
    )
)

# Peel a `PyInt` with `PyInt.casesOn`, binding the wrapped
# `Int` as `binder` in `body`.
def _peel_py_int(result, major, binder, body):
    return app(
        const_(cases_on_name("PyInt"), univ_levels=(1,)),

            lam((("_", _py_int_ty()),), result),
            major,
            lam(((binder, const_("Int")),), body),

    )

# Python `float(int)`: convert with the canonical
# `Float.ofInt`, which returns a signed infinity when the
# magnitude is too large, and turn that infinity into the
# `overflowError` result Python raises. An ordinary
# definition composing the canonical conversion; acceleration
# fires through the unfolding on `Float.ofInt` underneath.
def _make_py_float_of_int_spec():
    result_ty = _result_py_float_exception_ty()
    infinity = _float_const(False, 2047, 0)
    checked = _bool_cases_on_to(
        result_ty,
        _float_op(
            "Float.eqb",
            app(const_("Float.abs"), "converted"),
            infinity,
        ),
        _result_error(
            _py_float_ty(),
            "PyException.overflowError",
            "int too large to convert to float",
        ),
        _result_ok(_py_float_ty(), _wrap("converted")),
    )
    return _def_spec(
        "PyFloat.ofInt",
        pi((("a", _py_int_ty()),), result_ty),
        lam(
            (("a", _py_int_ty()),),
            _peel_py_int(
                result_ty,
                "a",
                "value",
                _let_(
                    "converted",
                    app(const_("Float.ofInt"), "value"),
                    checked,
                ),
            ),
        ),
    )

PY_FLOAT_OF_INT_SPEC = _make_py_float_of_int_spec()


__all__ = [
    "PY_FLOAT_SPEC",
    "PY_FLOAT_TO_FLOAT_SPEC",
    "PY_FLOAT_OF_FLOAT_SPEC",
    "PY_FLOAT_ADD_SPEC",
    "PY_FLOAT_SUB_SPEC",
    "PY_FLOAT_MUL_SPEC",
    "PY_FLOAT_DIV_SPEC",
    "PY_FLOAT_FLOOR_DIV_SPEC",
    "PY_FLOAT_MOD_SPEC",
    "PY_FLOAT_DIVMOD_SPEC",
    "PY_FLOAT_EQB_SPEC",
    "PY_FLOAT_LEB_SPEC",
    "PY_FLOAT_LTB_SPEC",
    "PY_FLOAT_GEB_SPEC",
    "PY_FLOAT_GTB_SPEC",
    "PY_FLOAT_NEQB_SPEC",
    "PY_FLOAT_NEG_SPEC",
    "PY_FLOAT_ABS_SPEC",
    "PY_FLOAT_OF_INT_SPEC",
]
