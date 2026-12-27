//! `PyFloat` bundle specifications: the software wrapper over
//! `Float`.
//!
//! The architecture is that software wraps mathematics:
//! `PyFloat` is its own inductive declaration,
//! `PyFloat.mk (value : Float)`, wrapping the mathematical
//! `Float`, rather than the same declaration read two ways.
//! Splitting only the operations would tangle the dependency
//! reading needed for software correspondence, so the
//! declaration itself is split. `PyFloat` is not primitive;
//! acceleration still fires underneath, since unfolding a
//! `PyFloat` operation and peeling `PyFloat.mk` reaches the
//! primitive `Float` operations on literals.
//!
//! Every operation is defined by peeling both operands, calling
//! the `Float` operation, and wrapping the result back. The
//! `Float` definitions already follow Python semantics, so
//! `PyFloat.div` / `PyFloat.floorDiv` / `PyFloat.mod` wrap the
//! `Result Float PyException` bridge results into
//! `Result PyFloat PyException`. The bridges to the mathematical
//! side are `PyFloat.toFloat` and `PyFloat.ofFloat`.

use pyo3::prelude::*;

use std::sync::LazyLock;

use crate::ast::expr::Expr;
use crate::builders::expr::spec_expr::{
    app, bool_ty, const_, const_at, float_ty, fvar, lam, pi, sort_type, type_level,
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

pub(crate) static PY_FLOAT_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "PyFloat".to_string(),
    ty: sort_type(),
    constructors: vec![(
        "PyFloat.mk".to_string(),
        pi(vec![("value", float_ty())], py_float_ty()),
    )],
});

fn def_spec(name: &str, ty: Expr, value: Expr) -> DefinitionSpec {
    DefinitionSpec {
        name: name.to_string(),
        ty,
        value,
        is_opaque: false,
    }
}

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

/// Map a `Result Float PyException` to `Result PyFloat PyException`
/// by wrapping the `ok` value.
fn map_result(major: Expr) -> Expr {
    app(
        const_at(
            &cases_on_name("Result"),
            vec![type_level(), type_level(), type_level()],
        ),
        vec![
            float_ty(),
            const_("PyException"),
            lam(
                vec![(
                    "_",
                    app(
                        const_at("Result", vec![type_level(), type_level()]),
                        vec![float_ty(), const_("PyException")],
                    ),
                )],
                result_py_float_exception_ty(),
            ),
            major,
            lam(
                vec![("value", float_ty())],
                app(
                    const_at("Result.ok", vec![type_level(), type_level()]),
                    vec![py_float_ty(), const_("PyException"), wrap(fvar("value"))],
                ),
            ),
            lam(
                vec![("error", const_("PyException"))],
                app(
                    const_at("Result.error", vec![type_level(), type_level()]),
                    vec![py_float_ty(), const_("PyException"), fvar("error")],
                ),
            ),
        ],
    )
}

/// `fun a b => map (Float.<op> a.value b.value)`, returning
/// `Result PyFloat PyException`.
fn binary_result(float_op_name: &str) -> Expr {
    lam(
        vec![("a", py_float_ty()), ("b", py_float_ty())],
        peel(
            result_py_float_exception_ty(),
            fvar("a"),
            "x",
            peel(
                result_py_float_exception_ty(),
                fvar("b"),
                "y",
                map_result(float_op(float_op_name, fvar("x"), fvar("y"))),
            ),
        ),
    )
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

/// The bridge to the mathematical side: peel the wrapper.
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

/// The bridge from the mathematical side: wrap the value.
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

pub(crate) static PY_FLOAT_DIV_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.div", result_ty(), binary_result("Float.div")));

pub(crate) static PY_FLOAT_FLOOR_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyFloat.floorDiv",
        result_ty(),
        binary_result("Float.floorDiv"),
    )
});

pub(crate) static PY_FLOAT_MOD_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyFloat.mod", result_ty(), binary_result("Float.mod")));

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
    Ok(())
}
