//! `PyInt` bundle specifications: the software wrapper over `Int`.
//!
//! The architecture is that software wraps mathematics: `PyInt`
//! is its own inductive declaration, `PyInt.mk (value : Int)`,
//! wrapping the mathematical `Int`, rather than the same
//! declaration read two ways. Splitting only the operations
//! would tangle the dependency reading needed for software
//! correspondence, so the declaration itself is split. `PyInt`
//! is not primitive; acceleration still fires underneath, since
//! unfolding a `PyInt` operation and peeling `PyInt.mk` reaches
//! the primitive `Int` operations on literals.
//!
//! Every operation is defined by peeling both operands, calling
//! the `Int` operation, and wrapping the result back. Where the
//! Python reading differs -- division, modulo, and shifts -- the
//! definition goes through the Python-semantics bridge
//! definitions `Int.pyDiv` / `Int.pyMod` / `Int.pyShiftLeft` /
//! `Int.pyShiftRight` and returns `Result PyInt PyException`.
//! `PyInt.pow` takes a `Nat` exponent: Python `**` with a
//! negative exponent returns a `float`, so it does not stay
//! inside `PyInt`. The bridges to the mathematical side are
//! `PyInt.toInt` and `PyInt.ofInt`.

use pyo3::prelude::*;

use std::sync::LazyLock;

use crate::ast::expr::Expr;
use crate::builders::expr::spec_expr::{
    app, bool_ty, const_, const_at, fvar, int_ty, lam, nat_ty, pi, sort_type, type_level,
};
use crate::elaborator::declaration::cases_on_name;
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

fn py_int_ty() -> Expr {
    const_("PyInt")
}

fn result_py_int_exception_ty() -> Expr {
    app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![py_int_ty(), const_("PyException")],
    )
}

pub(crate) static PY_INT_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "PyInt".to_string(),
    ty: sort_type(),
    constructors: vec![(
        "PyInt.mk".to_string(),
        pi(vec![("value", int_ty())], py_int_ty()),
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

/// Peel a `PyInt` with `PyInt.casesOn`, binding the wrapped `Int`
/// as `binder` in `body`.
fn peel(result: Expr, major: Expr, binder: &str, body: Expr) -> Expr {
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
    app(const_("PyInt.mk"), vec![value])
}

fn int_op(name: &str, a: Expr, b: Expr) -> Expr {
    app(const_(name), vec![a, b])
}

/// `fun a b => PyInt.mk (Int.<op> a.value b.value)`.
fn binary_wrap(int_op_name: &str) -> Expr {
    lam(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        peel(
            py_int_ty(),
            fvar("a"),
            "x",
            peel(
                py_int_ty(),
                fvar("b"),
                "y",
                wrap(int_op(int_op_name, fvar("x"), fvar("y"))),
            ),
        ),
    )
}

/// `fun a b => Int.<op> a.value b.value` for `Bool`-returning
/// comparisons.
fn binary_bool(int_op_name: &str) -> Expr {
    lam(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        peel(
            bool_ty(),
            fvar("a"),
            "x",
            peel(
                bool_ty(),
                fvar("b"),
                "y",
                int_op(int_op_name, fvar("x"), fvar("y")),
            ),
        ),
    )
}

/// Map a `Result Int PyException` to `Result PyInt PyException`
/// by wrapping the `ok` value.
fn map_result(major: Expr) -> Expr {
    app(
        const_at(
            &cases_on_name("Result"),
            vec![type_level(), type_level(), type_level()],
        ),
        vec![
            int_ty(),
            const_("PyException"),
            lam(
                vec![(
                    "_",
                    app(
                        const_at("Result", vec![type_level(), type_level()]),
                        vec![int_ty(), const_("PyException")],
                    ),
                )],
                result_py_int_exception_ty(),
            ),
            major,
            lam(
                vec![("value", int_ty())],
                app(
                    const_at("Result.ok", vec![type_level(), type_level()]),
                    vec![py_int_ty(), const_("PyException"), wrap(fvar("value"))],
                ),
            ),
            lam(
                vec![("error", const_("PyException"))],
                app(
                    const_at("Result.error", vec![type_level(), type_level()]),
                    vec![py_int_ty(), const_("PyException"), fvar("error")],
                ),
            ),
        ],
    )
}

/// `fun a b => map (Int.py<op> a.value b.value)`, returning
/// `Result PyInt PyException`.
fn binary_result(int_op_name: &str) -> Expr {
    lam(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        peel(
            result_py_int_exception_ty(),
            fvar("a"),
            "x",
            peel(
                result_py_int_exception_ty(),
                fvar("b"),
                "y",
                map_result(int_op(int_op_name, fvar("x"), fvar("y"))),
            ),
        ),
    )
}

fn binary_ty() -> Expr {
    pi(vec![("a", py_int_ty()), ("b", py_int_ty())], py_int_ty())
}

fn comparison_ty() -> Expr {
    pi(vec![("a", py_int_ty()), ("b", py_int_ty())], bool_ty())
}

fn result_ty() -> Expr {
    pi(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        result_py_int_exception_ty(),
    )
}

/// The bridge to the mathematical side: peel the wrapper.
pub(crate) static PY_INT_TO_INT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.toInt",
        pi(vec![("a", py_int_ty())], int_ty()),
        lam(
            vec![("a", py_int_ty())],
            peel(int_ty(), fvar("a"), "value", fvar("value")),
        ),
    )
});

/// The bridge from the mathematical side: wrap the value.
pub(crate) static PY_INT_OF_INT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.ofInt",
        pi(vec![("value", int_ty())], py_int_ty()),
        lam(vec![("value", int_ty())], wrap(fvar("value"))),
    )
});

pub(crate) static PY_INT_ADD_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.add", binary_ty(), binary_wrap("Int.add")));

pub(crate) static PY_INT_SUB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.sub", binary_ty(), binary_wrap("Int.sub")));

pub(crate) static PY_INT_MUL_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.mul", binary_ty(), binary_wrap("Int.mul")));

pub(crate) static PY_INT_EQB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.eqb", comparison_ty(), binary_bool("Int.eqb")));

pub(crate) static PY_INT_LEB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.leb", comparison_ty(), binary_bool("Int.leb")));

pub(crate) static PY_INT_LTB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.ltb", comparison_ty(), binary_bool("Int.ltb")));

pub(crate) static PY_INT_GEB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.geb", comparison_ty(), binary_bool("Int.geb")));

pub(crate) static PY_INT_GTB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.gtb", comparison_ty(), binary_bool("Int.gtb")));

pub(crate) static PY_INT_NEQB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.neqb", comparison_ty(), binary_bool("Int.neqb")));

pub(crate) static PY_INT_GCD_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.gcd", binary_ty(), binary_wrap("Int.gcd")));

pub(crate) static PY_INT_LAND_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.land", binary_ty(), binary_wrap("Int.land")));

pub(crate) static PY_INT_LOR_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.lor", binary_ty(), binary_wrap("Int.lor")));

pub(crate) static PY_INT_XOR_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.xor", binary_ty(), binary_wrap("Int.xor")));

pub(crate) static PY_INT_POW_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.pow",
        pi(vec![("a", py_int_ty()), ("n", nat_ty())], py_int_ty()),
        lam(
            vec![("a", py_int_ty()), ("n", nat_ty())],
            peel(
                py_int_ty(),
                fvar("a"),
                "value",
                wrap(int_op("Int.pow", fvar("value"), fvar("n"))),
            ),
        ),
    )
});

pub(crate) static PY_INT_NEG_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.neg",
        pi(vec![("a", py_int_ty())], py_int_ty()),
        lam(
            vec![("a", py_int_ty())],
            peel(
                py_int_ty(),
                fvar("a"),
                "value",
                wrap(app(const_("Int.neg"), vec![fvar("value")])),
            ),
        ),
    )
});

pub(crate) static PY_INT_ABS_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.abs",
        pi(vec![("a", py_int_ty())], py_int_ty()),
        lam(
            vec![("a", py_int_ty())],
            peel(
                py_int_ty(),
                fvar("a"),
                "value",
                wrap(app(const_("Int.abs"), vec![fvar("value")])),
            ),
        ),
    )
});

pub(crate) static PY_INT_DIV_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.div", result_ty(), binary_result("Int.pyDiv")));

pub(crate) static PY_INT_MOD_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.mod", result_ty(), binary_result("Int.pyMod")));

pub(crate) static PY_INT_SHIFT_LEFT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.shiftLeft",
        result_ty(),
        binary_result("Int.pyShiftLeft"),
    )
});

pub(crate) static PY_INT_SHIFT_RIGHT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.shiftRight",
        result_ty(),
        binary_result("Int.pyShiftRight"),
    )
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("PY_INT_SPEC", PY_INT_SPEC.clone())?;
    m.add("PY_INT_TO_INT_SPEC", PY_INT_TO_INT_SPEC.clone())?;
    m.add("PY_INT_OF_INT_SPEC", PY_INT_OF_INT_SPEC.clone())?;
    m.add("PY_INT_ADD_SPEC", PY_INT_ADD_SPEC.clone())?;
    m.add("PY_INT_SUB_SPEC", PY_INT_SUB_SPEC.clone())?;
    m.add("PY_INT_MUL_SPEC", PY_INT_MUL_SPEC.clone())?;
    m.add("PY_INT_EQB_SPEC", PY_INT_EQB_SPEC.clone())?;
    m.add("PY_INT_LEB_SPEC", PY_INT_LEB_SPEC.clone())?;
    m.add("PY_INT_LTB_SPEC", PY_INT_LTB_SPEC.clone())?;
    m.add("PY_INT_GEB_SPEC", PY_INT_GEB_SPEC.clone())?;
    m.add("PY_INT_GTB_SPEC", PY_INT_GTB_SPEC.clone())?;
    m.add("PY_INT_NEQB_SPEC", PY_INT_NEQB_SPEC.clone())?;
    m.add("PY_INT_GCD_SPEC", PY_INT_GCD_SPEC.clone())?;
    m.add("PY_INT_LAND_SPEC", PY_INT_LAND_SPEC.clone())?;
    m.add("PY_INT_LOR_SPEC", PY_INT_LOR_SPEC.clone())?;
    m.add("PY_INT_XOR_SPEC", PY_INT_XOR_SPEC.clone())?;
    m.add("PY_INT_POW_SPEC", PY_INT_POW_SPEC.clone())?;
    m.add("PY_INT_NEG_SPEC", PY_INT_NEG_SPEC.clone())?;
    m.add("PY_INT_ABS_SPEC", PY_INT_ABS_SPEC.clone())?;
    m.add("PY_INT_DIV_SPEC", PY_INT_DIV_SPEC.clone())?;
    m.add("PY_INT_MOD_SPEC", PY_INT_MOD_SPEC.clone())?;
    m.add("PY_INT_SHIFT_LEFT_SPEC", PY_INT_SHIFT_LEFT_SPEC.clone())?;
    m.add("PY_INT_SHIFT_RIGHT_SPEC", PY_INT_SHIFT_RIGHT_SPEC.clone())?;
    Ok(())
}
