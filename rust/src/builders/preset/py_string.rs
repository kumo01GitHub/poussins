//! `PyString` bundle specifications: the software wrapper over
//! `String`.
//!
//! `String` is the base type, a coded character sequence in the
//! Unicode Standard's terms (`List UnicodeCodePoint`, surrogates
//! included), which is also the value domain of Python `str`.
//! Software wraps that base: `PyString` is its own inductive
//! declaration, `PyString.mk (value : String)`, and the
//! Python-specific operations -- indexing, slicing, repetition --
//! are defined on `PyString`, following Python semantics exactly
//! (negative indices count from the end, slices clamp, a zero
//! slice step and an out-of-range index are `PyException`
//! results). Shared operations (`append`, `length`) exist on both
//! sides. `PyString` is not primitive; acceleration still fires
//! underneath on the wrapped `String` literals.
//!
//! The internal `*Aux` definitions are the list recursions the
//! operations are built from; they accompany the bundle as
//! ordinary declarations and are not registered with Python.

use std::sync::{Arc, LazyLock};

use pyo3::prelude::*;

use super::helper::{def_spec, result_ok};
use crate::ast::expr::{Expr, Literal};
use crate::ast::ops::bind;
use crate::builders::expr::spec_expr::{
    app, bool_cases_on_to, code_point_ty, const_, const_at, fvar, int_cases_on_to, int_ty, lam,
    list_code_point_ty, list_rec, nat_cases_on_to, nat_rec_to, nat_succ, nat_ty, pi, sort_type,
    string_ty, type_level,
};
use crate::elaborator::declaration::cases_on_name;
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

fn py_string_ty() -> Expr {
    const_("PyString")
}

fn py_int_ty() -> Expr {
    const_("PyInt")
}

fn option_ty(elem: Expr) -> Expr {
    app(const_at("Option", vec![type_level()]), vec![elem])
}

fn result_py_string_ty() -> Expr {
    app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![py_string_ty(), const_("PyException")],
    )
}

fn let_(name: &str, ty: Expr, value: Expr, body: Expr) -> Expr {
    Expr::let_(
        name,
        Arc::new(ty),
        Arc::new(value),
        Arc::new(bind(&body, name)),
    )
}

/// Peel a `PyString` with `PyString.casesOn`, binding the wrapped
/// `String` as `binder` in `body`.
fn peel_string(result: Expr, major: Expr, binder: &str, body: Expr) -> Expr {
    app(
        const_at(&cases_on_name("PyString"), vec![type_level()]),
        vec![
            lam(vec![("_", py_string_ty())], result),
            major,
            lam(vec![(binder, string_ty())], body),
        ],
    )
}

/// Peel a `PyInt` with `PyInt.casesOn`, binding the wrapped `Int`
/// as `binder` in `body`.
fn peel_py_int(result: Expr, major: Expr, binder: &str, body: Expr) -> Expr {
    app(
        const_at(&cases_on_name("PyInt"), vec![type_level()]),
        vec![
            lam(vec![("_", py_int_ty())], result),
            major,
            lam(vec![(binder, int_ty())], body),
        ],
    )
}

fn wrap(value: Expr) -> Expr {
    app(const_("PyString.mk"), vec![value])
}

fn nil() -> Expr {
    app(
        const_at("List.nil", vec![type_level()]),
        vec![code_point_ty()],
    )
}

fn cons(head: Expr, tail: Expr) -> Expr {
    app(
        const_at("List.cons", vec![type_level()]),
        vec![code_point_ty(), head, tail],
    )
}

fn int_zero() -> Expr {
    app(const_("Int.ofNat"), vec![const_("Nat.zero")])
}

fn int_one() -> Expr {
    app(const_("Int.ofNat"), vec![nat_succ(const_("Nat.zero"))])
}

fn int_neg_one() -> Expr {
    app(const_("Int.negSucc"), vec![const_("Nat.zero")])
}

fn int_op(name: &str, a: Expr, b: Expr) -> Expr {
    app(const_(name), vec![a, b])
}

fn if_bool(result: Expr, cond: Expr, then_case: Expr, else_case: Expr) -> Expr {
    bool_cases_on_to(result, cond, then_case, else_case)
}

fn nat_of_int(value: Expr) -> Expr {
    app(const_("PyString.natOfIntAux"), vec![value])
}

fn clamp_int(lo: Expr, hi: Expr, value: Expr) -> Expr {
    app(const_("PyString.clampIntAux"), vec![lo, hi, value])
}

/// Python index adjustment: a negative index counts from the end.
fn adjust_index(raw: Expr, len: Expr) -> Expr {
    if_bool(
        int_ty(),
        int_op("Int.ltb", raw.clone(), int_zero()),
        int_op("Int.add", raw.clone(), len),
        raw,
    )
}

fn error_result(exception_ctor: &str, message: &str) -> Expr {
    app(
        const_at("Result.error", vec![type_level(), type_level()]),
        vec![
            py_string_ty(),
            const_("PyException"),
            app(
                const_(exception_ctor),
                vec![Expr::lit(Literal::String(
                    message.chars().map(|c| c as u32).collect(),
                ))],
            ),
        ],
    )
}

/// Case split on an `Option PyInt`, binding the wrapped `Int` of
/// the `some` case as `binder` in `some_body`.
fn option_py_int_cases(
    result: Expr,
    major: Expr,
    none_case: Expr,
    binder: &str,
    some_body: Expr,
) -> Expr {
    app(
        const_at(&cases_on_name("Option"), vec![type_level(), type_level()]),
        vec![
            py_int_ty(),
            lam(vec![("_", option_ty(py_int_ty()))], result.clone()),
            major,
            none_case,
            lam(
                vec![("py_value", py_int_ty())],
                peel_py_int(result, fvar("py_value"), binder, some_body),
            ),
        ],
    )
}

pub(crate) static PY_STRING_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "PyString".to_string(),
    ty: sort_type(),
    constructors: vec![(
        "PyString.mk".to_string(),
        pi(vec![("value", string_ty())], py_string_ty()),
    )],
});

// Internal list recursions. Not registered with Python; they
// accompany the bundle as ordinary declarations.

pub(crate) static PY_STRING_NTH_AUX_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.nthAux",
        pi(
            vec![("s", list_code_point_ty()), ("n", nat_ty())],
            option_ty(code_point_ty()),
        ),
        lam(
            vec![("s", list_code_point_ty())],
            list_rec(
                pi(vec![("n", nat_ty())], option_ty(code_point_ty())),
                lam(
                    vec![("_n", nat_ty())],
                    app(
                        const_at("Option.none", vec![type_level()]),
                        vec![code_point_ty()],
                    ),
                ),
                lam(
                    vec![
                        ("head", code_point_ty()),
                        ("_tail", list_code_point_ty()),
                        ("ih", pi(vec![("n", nat_ty())], option_ty(code_point_ty()))),
                        ("n", nat_ty()),
                    ],
                    nat_cases_on_to(
                        option_ty(code_point_ty()),
                        fvar("n"),
                        app(
                            const_at("Option.some", vec![type_level()]),
                            vec![code_point_ty(), fvar("head")],
                        ),
                        lam(vec![("k", nat_ty())], app(fvar("ih"), vec![fvar("k")])),
                    ),
                ),
                fvar("s"),
            ),
        ),
    )
});

pub(crate) static PY_STRING_DROP_AUX_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.dropAux",
        pi(
            vec![("s", list_code_point_ty()), ("n", nat_ty())],
            list_code_point_ty(),
        ),
        lam(
            vec![("s", list_code_point_ty())],
            list_rec(
                pi(vec![("n", nat_ty())], list_code_point_ty()),
                lam(vec![("_n", nat_ty())], nil()),
                lam(
                    vec![
                        ("head", code_point_ty()),
                        ("tail", list_code_point_ty()),
                        ("ih", pi(vec![("n", nat_ty())], list_code_point_ty())),
                        ("n", nat_ty()),
                    ],
                    nat_cases_on_to(
                        list_code_point_ty(),
                        fvar("n"),
                        cons(fvar("head"), fvar("tail")),
                        lam(vec![("k", nat_ty())], app(fvar("ih"), vec![fvar("k")])),
                    ),
                ),
                fvar("s"),
            ),
        ),
    )
});

pub(crate) static PY_STRING_REVERSE_AUX_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.reverseAux",
        pi(
            vec![("s", list_code_point_ty()), ("acc", list_code_point_ty())],
            list_code_point_ty(),
        ),
        lam(
            vec![("s", list_code_point_ty())],
            list_rec(
                pi(vec![("acc", list_code_point_ty())], list_code_point_ty()),
                lam(vec![("acc", list_code_point_ty())], fvar("acc")),
                lam(
                    vec![
                        ("head", code_point_ty()),
                        ("_tail", list_code_point_ty()),
                        (
                            "ih",
                            pi(vec![("acc", list_code_point_ty())], list_code_point_ty()),
                        ),
                        ("acc", list_code_point_ty()),
                    ],
                    app(fvar("ih"), vec![cons(fvar("head"), fvar("acc"))]),
                ),
                fvar("s"),
            ),
        ),
    )
});

/// Every `step`-th element, at most `count` of them.
pub(crate) static PY_STRING_STRIDED_AUX_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.stridedAux",
        pi(
            vec![
                ("step", nat_ty()),
                ("count", nat_ty()),
                ("s", list_code_point_ty()),
            ],
            list_code_point_ty(),
        ),
        lam(
            vec![("step", nat_ty()), ("count", nat_ty())],
            nat_rec_to(
                lam(
                    vec![("_count", nat_ty())],
                    pi(vec![("s", list_code_point_ty())], list_code_point_ty()),
                ),
                lam(vec![("_s", list_code_point_ty())], nil()),
                lam(
                    vec![
                        ("_k", nat_ty()),
                        (
                            "ih",
                            pi(vec![("s", list_code_point_ty())], list_code_point_ty()),
                        ),
                        ("s", list_code_point_ty()),
                    ],
                    list_rec(
                        list_code_point_ty(),
                        nil(),
                        lam(
                            vec![
                                ("head", code_point_ty()),
                                ("tail", list_code_point_ty()),
                                ("_ih_tail", list_code_point_ty()),
                            ],
                            cons(
                                fvar("head"),
                                app(
                                    fvar("ih"),
                                    vec![app(
                                        const_("PyString.dropAux"),
                                        vec![
                                            fvar("tail"),
                                            app(const_("Nat.pred"), vec![fvar("step")]),
                                        ],
                                    )],
                                ),
                            ),
                        ),
                        fvar("s"),
                    ),
                ),
                fvar("count"),
            ),
        ),
    )
});

pub(crate) static PY_STRING_REPEAT_AUX_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.repeatAux",
        pi(vec![("s", string_ty()), ("n", nat_ty())], string_ty()),
        lam(
            vec![("s", string_ty()), ("n", nat_ty())],
            nat_rec_to(
                lam(vec![("_n", nat_ty())], string_ty()),
                nil(),
                lam(
                    vec![("_k", nat_ty()), ("ih", string_ty())],
                    app(const_("String.append"), vec![fvar("s"), fvar("ih")]),
                ),
                fvar("n"),
            ),
        ),
    )
});

/// The natural number of a non-negative `Int`; negative values
/// map to zero. Used after clamping, and for the repetition
/// count, where Python treats a non-positive count as empty.
pub(crate) static PY_STRING_NAT_OF_INT_AUX_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.natOfIntAux",
        pi(vec![("value", int_ty())], nat_ty()),
        lam(
            vec![("value", int_ty())],
            int_cases_on_to(
                nat_ty(),
                fvar("value"),
                lam(vec![("n", nat_ty())], fvar("n")),
                lam(vec![("_n", nat_ty())], const_("Nat.zero")),
            ),
        ),
    )
});

pub(crate) static PY_STRING_CLAMP_INT_AUX_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.clampIntAux",
        pi(
            vec![("lo", int_ty()), ("hi", int_ty()), ("value", int_ty())],
            int_ty(),
        ),
        lam(
            vec![("lo", int_ty()), ("hi", int_ty()), ("value", int_ty())],
            if_bool(
                int_ty(),
                int_op("Int.leb", fvar("value"), fvar("lo")),
                fvar("lo"),
                if_bool(
                    int_ty(),
                    int_op("Int.geb", fvar("value"), fvar("hi")),
                    fvar("hi"),
                    fvar("value"),
                ),
            ),
        ),
    )
});

// Bridges and shared operations.

/// The bridge to the base side: peel the wrapper.
pub(crate) static PY_STRING_TO_STRING_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.toString",
        pi(vec![("s", py_string_ty())], string_ty()),
        lam(
            vec![("s", py_string_ty())],
            peel_string(string_ty(), fvar("s"), "value", fvar("value")),
        ),
    )
});

/// The bridge from the base side: wrap the value.
pub(crate) static PY_STRING_OF_STRING_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.ofString",
        pi(vec![("value", string_ty())], py_string_ty()),
        lam(vec![("value", string_ty())], wrap(fvar("value"))),
    )
});

pub(crate) static PY_STRING_APPEND_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.append",
        pi(
            vec![("s", py_string_ty()), ("t", py_string_ty())],
            py_string_ty(),
        ),
        lam(
            vec![("s", py_string_ty()), ("t", py_string_ty())],
            peel_string(
                py_string_ty(),
                fvar("s"),
                "x",
                peel_string(
                    py_string_ty(),
                    fvar("t"),
                    "y",
                    wrap(app(const_("String.append"), vec![fvar("x"), fvar("y")])),
                ),
            ),
        ),
    )
});

pub(crate) static PY_STRING_LENGTH_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.length",
        pi(vec![("s", py_string_ty())], nat_ty()),
        lam(
            vec![("s", py_string_ty())],
            peel_string(
                nat_ty(),
                fvar("s"),
                "value",
                app(const_("String.length"), vec![fvar("value")]),
            ),
        ),
    )
});

// Python-specific operations.

/// Python indexing `s[i]`: a negative index counts from the
/// end, and an out-of-range index is an `indexError` result.
/// Named `getItem` after `__getitem__`, since Python
/// `str.index` is the substring search, a different operation.
pub(crate) static PY_STRING_GET_ITEM_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.getItem",
        pi(
            vec![("s", py_string_ty()), ("i", py_int_ty())],
            result_py_string_ty(),
        ),
        lam(
            vec![("s", py_string_ty()), ("i", py_int_ty())],
            peel_string(
                result_py_string_ty(),
                fvar("s"),
                "value",
                peel_py_int(
                    result_py_string_ty(),
                    fvar("i"),
                    "index",
                    let_(
                        "len",
                        int_ty(),
                        app(
                            const_("Int.ofNat"),
                            vec![app(const_("String.length"), vec![fvar("value")])],
                        ),
                        let_(
                            "adjusted",
                            int_ty(),
                            adjust_index(fvar("index"), fvar("len")),
                            if_bool(
                                result_py_string_ty(),
                                app(
                                    const_("Bool.and"),
                                    vec![
                                        int_op("Int.leb", int_zero(), fvar("adjusted")),
                                        int_op("Int.ltb", fvar("adjusted"), fvar("len")),
                                    ],
                                ),
                                app(
                                    const_at(
                                        &cases_on_name("Option"),
                                        vec![type_level(), type_level()],
                                    ),
                                    vec![
                                        code_point_ty(),
                                        lam(
                                            vec![("_", option_ty(code_point_ty()))],
                                            result_py_string_ty(),
                                        ),
                                        app(
                                            const_("PyString.nthAux"),
                                            vec![fvar("value"), nat_of_int(fvar("adjusted"))],
                                        ),
                                        error_result(
                                            "PyException.indexError",
                                            "string index out of range",
                                        ),
                                        lam(
                                            vec![("head", code_point_ty())],
                                            result_ok(
                                                py_string_ty(),
                                                wrap(cons(fvar("head"), nil())),
                                            ),
                                        ),
                                    ],
                                ),
                                error_result("PyException.indexError", "string index out of range"),
                            ),
                        ),
                    ),
                ),
            ),
        ),
    )
});

/// Python slicing `s[start:stop:step]`, with `Option PyInt`
/// bounds: `none` is the omitted bound. Indices clamp, a
/// negative step walks backwards, and a zero step is a
/// `valueError` result.
pub(crate) static PY_STRING_SLICE_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    // The number of selected indices, `ceil(span / step)` for a
    // positive span, else zero. All values are `Int` expressions.
    let count = |span: Expr, step: Expr| {
        if_bool(
            int_ty(),
            int_op("Int.ltb", int_zero(), span.clone()),
            int_op(
                "Int.div",
                int_op("Int.add", span, int_op("Int.sub", step.clone(), int_one())),
                step,
            ),
            int_zero(),
        )
    };
    def_spec(
        "PyString.slice",
        pi(
            vec![
                ("s", py_string_ty()),
                ("start", option_ty(py_int_ty())),
                ("stop", option_ty(py_int_ty())),
                ("step", option_ty(py_int_ty())),
            ],
            result_py_string_ty(),
        ),
        lam(
            vec![
                ("s", py_string_ty()),
                ("start", option_ty(py_int_ty())),
                ("stop", option_ty(py_int_ty())),
                ("step", option_ty(py_int_ty())),
            ],
            peel_string(
                result_py_string_ty(),
                fvar("s"),
                "value",
                let_(
                    "len",
                    int_ty(),
                    app(
                        const_("Int.ofNat"),
                        vec![app(const_("String.length"), vec![fvar("value")])],
                    ),
                    let_(
                        "step_value",
                        int_ty(),
                        option_py_int_cases(
                            int_ty(),
                            fvar("step"),
                            int_one(),
                            "given_step",
                            fvar("given_step"),
                        ),
                        if_bool(
                            result_py_string_ty(),
                            int_op("Int.eqb", fvar("step_value"), int_zero()),
                            error_result("PyException.valueError", "slice step cannot be zero"),
                            if_bool(
                                result_py_string_ty(),
                                int_op("Int.gtb", fvar("step_value"), int_zero()),
                                // Positive step: clamp into [0, len].
                                let_(
                                    "start_index",
                                    int_ty(),
                                    clamp_int(
                                        int_zero(),
                                        fvar("len"),
                                        option_py_int_cases(
                                            int_ty(),
                                            fvar("start"),
                                            int_zero(),
                                            "given_start",
                                            adjust_index(fvar("given_start"), fvar("len")),
                                        ),
                                    ),
                                    let_(
                                        "stop_index",
                                        int_ty(),
                                        clamp_int(
                                            int_zero(),
                                            fvar("len"),
                                            option_py_int_cases(
                                                int_ty(),
                                                fvar("stop"),
                                                fvar("len"),
                                                "given_stop",
                                                adjust_index(fvar("given_stop"), fvar("len")),
                                            ),
                                        ),
                                        result_ok(
                                            py_string_ty(),
                                            wrap(app(
                                                const_("PyString.stridedAux"),
                                                vec![
                                                    nat_of_int(fvar("step_value")),
                                                    nat_of_int(count(
                                                        int_op(
                                                            "Int.sub",
                                                            fvar("stop_index"),
                                                            fvar("start_index"),
                                                        ),
                                                        fvar("step_value"),
                                                    )),
                                                    app(
                                                        const_("PyString.dropAux"),
                                                        vec![
                                                            fvar("value"),
                                                            nat_of_int(fvar("start_index")),
                                                        ],
                                                    ),
                                                ],
                                            )),
                                        ),
                                    ),
                                ),
                                // Negative step: clamp into [-1, len - 1]
                                // and walk the reversed string forwards.
                                let_(
                                    "start_index",
                                    int_ty(),
                                    clamp_int(
                                        int_neg_one(),
                                        int_op("Int.sub", fvar("len"), int_one()),
                                        option_py_int_cases(
                                            int_ty(),
                                            fvar("start"),
                                            int_op("Int.sub", fvar("len"), int_one()),
                                            "given_start",
                                            adjust_index(fvar("given_start"), fvar("len")),
                                        ),
                                    ),
                                    let_(
                                        "stop_index",
                                        int_ty(),
                                        clamp_int(
                                            int_neg_one(),
                                            int_op("Int.sub", fvar("len"), int_one()),
                                            option_py_int_cases(
                                                int_ty(),
                                                fvar("stop"),
                                                int_neg_one(),
                                                "given_stop",
                                                adjust_index(fvar("given_stop"), fvar("len")),
                                            ),
                                        ),
                                        result_ok(
                                            py_string_ty(),
                                            wrap(app(
                                                const_("PyString.stridedAux"),
                                                vec![
                                                    nat_of_int(app(
                                                        const_("Int.neg"),
                                                        vec![fvar("step_value")],
                                                    )),
                                                    nat_of_int(count(
                                                        int_op(
                                                            "Int.sub",
                                                            fvar("start_index"),
                                                            fvar("stop_index"),
                                                        ),
                                                        app(
                                                            const_("Int.neg"),
                                                            vec![fvar("step_value")],
                                                        ),
                                                    )),
                                                    app(
                                                        const_("PyString.dropAux"),
                                                        vec![
                                                            app(
                                                                const_("PyString.reverseAux"),
                                                                vec![fvar("value"), nil()],
                                                            ),
                                                            nat_of_int(int_op(
                                                                "Int.sub",
                                                                int_op(
                                                                    "Int.sub",
                                                                    fvar("len"),
                                                                    int_one(),
                                                                ),
                                                                fvar("start_index"),
                                                            )),
                                                        ],
                                                    ),
                                                ],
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
});

/// Python repetition `s * n`: a non-positive count is the empty
/// string.
pub(crate) static PY_STRING_REPEAT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyString.repeat",
        pi(
            vec![("s", py_string_ty()), ("n", py_int_ty())],
            py_string_ty(),
        ),
        lam(
            vec![("s", py_string_ty()), ("n", py_int_ty())],
            peel_string(
                py_string_ty(),
                fvar("s"),
                "value",
                peel_py_int(
                    py_string_ty(),
                    fvar("n"),
                    "count",
                    wrap(app(
                        const_("PyString.repeatAux"),
                        vec![fvar("value"), nat_of_int(fvar("count"))],
                    )),
                ),
            ),
        ),
    )
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
/// The internal `*Aux` definitions are not registered.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("PY_STRING_SPEC", PY_STRING_SPEC.clone())?;
    m.add("PY_STRING_TO_STRING_SPEC", PY_STRING_TO_STRING_SPEC.clone())?;
    m.add("PY_STRING_OF_STRING_SPEC", PY_STRING_OF_STRING_SPEC.clone())?;
    m.add("PY_STRING_APPEND_SPEC", PY_STRING_APPEND_SPEC.clone())?;
    m.add("PY_STRING_LENGTH_SPEC", PY_STRING_LENGTH_SPEC.clone())?;
    m.add("PY_STRING_GET_ITEM_SPEC", PY_STRING_GET_ITEM_SPEC.clone())?;
    m.add("PY_STRING_SLICE_SPEC", PY_STRING_SLICE_SPEC.clone())?;
    m.add("PY_STRING_REPEAT_SPEC", PY_STRING_REPEAT_SPEC.clone())?;
    Ok(())
}
