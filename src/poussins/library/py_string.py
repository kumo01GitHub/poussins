"""Python-string wrapper declarations.

``String`` is the base type, a coded character sequence
(``List UnicodeCodePoint``, surrogates included), which is also
the value domain of Python ``str``. Software wraps that base:
``PyString`` is its own inductive declaration,
``PyString.mk (value : String)``, and the Python-specific
operations are defined on it. The specifications are defined in Python. A
specification carries no primitive information; the wrapper
enters an environment as ordinary, non-primitive declarations
(the software environment, not the standard environment), and
acceleration fires underneath on the wrapped ``String`` literals.

``PyString.getItem`` (Python indexing) and ``PyString.slice``
return ``Result PyString PyException``, following Python: an
out-of-range index is an ``indexError`` result and a zero slice
step is a ``valueError`` result. ``PyString.toString`` /
``PyString.ofString`` are the bridges to and from the base
side. The framework wrapper is ``PyString`` in
``poussins.framework.software``.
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
    rec_name,
)


def _def_spec(name, ty, value):
    return DefinitionSpec(name=name, ty=ty, value=value)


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


def _string_ty():
    return const_("String")


def _code_point_ty():
    return const_("UnicodeCodePoint")


def _list_code_point_ty():
    return app(const_("List", univ_levels=(1,)), _code_point_ty())


def _nat_succ(expr):
    return app(const_("Nat.succ"), expr)


def _nat_cases_on_to(result, major, zero_case, succ_case):
    return app(
        const_(cases_on_name("Nat"), univ_levels=(1,)),
        lam((("_", _nat_ty()),), result),
        major,
        zero_case,
        succ_case,
    )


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


def _list_rec(motive_result, nil_case, cons_case, major):
    return app(
        const_(rec_name("List"), univ_levels=(1, 1)),
        _code_point_ty(),
        lam((("_", _list_code_point_ty()),), motive_result),
        nil_case,
        cons_case,
        major,
    )


def _nat_rec_to(motive, zero_case, succ_case, major):
    return app(
        const_(rec_name("Nat"), univ_levels=(1,)),
        motive,
        zero_case,
        succ_case,
        major,
    )


def _py_string_ty():
    return const_("PyString")

def _py_int_ty():
    return const_("PyInt")

def _option_ty(elem):
    return app(const_("Option", univ_levels=(1,)), elem)

def _result_py_string_ty():
    return app(
        const_("Result", univ_levels=(1, 1)),
        _py_string_ty(), const_("PyException")
    )

def _let_(name, ty, value, body):
    return let_(
        name,
        ty,
        value,
        body,
    )

# Peel a `PyString` with `PyString.casesOn`, binding the wrapped
# `String` as `binder` in `body`.
def _peel_string(result, major, binder, body):
    return app(
        const_(cases_on_name("PyString"), univ_levels=(1,)),

            lam((("_", _py_string_ty()),), result),
            major,
            lam(((binder, _string_ty()),), body),

    )

# Peel a `PyInt` with `PyInt.casesOn`, binding the wrapped `Int`
# as `binder` in `body`.
def _peel_py_int(result, major, binder, body):
    return app(
        const_(cases_on_name("PyInt"), univ_levels=(1,)),

            lam((("_", _py_int_ty()),), result),
            major,
            lam(((binder, _int_ty()),), body),

    )

def _wrap(value):
    return app(const_("PyString.mk"), value)

def _nil():
    return app(
        const_("List.nil", univ_levels=(1,)),
        _code_point_ty()
    )

def _cons(head, tail):
    return app(
        const_("List.cons", univ_levels=(1,)),
        _code_point_ty(), head, tail
    )

def _int_zero():
    return app(const_("Int.ofNat"), const_("Nat.zero"))

def _int_one():
    return app(const_("Int.ofNat"), _nat_succ(const_("Nat.zero")))

def _int_neg_one():
    return app(const_("Int.negSucc"), const_("Nat.zero"))

def _int_op(name, a, b):
    return app(const_(name), a, b)

def _if_bool(result, cond, then_case, else_case):
    return _bool_cases_on_to(result, cond, then_case, else_case)

def _nat_of_int(value):
    return app(const_("PyString.natOfIntAux"), value)

def _clamp_int(lo, hi, value):
    return app(const_("PyString.clampIntAux"), lo, hi, value)

# Python index adjustment: a negative index counts from the end.
def _adjust_index(raw, len):
    return _if_bool(
        _int_ty(),
        _int_op("Int.ltb", raw, _int_zero()),
        _int_op("Int.add", raw, len),
        raw,
    )

def _error_result(exception_ctor, message):
    return app(
        const_("Result.error", univ_levels=(1, 1)),

            _py_string_ty(),
            const_("PyException"),
            app(
                const_(exception_ctor),
                lit(message, as_="String")
            ),

    )

# Case split on an `Option PyInt`, binding the wrapped `Int` of
# the `some` case as `binder` in `some_body`.
def _option_py_int_cases(result, major, none_case, binder, some_body):
    return app(
        const_(cases_on_name("Option"), univ_levels=(1, 1)),

            _py_int_ty(),
            lam((("_", _option_ty(_py_int_ty())),), result),
            major,
            none_case,
            lam(
                (("py_value", _py_int_ty()),),
                _peel_py_int(result, "py_value", binder, some_body),
            ),

    )

PY_STRING_SPEC = InductiveSpec(
    name="PyString",
    ty=SORT_TYPE,
    constructors=((
        "PyString.mk",
        pi((("value", _string_ty()),), _py_string_ty()),
    ),),
)

# Internal list recursions. Not registered with Python; they
# accompany the bundle as ordinary declarations.

PY_STRING_NTH_AUX_SPEC = (
    _def_spec(
        "PyString.nthAux",
        pi(
            (("s", _list_code_point_ty()), ("n", _nat_ty())),
            _option_ty(_code_point_ty()),
        ),
        lam(
            (("s", _list_code_point_ty()),),
            _list_rec(
                pi((("n", _nat_ty()),), _option_ty(_code_point_ty())),
                lam(
                    (("_n", _nat_ty()),),
                    app(
                        const_("Option.none", univ_levels=(1,)),
                        _code_point_ty()
                    ),
                ),
                lam(
                    (
                        ("head", _code_point_ty()),
                        ("_tail", _list_code_point_ty()),
                        ("ih", pi((("n", _nat_ty()),), _option_ty(_code_point_ty()))),
                        ("n", _nat_ty()),
                    ),
                    _nat_cases_on_to(
                        _option_ty(_code_point_ty()),
                        "n",
                        app(
                            const_("Option.some", univ_levels=(1,)),
                            _code_point_ty(), "head"
                        ),
                        lam((("k", _nat_ty()),), app("ih", "k")),
                    ),
                ),
                "s",
            ),
        ),
    )
)

PY_STRING_DROP_AUX_SPEC = (
    _def_spec(
        "PyString.dropAux",
        pi(
            (("s", _list_code_point_ty()), ("n", _nat_ty())),
            _list_code_point_ty(),
        ),
        lam(
            (("s", _list_code_point_ty()),),
            _list_rec(
                pi((("n", _nat_ty()),), _list_code_point_ty()),
                lam((("_n", _nat_ty()),), _nil()),
                lam(
                    (
                        ("head", _code_point_ty()),
                        ("tail", _list_code_point_ty()),
                        ("ih", pi((("n", _nat_ty()),), _list_code_point_ty())),
                        ("n", _nat_ty()),
                    ),
                    _nat_cases_on_to(
                        _list_code_point_ty(),
                        "n",
                        _cons("head", "tail"),
                        lam((("k", _nat_ty()),), app("ih", "k")),
                    ),
                ),
                "s",
            ),
        ),
    )
)

PY_STRING_REVERSE_AUX_SPEC = (
    _def_spec(
        "PyString.reverseAux",
        pi(
            (("s", _list_code_point_ty()), ("acc", _list_code_point_ty())),
            _list_code_point_ty(),
        ),
        lam(
            (("s", _list_code_point_ty()),),
            _list_rec(
                pi((("acc", _list_code_point_ty()),), _list_code_point_ty()),
                lam((("acc", _list_code_point_ty()),), "acc"),
                lam(
                    (
                        ("head", _code_point_ty()),
                        ("_tail", _list_code_point_ty()),
                        (
                            "ih",
                            pi(
                                (("acc", _list_code_point_ty()),),
                                _list_code_point_ty(),
                            ),
                        ),
                        ("acc", _list_code_point_ty()),
                    ),
                    app("ih", _cons("head", "acc")),
                ),
                "s",
            ),
        ),
    )
)

# Every `step`-th element, at most `count` of them.
PY_STRING_STRIDED_AUX_SPEC = (
    _def_spec(
        "PyString.stridedAux",
        pi(
            (
                ("step", _nat_ty()),
                ("count", _nat_ty()),
                ("s", _list_code_point_ty()),
            ),
            _list_code_point_ty(),
        ),
        lam(
            (("step", _nat_ty()), ("count", _nat_ty())),
            _nat_rec_to(
                lam(
                    (("_count", _nat_ty()),),
                    pi((("s", _list_code_point_ty()),), _list_code_point_ty()),
                ),
                lam((("_s", _list_code_point_ty()),), _nil()),
                lam(
                    (
                        ("_k", _nat_ty()),
                        (
                            "ih",
                            pi((("s", _list_code_point_ty()),), _list_code_point_ty()),
                        ),
                        ("s", _list_code_point_ty()),
                    ),
                    _list_rec(
                        _list_code_point_ty(),
                        _nil(),
                        lam(
                            (
                                ("head", _code_point_ty()),
                                ("tail", _list_code_point_ty()),
                                ("_ih_tail", _list_code_point_ty()),
                            ),
                            _cons(
                                "head",
                                app(
                                    "ih",
                                    app(
                                        const_("PyString.dropAux"),

                                            "tail",
                                            app(const_("Nat.pred"), "step"),

                                    )
                                ),
                            ),
                        ),
                        "s",
                    ),
                ),
                "count",
            ),
        ),
    )
)

PY_STRING_REPEAT_AUX_SPEC = (
    _def_spec(
        "PyString.repeatAux",
        pi((("s", _string_ty()), ("n", _nat_ty())), _string_ty()),
        lam(
            (("s", _string_ty()), ("n", _nat_ty())),
            _nat_rec_to(
                lam((("_n", _nat_ty()),), _string_ty()),
                _nil(),
                lam(
                    (("_k", _nat_ty()), ("ih", _string_ty())),
                    app(const_("String.append"), "s", "ih"),
                ),
                "n",
            ),
        ),
    )
)

# The natural number of a non-negative `Int`; negative values
# map to zero. Used after clamping, and for the repetition
# count, where Python treats a non-positive count as empty.
PY_STRING_NAT_OF_INT_AUX_SPEC = (
    _def_spec(
        "PyString.natOfIntAux",
        pi((("value", _int_ty()),), _nat_ty()),
        lam(
            (("value", _int_ty()),),
            _int_cases_on_to(
                _nat_ty(),
                "value",
                lam((("n", _nat_ty()),), "n"),
                lam((("_n", _nat_ty()),), const_("Nat.zero")),
            ),
        ),
    )
)

PY_STRING_CLAMP_INT_AUX_SPEC = (
    _def_spec(
        "PyString.clampIntAux",
        pi(
            (("lo", _int_ty()), ("hi", _int_ty()), ("value", _int_ty())),
            _int_ty(),
        ),
        lam(
            (("lo", _int_ty()), ("hi", _int_ty()), ("value", _int_ty())),
            _if_bool(
                _int_ty(),
                _int_op("Int.leb", "value", "lo"),
                "lo",
                _if_bool(
                    _int_ty(),
                    _int_op("Int.geb", "value", "hi"),
                    "hi",
                    "value",
                ),
            ),
        ),
    )
)

# Bridges and shared operations.

# The bridge to the base side: peel the wrapper.
PY_STRING_TO_STRING_SPEC = (
    _def_spec(
        "PyString.toString",
        pi((("s", _py_string_ty()),), _string_ty()),
        lam(
            (("s", _py_string_ty()),),
            _peel_string(_string_ty(), "s", "value", "value"),
        ),
    )
)

# The bridge from the base side: wrap the value.
PY_STRING_OF_STRING_SPEC = (
    _def_spec(
        "PyString.ofString",
        pi((("value", _string_ty()),), _py_string_ty()),
        lam((("value", _string_ty()),), _wrap("value")),
    )
)

PY_STRING_APPEND_SPEC = (
    _def_spec(
        "PyString.append",
        pi(
            (("s", _py_string_ty()), ("t", _py_string_ty())),
            _py_string_ty(),
        ),
        lam(
            (("s", _py_string_ty()), ("t", _py_string_ty())),
            _peel_string(
                _py_string_ty(),
                "s",
                "x",
                _peel_string(
                    _py_string_ty(),
                    "t",
                    "y",
                    _wrap(app(const_("String.append"), "x", "y")),
                ),
            ),
        ),
    )
)

PY_STRING_LENGTH_SPEC = (
    _def_spec(
        "PyString.length",
        pi((("s", _py_string_ty()),), _nat_ty()),
        lam(
            (("s", _py_string_ty()),),
            _peel_string(
                _nat_ty(),
                "s",
                "value",
                app(const_("String.length"), "value"),
            ),
        ),
    )
)

# Python-specific operations.

# Python indexing `s[i]`: a negative index counts from the
# end, and an out-of-range index is an `indexError` result.
# Named `getItem` after `__getitem__`, since Python
# `str.index` is the substring search, a different operation.
PY_STRING_GET_ITEM_SPEC = (
    _def_spec(
        "PyString.getItem",
        pi(
            (("s", _py_string_ty()), ("i", _py_int_ty())),
            _result_py_string_ty(),
        ),
        lam(
            (("s", _py_string_ty()), ("i", _py_int_ty())),
            _peel_string(
                _result_py_string_ty(),
                "s",
                "value",
                _peel_py_int(
                    _result_py_string_ty(),
                    "i",
                    "index",
                    _let_(
                        "len",
                        _int_ty(),
                        app(
                            const_("Int.ofNat"),
                            app(const_("String.length"), "value")
                        ),
                        _let_(
                            "adjusted",
                            _int_ty(),
                            _adjust_index("index", "len"),
                            _if_bool(
                                _result_py_string_ty(),
                                app(
                                    const_("Bool.and"),

                                        _int_op("Int.leb", _int_zero(), "adjusted"),
                                        _int_op("Int.ltb", "adjusted", "len"),

                                ),
                                app(
                                    const_(cases_on_name("Option"), univ_levels=(1, 1)),

                                        _code_point_ty(),
                                        lam(
                                            (("_", _option_ty(_code_point_ty())),),
                                            _result_py_string_ty(),
                                        ),
                                        app(
                                            const_("PyString.nthAux"),
                                            "value", _nat_of_int("adjusted")
                                        ),
                                        _error_result(
                                            "PyException.indexError",
                                            "string index out of range",
                                        ),
                                        lam(
                                            (("head", _code_point_ty()),),
                                            _result_ok(
                                                _py_string_ty(),
                                                _wrap(_cons("head", _nil())),
                                            ),
                                        ),

                                ),
                                _error_result(
                                    "PyException.indexError",
                                    "string index out of range",
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        ),
    )
)

# Python slicing `s[start:stop:step]`, with `Option PyInt`
# bounds: `none` is the omitted bound. Indices clamp, a
# negative step walks backwards, and a zero step is a
# `valueError` result.
def _make_py_string_slice_spec():
    # The number of selected indices, `ceil(span / step)` for a
    # positive span, else zero. All values are `Int` expressions.
    def _count(span, step):
        return _if_bool(
                _int_ty(),
                _int_op("Int.ltb", _int_zero(), span),
                _int_op(
                    "Int.div",
                    _int_op("Int.add", span, _int_op("Int.sub", step, _int_one())),
                    step,
                ),
                _int_zero(),
            )
    return _def_spec(
        "PyString.slice",
        pi(
            (
                ("s", _py_string_ty()),
                ("start", _option_ty(_py_int_ty())),
                ("stop", _option_ty(_py_int_ty())),
                ("step", _option_ty(_py_int_ty())),
            ),
            _result_py_string_ty(),
        ),
        lam(
            (
                ("s", _py_string_ty()),
                ("start", _option_ty(_py_int_ty())),
                ("stop", _option_ty(_py_int_ty())),
                ("step", _option_ty(_py_int_ty())),
            ),
            _peel_string(
                _result_py_string_ty(),
                "s",
                "value",
                _let_(
                    "len",
                    _int_ty(),
                    app(
                        const_("Int.ofNat"),
                        app(const_("String.length"), "value")
                    ),
                    _let_(
                        "step_value",
                        _int_ty(),
                        _option_py_int_cases(
                            _int_ty(),
                            "step",
                            _int_one(),
                            "given_step",
                            "given_step",
                        ),
                        _if_bool(
                            _result_py_string_ty(),
                            _int_op("Int.eqb", "step_value", _int_zero()),
                            _error_result(
                        "PyException.valueError", "slice step cannot be zero"
                    ),
                            _if_bool(
                                _result_py_string_ty(),
                                _int_op("Int.gtb", "step_value", _int_zero()),
                                # Positive step: clamp into [0, len].
                                _let_(
                                    "start_index",
                                    _int_ty(),
                                    _clamp_int(
                                        _int_zero(),
                                        "len",
                                        _option_py_int_cases(
                                            _int_ty(),
                                            "start",
                                            _int_zero(),
                                            "given_start",
                                            _adjust_index("given_start", "len"),
                                        ),
                                    ),
                                    _let_(
                                        "stop_index",
                                        _int_ty(),
                                        _clamp_int(
                                            _int_zero(),
                                            "len",
                                            _option_py_int_cases(
                                                _int_ty(),
                                                "stop",
                                                "len",
                                                "given_stop",
                                                _adjust_index("given_stop", "len"),
                                            ),
                                        ),
                                        _result_ok(
                                            _py_string_ty(),
                                            _wrap(app(
                                                const_("PyString.stridedAux"),

                                                    _nat_of_int("step_value"),
                                                    _nat_of_int(_count(
                                                        _int_op(
                                                            "Int.sub",
                                                            "stop_index",
                                                            "start_index",
                                                        ),
                                                        "step_value",
                                                    )),
                                                    app(
                                                        const_("PyString.dropAux"),

                                                            "value",
                                                            _nat_of_int("start_index"),

                                                    ),

                                            )),
                                        ),
                                    ),
                                ),
                                # Negative step: clamp into [-1, len - 1]
                                # and walk the reversed string forwards.
                                _let_(
                                    "start_index",
                                    _int_ty(),
                                    _clamp_int(
                                        _int_neg_one(),
                                        _int_op("Int.sub", "len", _int_one()),
                                        _option_py_int_cases(
                                            _int_ty(),
                                            "start",
                                            _int_op("Int.sub", "len", _int_one()),
                                            "given_start",
                                            _adjust_index("given_start", "len"),
                                        ),
                                    ),
                                    _let_(
                                        "stop_index",
                                        _int_ty(),
                                        _clamp_int(
                                            _int_neg_one(),
                                            _int_op("Int.sub", "len", _int_one()),
                                            _option_py_int_cases(
                                                _int_ty(),
                                                "stop",
                                                _int_neg_one(),
                                                "given_stop",
                                                _adjust_index("given_stop", "len"),
                                            ),
                                        ),
                                        _result_ok(
                                            _py_string_ty(),
                                            _wrap(app(
                                                const_("PyString.stridedAux"),

                                                    _nat_of_int(app(
                                                        const_("Int.neg"),
                                                        "step_value"
                                                    )),
                                                    _nat_of_int(_count(
                                                        _int_op(
                                                            "Int.sub",
                                                            "start_index",
                                                            "stop_index",
                                                        ),
                                                        app(
                                                            const_("Int.neg"),
                                                            "step_value"
                                                        ),
                                                    )),
                                                    app(
                                                        const_("PyString.dropAux"),

                                                            app(
                                                                const_("PyString.reverseAux"),
                                                                "value", _nil()
                                                            ),
                                                            _nat_of_int(_int_op(
                                                                "Int.sub",
                                                                _int_op(
                                                                    "Int.sub",
                                                                    "len",
                                                                    _int_one(),
                                                                ),
                                                                "start_index",
                                                            )),

                                                    ),

                                            )),
                                        ),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        ),
    )

PY_STRING_SLICE_SPEC = _make_py_string_slice_spec()

# Python repetition `s * n`: a non-positive count is the empty
# string.
PY_STRING_REPEAT_SPEC = (
    _def_spec(
        "PyString.repeat",
        pi(
            (("s", _py_string_ty()), ("n", _py_int_ty())),
            _py_string_ty(),
        ),
        lam(
            (("s", _py_string_ty()), ("n", _py_int_ty())),
            _peel_string(
                _py_string_ty(),
                "s",
                "value",
                _peel_py_int(
                    _py_string_ty(),
                    "n",
                    "count",
                    _wrap(app(
                        const_("PyString.repeatAux"),
                        "value", _nat_of_int("count")
                    )),
                ),
            ),
        ),
    )
)


__all__ = [
    "PY_STRING_SPEC",
    "PY_STRING_TO_STRING_SPEC",
    "PY_STRING_OF_STRING_SPEC",
    "PY_STRING_APPEND_SPEC",
    "PY_STRING_LENGTH_SPEC",
    "PY_STRING_GET_ITEM_SPEC",
    "PY_STRING_SLICE_SPEC",
    "PY_STRING_REPEAT_SPEC",
]
