"""Python-integer wrapper declarations.

Software wraps mathematics: ``PyInt`` is its own inductive
declaration, ``PyInt.mk (value : Int)``, wrapping the
mathematical ``Int``. The specifications are defined in Python. A
specification carries no primitive information; the wrapper
enters an environment as ordinary, non-primitive declarations
(the software environment, not the standard environment), and
acceleration fires underneath on the wrapped ``Int`` literals.

``PyInt.div`` / ``PyInt.mod`` / ``PyInt.divmod`` (the pair,
``Result (Prod PyInt PyInt) PyException``) / ``PyInt.shiftLeft`` /
``PyInt.shiftRight`` return ``Result PyInt PyException``,
following Python. ``PyInt.pow`` returns ``Result (Sum PyInt
PyFloat) PyException``: a non-negative exponent gives the exact
``PyInt`` power, a negative exponent the correctly rounded
``PyFloat`` reciprocal power, and a zero base at a negative
exponent the zero-division error. It needs ``Sum`` and the
``Float`` declarations, so it is registered after them in the
software environment, where its dependencies are complete.
``PyInt.toInt`` / ``PyInt.ofInt`` are the bridges to and from
the mathematical side. ``PyInt.ofFloat``
is Python ``int(float)``, returning ``Result PyInt
PyException``: truncation toward zero, with an infinity the
``overflowError`` result and a NaN the ``valueError`` result;
it is registered with the software declarations. The framework
wrapper is ``PyInt`` in ``poussins.framework.software``.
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


def _bool_const(value):
    return const_("Bool.true" if value else "Bool.false")


def _nat_op(name, a, b):
    return app(const_(name), a, b)


def _result_ok(ty, value):
    return app(
        const_("Result.ok", univ_levels=(1, 1)),
        ty,
        const_("PyException"),
        value,
    )


def _nat_ty():
    return const_("Nat")


def _int_ty():
    return const_("Int")


def _bool_ty():
    return const_("Bool")


def _float_ty():
    return const_("Float")


def _nat_succ(expr):
    return app(const_("Nat.succ"), expr)


def _int_cases_on_to(result, major, of_nat_case, neg_succ_case):
    return app(
        const_(cases_on_name("Int"), univ_levels=(1,)),
        lam((("_", _int_ty()),), result),
        major,
        of_nat_case,
        neg_succ_case,
    )


def _bool_cases_on_to(result, major, true_case, false_case):
    return app(
        const_(cases_on_name("Bool"), univ_levels=(1,)),
        lam((("_", _bool_ty()),), result),
        major,
        true_case,
        false_case,
    )


def _py_int_ty():
    return const_("PyInt")

def _result_py_int_exception_ty():
    return app(
        const_("Result", univ_levels=(1, 1)),
        _py_int_ty(), const_("PyException")
    )

def _prod_py_int_ty():
    return app(
        const_("Prod", univ_levels=(1, 1)),
        _py_int_ty(), _py_int_ty()
    )

def _result_prod_py_int_exception_ty():
    return app(
        const_("Result", univ_levels=(1, 1)),
        _prod_py_int_ty(), const_("PyException")
    )

def _py_float_ty():
    return const_("PyFloat")

def _sum_py_int_py_float_ty():
    return app(
        const_("Sum", univ_levels=(1, 1)),
        _py_int_ty(), _py_float_ty()
    )

def _result_sum_py_int_py_float_exception_ty():
    return app(
        const_("Result", univ_levels=(1, 1)),
        _sum_py_int_py_float_ty(), const_("PyException")
    )

def _sum_inl(value):
    return app(
        const_("Sum.inl", univ_levels=(1, 1)),
        _py_int_ty(), _py_float_ty(), value
    )

def _sum_inr(value):
    return app(
        const_("Sum.inr", univ_levels=(1, 1)),
        _py_int_ty(), _py_float_ty(), value
    )

def _nat_lit(value):
    return lit(value, as_="Nat")

PY_INT_SPEC = InductiveSpec(
    name="PyInt",
    ty=SORT_TYPE,
    constructors=((
        "PyInt.mk",
        pi((("value", _int_ty()),), _py_int_ty()),
    ),),
)

# Peel a `PyInt` with `PyInt.casesOn`, binding the wrapped `Int`
# as `binder` in `body`.
def _peel(result, major, binder, body):
    return app(
        const_(cases_on_name("PyInt"), univ_levels=(1,)),

            lam((("_", _py_int_ty()),), result),
            major,
            lam(((binder, _int_ty()),), body),

    )

def _wrap(value):
    return app(const_("PyInt.mk"), value)

def _int_op(name, a, b):
    return app(const_(name), a, b)

# `fun a b => PyInt.mk (Int.<op> a.value b.value)`.
def _binary_wrap(int_op_name):
    return lam(
        (("a", _py_int_ty()), ("b", _py_int_ty())),
        _peel(
            _py_int_ty(),
            "a",
            "x",
            _peel(
                _py_int_ty(),
                "b",
                "y",
                _wrap(_int_op(int_op_name, "x", "y")),
            ),
        ),
    )

# `fun a b => Int.<op> a.value b.value` for `Bool`-returning
# comparisons.
def _binary_bool(int_op_name):
    return lam(
        (("a", _py_int_ty()), ("b", _py_int_ty())),
        _peel(
            _bool_ty(),
            "a",
            "x",
            _peel(
                _bool_ty(),
                "b",
                "y",
                _int_op(int_op_name, "x", "y"),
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

# `fun a b => if Int.eqb b.value 0 then error else
# ok (PyInt.mk (Int.<op> a.value b.value))`, returning
# `Result PyInt PyException`. The zero-denominator check is
# the Python deviation; the mathematical operation underneath
# is primitive, so acceleration fires through the unfolding.
def _binary_checked(int_op_name, message):
    zero = app(const_("Int.ofNat"), const_("Nat.zero"))
    return lam(
        (("a", _py_int_ty()), ("b", _py_int_ty())),
        _peel(
            _result_py_int_exception_ty(),
            "a",
            "x",
            _peel(
                _result_py_int_exception_ty(),
                "b",
                "y",
                _bool_cases_on_to(
                    _result_py_int_exception_ty(),
                    _int_op("Int.eqb", "y", zero),
                    _result_error(
                        _py_int_ty(), "PyException.zeroDivisionError", message
                    ),
                    _result_ok(_py_int_ty(), _wrap(_int_op(int_op_name, "x", "y"))),
                ),
            ),
        ),
    )

# `fun a b => if Int.eqb b.value 0 then error else
# ok (Prod.mk (PyInt.mk (Int.div a.value b.value))
# (PyInt.mk (Int.mod a.value b.value)))`, returning
# `Result (Prod PyInt PyInt) PyException`: Python `divmod`.
# The pair is built from the same mathematical operations
# `PyInt.div` / `PyInt.mod` compose, so acceleration fires
# through the unfolding on both components.
def _binary_divmod():
    zero = app(const_("Int.ofNat"), const_("Nat.zero"))
    pair = app(
        const_("Prod.mk", univ_levels=(1, 1)),

            _py_int_ty(),
            _py_int_ty(),
            _wrap(_int_op("Int.div", "x", "y")),
            _wrap(_int_op("Int.mod", "x", "y")),

    )
    return lam(
        (("a", _py_int_ty()), ("b", _py_int_ty())),
        _peel(
            _result_prod_py_int_exception_ty(),
            "a",
            "x",
            _peel(
                _result_prod_py_int_exception_ty(),
                "b",
                "y",
                _bool_cases_on_to(
                    _result_prod_py_int_exception_ty(),
                    _int_op("Int.eqb", "y", zero),
                    _result_error(
                        _prod_py_int_ty(),
                        "PyException.zeroDivisionError",
                        "integer division or modulo by zero",
                    ),
                    _result_ok(_prod_py_int_ty(), pair),
                ),
            ),
        ),
    )

# `fun a b => match b.value with | Int.ofNat n =>
# ok (PyInt.mk (Int.<op> a.value n)) | Int.negSucc _ =>
# error`, returning `Result PyInt PyException`. Python takes
# an `Int` shift amount and raises `ValueError` for a
# negative count; the mathematical shift takes a `Nat`.
def _binary_shift(int_op_name):
    return lam(
        (("a", _py_int_ty()), ("b", _py_int_ty())),
        _peel(
            _result_py_int_exception_ty(),
            "a",
            "x",
            _peel(
                _result_py_int_exception_ty(),
                "b",
                "y",
                _int_cases_on_to(
                    _result_py_int_exception_ty(),
                    "y",
                    lam(
                        (("n", _nat_ty()),),
                        _result_ok(_py_int_ty(), _wrap(_int_op(int_op_name, "x", "n"))),
                    ),
                    lam(
                        (("_", _nat_ty()),),
                        _result_error(
                            _py_int_ty(),
                            "PyException.valueError",
                            "negative shift count",
                        ),
                    ),
                ),
            ),
        ),
    )

def _binary_ty():
    return pi((("a", _py_int_ty()), ("b", _py_int_ty())), _py_int_ty())

def _comparison_ty():
    return pi((("a", _py_int_ty()), ("b", _py_int_ty())), _bool_ty())

def _result_ty():
    return pi(
        (("a", _py_int_ty()), ("b", _py_int_ty())),
        _result_py_int_exception_ty(),
    )

# The bridge to the mathematical side: peel the wrapper.
PY_INT_TO_INT_SPEC = (
    _def_spec(
        "PyInt.toInt",
        pi((("a", _py_int_ty()),), _int_ty()),
        lam(
            (("a", _py_int_ty()),),
            _peel(_int_ty(), "a", "value", "value"),
        ),
    )
)

# The bridge from the mathematical side: wrap the value.
PY_INT_OF_INT_SPEC = (
    _def_spec(
        "PyInt.ofInt",
        pi((("value", _int_ty()),), _py_int_ty()),
        lam((("value", _int_ty()),), _wrap("value")),
    )
)

PY_INT_ADD_SPEC = _def_spec("PyInt.add", _binary_ty(), _binary_wrap("Int.add"))
PY_INT_SUB_SPEC = _def_spec("PyInt.sub", _binary_ty(), _binary_wrap("Int.sub"))
PY_INT_MUL_SPEC = _def_spec("PyInt.mul", _binary_ty(), _binary_wrap("Int.mul"))
PY_INT_EQB_SPEC = _def_spec("PyInt.eqb", _comparison_ty(), _binary_bool("Int.eqb"))
PY_INT_LEB_SPEC = _def_spec("PyInt.leb", _comparison_ty(), _binary_bool("Int.leb"))
PY_INT_LTB_SPEC = _def_spec("PyInt.ltb", _comparison_ty(), _binary_bool("Int.ltb"))
PY_INT_GEB_SPEC = _def_spec("PyInt.geb", _comparison_ty(), _binary_bool("Int.geb"))
PY_INT_GTB_SPEC = _def_spec("PyInt.gtb", _comparison_ty(), _binary_bool("Int.gtb"))
PY_INT_NEQB_SPEC = _def_spec("PyInt.neqb", _comparison_ty(), _binary_bool("Int.neqb"))
PY_INT_GCD_SPEC = _def_spec("PyInt.gcd", _binary_ty(), _binary_wrap("Int.gcd"))
PY_INT_LAND_SPEC = _def_spec("PyInt.land", _binary_ty(), _binary_wrap("Int.land"))
PY_INT_LOR_SPEC = _def_spec("PyInt.lor", _binary_ty(), _binary_wrap("Int.lor"))
PY_INT_XOR_SPEC = _def_spec("PyInt.xor", _binary_ty(), _binary_wrap("Int.xor"))
# The `Float` value of the exact rational
# `1 / mag ^ k` with the given sign, rounded to binary64
# nearest even (subnormal results and underflow to a signed
# zero included), for `mag >= 1` and `k >= 1`. The rounding
# is the canonical `Float.reciprocalNat` over `Nat.pow`,
# with `Float.neg` carrying the sign; both accelerate
# underneath on literals. When `mag >= 2` and `k >= 1075`
# the exact value is at most `2 ^ -1075`, half the smallest
# subnormal, so it rounds to a signed zero (the halfway
# case `2 ^ -1075` itself rounds to the even zero); stating
# that case directly keeps a huge exponent from
# materializing `mag ^ k` only to underflow.
def _reciprocal_pow_float(sign, mag, k):
    underflows = app(
        const_("Bool.and"),

            _nat_op("Nat.leb", _nat_lit(1075), k),
            _nat_op("Nat.leb", _nat_lit(2), mag),

    )
    signed_zero = app(
        const_("Float.mk"),
        sign, const_("Nat.zero"), const_("Nat.zero")
    )
    reciprocal = app(
        const_("Float.reciprocalNat"),
        _nat_op("Nat.pow", mag, k)
    )
    signed = _bool_cases_on_to(
        _float_ty(),
        sign,
        app(const_("Float.neg"), reciprocal),
        reciprocal,
    )
    return _bool_cases_on_to(_float_ty(), underflows, signed_zero, signed)

# `fun a b => match b.value with | Int.ofNat n =>
# ok (Sum.inl (PyInt.mk (Int.pow a.value n)))
# | Int.negSucc m => match a.value with
#   | Int.ofNat 0 => error
#   | Int.ofNat mag => ok (Sum.inr (PyFloat.mk (1 / mag ^ (m + 1))))
#   | Int.negSucc magPred =>
#     ok (Sum.inr (PyFloat.mk (-(1 / (magPred + 1) ^ (m + 1))
#       when m + 1 is odd)))`, returning
# `Result (Sum PyInt PyFloat) PyException`: Python `**`.
# The non-negative side is the exact mathematical power; the
# negative side is the exact reciprocal power rounded to
# binary64, as `reciprocal_pow_float` states.
def _pow_value():
    result_ty = _result_sum_py_int_py_float_exception_ty()
    def k():
        return _nat_succ("m")
    negative = _int_cases_on_to(
        result_ty,
        "x",
        lam(
            (("mag", _nat_ty()),),
            _bool_cases_on_to(
                result_ty,
                _nat_op("Nat.eqb", "mag", const_("Nat.zero")),
                _result_error(
                    _sum_py_int_py_float_ty(),
                    "PyException.zeroDivisionError",
                    "0.0 cannot be raised to a negative power",
                ),
                _result_ok(
                    _sum_py_int_py_float_ty(),
                    _sum_inr(app(
                        const_("PyFloat.mk"),
                        _reciprocal_pow_float(_bool_const(False), "mag", k())
                    )),
                ),
            ),
        ),
        lam(
            (("magPred", _nat_ty()),),
            _result_ok(
                _sum_py_int_py_float_ty(),
                _sum_inr(app(
                    const_("PyFloat.mk"),
                    _reciprocal_pow_float(
                        _nat_op(
                            "Nat.eqb",
                            _nat_op("Nat.mod", k(), _nat_lit(2)),
                            _nat_lit(1),
                        ),
                        _nat_succ("magPred"),
                        k(),
                    )
                )),
            ),
        ),
    )
    return lam(
        (("a", _py_int_ty()), ("b", _py_int_ty())),
        _peel(
            result_ty,
            "a",
            "x",
            _peel(
                result_ty,
                "b",
                "y",
                _int_cases_on_to(
                    result_ty,
                    "y",
                    lam(
                        (("n", _nat_ty()),),
                        _result_ok(
                            _sum_py_int_py_float_ty(),
                            _sum_inl(_wrap(_int_op("Int.pow", "x", "n"))),
                        ),
                    ),
                    lam((("m", _nat_ty()),), negative),
                ),
            ),
        ),
    )

PY_INT_POW_SPEC = (
    _def_spec(
        "PyInt.pow",
        pi(
            (("a", _py_int_ty()), ("b", _py_int_ty())),
            _result_sum_py_int_py_float_exception_ty(),
        ),
        _pow_value(),
    )
)

PY_INT_NEG_SPEC = (
    _def_spec(
        "PyInt.neg",
        pi((("a", _py_int_ty()),), _py_int_ty()),
        lam(
            (("a", _py_int_ty()),),
            _peel(
                _py_int_ty(),
                "a",
                "value",
                _wrap(app(const_("Int.neg"), "value")),
            ),
        ),
    )
)

PY_INT_ABS_SPEC = (
    _def_spec(
        "PyInt.abs",
        pi((("a", _py_int_ty()),), _py_int_ty()),
        lam(
            (("a", _py_int_ty()),),
            _peel(
                _py_int_ty(),
                "a",
                "value",
                _wrap(app(const_("Int.abs"), "value")),
            ),
        ),
    )
)

PY_INT_DIV_SPEC = (
    _def_spec(
        "PyInt.div",
        _result_ty(),
        _binary_checked("Int.div", "integer division or modulo by zero"),
    )
)

PY_INT_MOD_SPEC = (
    _def_spec(
        "PyInt.mod",
        _result_ty(),
        _binary_checked("Int.mod", "integer modulo by zero"),
    )
)

PY_INT_DIVMOD_SPEC = (
    _def_spec(
        "PyInt.divmod",
        pi(
            (("a", _py_int_ty()), ("b", _py_int_ty())),
            _result_prod_py_int_exception_ty(),
        ),
        _binary_divmod(),
    )
)

PY_INT_SHIFT_LEFT_SPEC = (
    _def_spec(
        "PyInt.shiftLeft",
        _result_ty(),
        _binary_shift("Int.shiftLeft"),
    )
)

PY_INT_SHIFT_RIGHT_SPEC = (
    _def_spec(
        "PyInt.shiftRight",
        _result_ty(),
        _binary_shift("Int.shiftRight"),
    )
)

# Peel a `PyFloat` with `PyFloat.casesOn`, binding the
# wrapped `Float` as `binder` in `body`.
def _peel_py_float(result, major, binder, body):
    return app(
        const_(cases_on_name("PyFloat"), univ_levels=(1,)),

            lam((("_", _py_float_ty()),), result),
            major,
            lam(((binder, _float_ty()),), body),

    )

# Python `int(float)`: truncation toward zero through the
# canonical `Int.ofFloat`. Its `Option.none` covers both an
# infinity and a NaN, which Python raises as different
# exceptions, so the NaN case is checked first with
# `Float.neqb` (True exactly for a NaN operand); a remaining
# `Option.none` is an infinity and becomes the
# `overflowError` result. An ordinary definition composing
# the canonical conversion; acceleration fires through the
# unfolding on `Int.ofFloat` underneath.
def _make_py_int_of_float_spec():
    result_ty = _result_py_int_exception_ty()
    option_int_ty = app(const_("Option", univ_levels=(1,)), _int_ty())
    converted = app(
        const_(cases_on_name("Option"), univ_levels=(1, 1)),

            _int_ty(),
            lam((("_", option_int_ty),), result_ty),
            app(const_("Int.ofFloat"), "value"),
            _result_error(
                _py_int_ty(),
                "PyException.overflowError",
                "cannot convert float infinity to integer",
            ),
            lam(
                (("truncated", _int_ty()),),
                _result_ok(_py_int_ty(), _wrap("truncated")),
            ),

    )
    checked = _bool_cases_on_to(
        result_ty,
        app(const_("Float.neqb"), "value", "value"),
        _result_error(
            _py_int_ty(),
            "PyException.valueError",
            "cannot convert float NaN to integer",
        ),
        converted,
    )
    return _def_spec(
        "PyInt.ofFloat",
        pi((("a", _py_float_ty()),), result_ty),
        lam(
            (("a", _py_float_ty()),),
            _peel_py_float(result_ty, "a", "value", checked),
        ),
    )

PY_INT_OF_FLOAT_SPEC = _make_py_int_of_float_spec()


__all__ = [
    "PY_INT_SPEC",
    "PY_INT_TO_INT_SPEC",
    "PY_INT_OF_INT_SPEC",
    "PY_INT_ADD_SPEC",
    "PY_INT_SUB_SPEC",
    "PY_INT_MUL_SPEC",
    "PY_INT_DIV_SPEC",
    "PY_INT_MOD_SPEC",
    "PY_INT_DIVMOD_SPEC",
    "PY_INT_POW_SPEC",
    "PY_INT_EQB_SPEC",
    "PY_INT_LEB_SPEC",
    "PY_INT_LTB_SPEC",
    "PY_INT_GEB_SPEC",
    "PY_INT_GTB_SPEC",
    "PY_INT_NEQB_SPEC",
    "PY_INT_NEG_SPEC",
    "PY_INT_ABS_SPEC",
    "PY_INT_GCD_SPEC",
    "PY_INT_LAND_SPEC",
    "PY_INT_LOR_SPEC",
    "PY_INT_XOR_SPEC",
    "PY_INT_SHIFT_LEFT_SPEC",
    "PY_INT_SHIFT_RIGHT_SPEC",
    "PY_INT_OF_FLOAT_SPEC",
]
