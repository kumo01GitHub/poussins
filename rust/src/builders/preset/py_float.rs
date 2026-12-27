//! `PyFloat` bundle specifications: the software wrapper over
//! `Float`.
//!
//! The architecture is that software wraps the base
//! specification: `PyFloat` is its own inductive declaration,
//! `PyFloat.mk (value : Float)`, wrapping the IEEE 754 binary64
//! `Float`, rather than the same declaration read two ways.
//! Splitting only the operations would tangle the dependency
//! reading needed for software correspondence, so the
//! declaration itself is split. `PyFloat` is not primitive;
//! acceleration still fires underneath, since unfolding a
//! `PyFloat` operation and peeling `PyFloat.mk` reaches the
//! primitive `Float` operations on literals.
//!
//! Every operation is defined by peeling both operands, calling
//! the `Float` operation, and wrapping the result back. Where
//! Python deviates from IEEE -- division, floor division, and
//! modulo raise on a zero denominator -- the wrapper definition
//! checks the denominator and returns
//! `Result PyFloat PyException`, composing the canonical
//! `Float` operations underneath: `Float.div` directly, and
//! for floor division and modulo the Python computation step
//! by step (truncated remainder `Float.rem`, then the rounded
//! quotient and sign adjustment for floor division, the sign
//! adjustment alone for modulo), which can differ in the last
//! bit from the exact `Float.floorDiv` / `Float.mod` rounded.
//! Primitive operations
//! live only on the canonical side; acceleration fires through
//! the unfolding on the `Float` operations underneath. The
//! bridges to the base side are `PyFloat.toFloat` and
//! `PyFloat.ofFloat`.

use pyo3::prelude::*;

use std::sync::Arc;

use std::sync::LazyLock;

use super::helper::{bool_const, def_spec, result_ok};
use crate::ast::expr::Expr;
use crate::ast::expr::Literal;
use crate::ast::ops::bind;
use crate::builders::expr::spec_expr::{
    app, bool_cases_on_to, bool_ty, const_, const_at, float_ty, fvar, lam, pi, sort_type,
    type_level,
};
use crate::elaborator::declaration::cases_on_name;
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

fn py_float_ty() -> Expr {
    const_("PyFloat")
}

fn result_py_float_exception_ty() -> Expr {
    app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![py_float_ty(), const_("PyException")],
    )
}

fn prod_py_float_ty() -> Expr {
    app(
        const_at("Prod", vec![type_level(), type_level()]),
        vec![py_float_ty(), py_float_ty()],
    )
}

fn result_prod_py_float_exception_ty() -> Expr {
    app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![prod_py_float_ty(), const_("PyException")],
    )
}

pub(crate) static PY_FLOAT_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "PyFloat".to_string(),
    ty: sort_type(),
    constructors: vec![(
        "PyFloat.mk".to_string(),
        pi(vec![("value", float_ty())], py_float_ty()),
    )],
});

/// Peel a `PyFloat` with `PyFloat.casesOn`, binding the wrapped `Float`
/// as `binder` in `body`.
fn peel(result: Expr, major: Expr, binder: &str, body: Expr) -> Expr {
    app(
        const_at(&cases_on_name("PyFloat"), vec![type_level()]),
        vec![
            lam(vec![("_", py_float_ty())], result),
            major,
            lam(vec![(binder, float_ty())], body),
        ],
    )
}

fn wrap(value: Expr) -> Expr {
    app(const_("PyFloat.mk"), vec![value])
}

fn float_op(name: &str, a: Expr, b: Expr) -> Expr {
    app(const_(name), vec![a, b])
}

/// `fun a b => PyFloat.mk (Float.<op> a.value b.value)`.
fn binary_wrap(float_op_name: &str) -> Expr {
    lam(
        vec![("a", py_float_ty()), ("b", py_float_ty())],
        peel(
            py_float_ty(),
            fvar("a"),
            "x",
            peel(
                py_float_ty(),
                fvar("b"),
                "y",
                wrap(float_op(float_op_name, fvar("x"), fvar("y"))),
            ),
        ),
    )
}

/// `fun a b => Float.<op> a.value b.value` for `Bool`-returning
/// comparisons.
fn binary_bool(float_op_name: &str) -> Expr {
    lam(
        vec![("a", py_float_ty()), ("b", py_float_ty())],
        peel(
            bool_ty(),
            fvar("a"),
            "x",
            peel(
                bool_ty(),
                fvar("b"),
                "y",
                float_op(float_op_name, fvar("x"), fvar("y")),
            ),
        ),
    )
}

/// `fun a b => if Float.eqb b.value 0.0 then error else
/// ok <value>`, returning `Result ok_ty PyException`, where
/// `value` is built from the peeled operands `x` and `y`. The
/// zero-denominator check is the Python deviation; `Float.eqb`
/// identifies `-0.0` with `0.0` and is false for NaN, matching
/// Python's check.
fn binary_checked(ok_ty: Expr, value: Expr, message: &str) -> Expr {
    let zero = app(
        const_("Float.mk"),
        vec![const_("Bool.false"), const_("Nat.zero"), const_("Nat.zero")],
    );
    let result_ty = app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![ok_ty.clone(), const_("PyException")],
    );
    let error = app(
        const_at("Result.error", vec![type_level(), type_level()]),
        vec![
            ok_ty.clone(),
            const_("PyException"),
            app(
                const_("PyException.zeroDivisionError"),
                vec![Expr::lit(Literal::String(
                    message.chars().map(|c| c as u32).collect(),
                ))],
            ),
        ],
    );
    lam(
        vec![("a", py_float_ty()), ("b", py_float_ty())],
        peel(
            result_ty.clone(),
            fvar("a"),
            "x",
            peel(
                result_ty.clone(),
                fvar("b"),
                "y",
                bool_cases_on_to(
                    result_ty,
                    float_op("Float.eqb", fvar("y"), zero),
                    error,
                    result_ok(ok_ty, value),
                ),
            ),
        ),
    )
}

fn float_const(sign: bool, exponent: u64, fraction: u64) -> Expr {
    app(
        const_("Float.mk"),
        vec![
            bool_const(sign),
            Expr::lit(Literal::Nat(exponent.into())),
            Expr::lit(Literal::Nat(fraction.into())),
        ],
    )
}

fn bool_not(a: Expr) -> Expr {
    bool_cases_on_to(bool_ty(), a, bool_const(false), bool_const(true))
}

fn bool_and(a: Expr, b: Expr) -> Expr {
    bool_cases_on_to(bool_ty(), a, b, bool_const(false))
}

fn bool_xor(a: Expr, b: Expr) -> Expr {
    bool_cases_on_to(bool_ty(), a, bool_not(b.clone()), b)
}

fn let_(name: &str, value: Expr, body: Expr) -> Expr {
    Expr::let_(
        name,
        Arc::new(float_ty()),
        Arc::new(value),
        Arc::new(bind(&body, name)),
    )
}

/// The Python floor-division computation on the peeled
/// operands `x` and `y`, composed from the canonical `Float`
/// operations: the truncated remainder, the rounded quotient
/// `(x - remainder) / y`, a step down when the remainder is
/// non-zero and the signs differ, then the floor stage (the
/// floor, plus one when the fractional part exceeds one half;
/// a zero result takes the sign of the quotient). This is the
/// Python computation itself, not the exact `Float.floorDiv`
/// rounded: for a quotient beyond `2 ^ 53` the two can differ,
/// and Python's result is the specification here.
fn floor_div_value() -> Expr {
    let zero = float_const(false, 0, 0);
    let one = float_const(false, 1023, 0);
    let half = float_const(false, 1022, 0);
    let adjust = bool_and(
        bool_not(float_op("Float.eqb", fvar("mod0"), zero.clone())),
        bool_xor(
            float_op("Float.ltb", fvar("x"), zero.clone()),
            float_op("Float.ltb", fvar("y"), zero.clone()),
        ),
    );
    let div = bool_cases_on_to(
        float_ty(),
        adjust,
        float_op("Float.sub", fvar("div0"), one.clone()),
        fvar("div0"),
    );
    let staged = bool_cases_on_to(
        float_ty(),
        float_op("Float.eqb", fvar("div"), zero.clone()),
        // A signed zero with the sign of the quotient. The
        // quotient itself is finite here: an infinite quotient
        // leaves `div` infinite, not zero.
        float_op(
            "Float.mul",
            float_op("Float.div", fvar("x"), fvar("y")),
            zero,
        ),
        bool_cases_on_to(
            float_ty(),
            float_op(
                "Float.ltb",
                half,
                float_op("Float.sub", fvar("div"), fvar("q")),
            ),
            float_op("Float.add", fvar("q"), one),
            fvar("q"),
        ),
    );
    let_(
        "mod0",
        float_op("Float.rem", fvar("x"), fvar("y")),
        let_(
            "div0",
            float_op(
                "Float.div",
                float_op("Float.sub", fvar("x"), fvar("mod0")),
                fvar("y"),
            ),
            let_(
                "div",
                div,
                let_("q", app(const_("Float.floor"), vec![fvar("div")]), staged),
            ),
        ),
    )
}

/// The Python modulo computation on the peeled operands `x`
/// and `y`, composed from the canonical `Float` operations:
/// the truncated remainder, plus `y` when the remainder is
/// non-zero and the signs differ; a zero remainder takes the
/// sign of `y`. This is the Python computation itself, not
/// the exact `Float.mod` rounded: the sign adjustment addition
/// can differ in the last bit, and Python's result is the
/// specification here.
fn mod_value() -> Expr {
    let zero = float_const(false, 0, 0);
    let adjust = bool_and(
        bool_not(float_op("Float.eqb", fvar("mod0"), zero.clone())),
        bool_xor(
            float_op("Float.ltb", fvar("x"), zero.clone()),
            float_op("Float.ltb", fvar("y"), zero.clone()),
        ),
    );
    let staged = bool_cases_on_to(
        float_ty(),
        float_op("Float.eqb", fvar("mod0"), zero.clone()),
        // A signed zero with the sign of `y`; `y` is non-zero
        // here, so the ratio is a unit of that sign.
        float_op(
            "Float.mul",
            float_op(
                "Float.div",
                fvar("y"),
                app(const_("Float.abs"), vec![fvar("y")]),
            ),
            zero,
        ),
        bool_cases_on_to(
            float_ty(),
            adjust,
            float_op("Float.add", fvar("mod0"), fvar("y")),
            fvar("mod0"),
        ),
    );
    let_("mod0", float_op("Float.rem", fvar("x"), fvar("y")), staged)
}

fn binary_ty() -> Expr {
    pi(
        vec![("a", py_float_ty()), ("b", py_float_ty())],
        py_float_ty(),
    )
}

fn comparison_ty() -> Expr {
    pi(vec![("a", py_float_ty()), ("b", py_float_ty())], bool_ty())
}

fn result_ty() -> Expr {
    pi(
        vec![("a", py_float_ty()), ("b", py_float_ty())],
        result_py_float_exception_ty(),
    )
}

/// The bridge to the base side: peel the wrapper.
pub(crate) static PY_FLOAT_TO_FLOAT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyFloat.toFloat",
        pi(vec![("a", py_float_ty())], float_ty()),
        lam(
            vec![("a", py_float_ty())],
            peel(float_ty(), fvar("a"), "value", fvar("value")),
        ),
    )
});

/// The bridge from the base side: wrap the value.
pub(crate) static PY_FLOAT_OF_FLOAT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyFloat.ofFloat",
        pi(vec![("value", float_ty())], py_float_ty()),
        lam(vec![("value", float_ty())], wrap(fvar("value"))),
    )
});

pub(crate) static PY_FLOAT_ADD_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.add", binary_ty(), binary_wrap("Float.add")));

pub(crate) static PY_FLOAT_SUB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.sub", binary_ty(), binary_wrap("Float.sub")));

pub(crate) static PY_FLOAT_MUL_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.mul", binary_ty(), binary_wrap("Float.mul")));

pub(crate) static PY_FLOAT_EQB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.eqb", comparison_ty(), binary_bool("Float.eqb")));

pub(crate) static PY_FLOAT_LEB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.leb", comparison_ty(), binary_bool("Float.leb")));

pub(crate) static PY_FLOAT_LTB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.ltb", comparison_ty(), binary_bool("Float.ltb")));

pub(crate) static PY_FLOAT_GEB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.geb", comparison_ty(), binary_bool("Float.geb")));

pub(crate) static PY_FLOAT_GTB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.gtb", comparison_ty(), binary_bool("Float.gtb")));

pub(crate) static PY_FLOAT_NEQB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.neqb", comparison_ty(), binary_bool("Float.neqb")));

pub(crate) static PY_FLOAT_NEG_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyFloat.neg",
        pi(vec![("a", py_float_ty())], py_float_ty()),
        lam(
            vec![("a", py_float_ty())],
            peel(
                py_float_ty(),
                fvar("a"),
                "value",
                wrap(app(const_("Float.neg"), vec![fvar("value")])),
            ),
        ),
    )
});

pub(crate) static PY_FLOAT_ABS_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyFloat.abs",
        pi(vec![("a", py_float_ty())], py_float_ty()),
        lam(
            vec![("a", py_float_ty())],
            peel(
                py_float_ty(),
                fvar("a"),
                "value",
                wrap(app(const_("Float.abs"), vec![fvar("value")])),
            ),
        ),
    )
});

pub(crate) static PY_FLOAT_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyFloat.div",
        result_ty(),
        binary_checked(
            py_float_ty(),
            wrap(float_op("Float.div", fvar("x"), fvar("y"))),
            "float division by zero",
        ),
    )
});

pub(crate) static PY_FLOAT_FLOOR_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyFloat.floorDiv",
        result_ty(),
        binary_checked(
            py_float_ty(),
            wrap(floor_div_value()),
            "float floor division by zero",
        ),
    )
});

pub(crate) static PY_FLOAT_MOD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyFloat.mod",
        result_ty(),
        binary_checked(py_float_ty(), wrap(mod_value()), "float modulo"),
    )
});

pub(crate) static PY_FLOAT_DIVMOD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyFloat.divmod",
        pi(
            vec![("a", py_float_ty()), ("b", py_float_ty())],
            result_prod_py_float_exception_ty(),
        ),
        binary_checked(
            prod_py_float_ty(),
            app(
                const_at("Prod.mk", vec![type_level(), type_level()]),
                vec![
                    py_float_ty(),
                    py_float_ty(),
                    wrap(floor_div_value()),
                    wrap(mod_value()),
                ],
            ),
            "float divmod()",
        ),
    )
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("PY_FLOAT_SPEC", PY_FLOAT_SPEC.clone())?;
    m.add("PY_FLOAT_TO_FLOAT_SPEC", PY_FLOAT_TO_FLOAT_SPEC.clone())?;
    m.add("PY_FLOAT_OF_FLOAT_SPEC", PY_FLOAT_OF_FLOAT_SPEC.clone())?;
    m.add("PY_FLOAT_ADD_SPEC", PY_FLOAT_ADD_SPEC.clone())?;
    m.add("PY_FLOAT_SUB_SPEC", PY_FLOAT_SUB_SPEC.clone())?;
    m.add("PY_FLOAT_MUL_SPEC", PY_FLOAT_MUL_SPEC.clone())?;
    m.add("PY_FLOAT_EQB_SPEC", PY_FLOAT_EQB_SPEC.clone())?;
    m.add("PY_FLOAT_LEB_SPEC", PY_FLOAT_LEB_SPEC.clone())?;
    m.add("PY_FLOAT_LTB_SPEC", PY_FLOAT_LTB_SPEC.clone())?;
    m.add("PY_FLOAT_GEB_SPEC", PY_FLOAT_GEB_SPEC.clone())?;
    m.add("PY_FLOAT_GTB_SPEC", PY_FLOAT_GTB_SPEC.clone())?;
    m.add("PY_FLOAT_NEQB_SPEC", PY_FLOAT_NEQB_SPEC.clone())?;
    m.add("PY_FLOAT_NEG_SPEC", PY_FLOAT_NEG_SPEC.clone())?;
    m.add("PY_FLOAT_ABS_SPEC", PY_FLOAT_ABS_SPEC.clone())?;
    m.add("PY_FLOAT_DIV_SPEC", PY_FLOAT_DIV_SPEC.clone())?;
    m.add("PY_FLOAT_FLOOR_DIV_SPEC", PY_FLOAT_FLOOR_DIV_SPEC.clone())?;
    m.add("PY_FLOAT_MOD_SPEC", PY_FLOAT_MOD_SPEC.clone())?;
    m.add("PY_FLOAT_DIVMOD_SPEC", PY_FLOAT_DIVMOD_SPEC.clone())?;
    Ok(())
}
