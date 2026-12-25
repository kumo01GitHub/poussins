use std::sync::Arc;

use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyBool, PyFloat, PyInt, PyString};

use crate::ast::expr::{Expr, ExprInput, Literal};
use crate::ast::ops::{abstract_lam_telescope, abstract_pi_telescope, bind, build_app};
use crate::ast::univ_level::UnivLevel;
use crate::ast::univ_level::{UnivLevelInput, try_build_univ_level};
use crate::environment::declaration::Declaration;
use crate::environment::environment::PyEnvironment;

/// Build a Sort expression from a universe level.
#[pyfunction]
pub fn sort(level: UnivLevelInput) -> PyResult<Expr> {
    let lvl = try_build_univ_level(level)?;
    Ok(Expr::sort(lvl))
}

/// Build a free variable expression from a name.
#[pyfunction]
pub fn free_var(name: String) -> Expr {
    Expr::fvar(name)
}

/// Build a literal expression. `as_` designates the literal
/// type explicitly by name; there is no inference from the Python
/// value (for example `lit(3, as_="Nat")` or `lit("s", as_="String")`).
/// The value is validated against the designated
/// type; `bool` is rejected even though it is an `int` subclass in
/// Python. The literal only types in an environment where the
/// matching type declaration is primitive.
#[pyfunction]
#[pyo3(signature = (value, *, as_))]
pub fn lit(value: &Bound<'_, PyAny>, as_: String) -> PyResult<Expr> {
    let literal = match as_.as_str() {
        "Nat" => {
            if value.is_instance_of::<PyBool>() || !value.is_instance_of::<PyInt>() {
                return Err(PyTypeError::new_err(
                    "Expected int for a Nat literal, got a non-int value",
                ));
            }
            let value = value.extract::<u64>().map_err(|_| {
                PyValueError::new_err(
                    "Natural number literal must be a non-negative integer within u64 range.",
                )
            })?;
            Literal::Nat(value)
        }
        "Int" => {
            if value.is_instance_of::<PyBool>() || !value.is_instance_of::<PyInt>() {
                return Err(PyTypeError::new_err(
                    "Expected int for an Int literal, got a non-int value",
                ));
            }
            let value = value.extract::<i64>().map_err(|_| {
                PyValueError::new_err("Int literal must be an integer within i64 range.")
            })?;
            Literal::Int(value)
        }
        "Float" => {
            // Strictly a Python `float`: an `int` is a different
            // type here and is not converted.
            if !value.is_instance_of::<PyFloat>() {
                return Err(PyTypeError::new_err(
                    "Expected float for a Float literal, got a non-float value",
                ));
            }
            Literal::Float(value.extract::<f64>()?.to_bits())
        }
        "String" => {
            if !value.is_instance_of::<PyString>() {
                return Err(PyTypeError::new_err(
                    "Expected str for a String literal, got a non-str value",
                ));
            }
            value.extract::<Literal>()?
        }
        other => {
            return Err(PyValueError::new_err(format!(
                "Unknown literal type '{other}'; expected a supported literal type name"
            )));
        }
    };
    Ok(Expr::lit(literal))
}

/// Shorthand alias for `free_var`.
#[pyfunction]
pub fn var(name: String) -> Expr {
    free_var(name)
}

/// Build a left-associated application chain from a head function and arguments.
#[pyfunction]
#[pyo3(signature = (r#fn, *args))]
pub fn app(r#fn: ExprInput, args: Vec<ExprInput>) -> Expr {
    build_app(r#fn.0, args.into_iter().map(|a| a.0))
}

/// Build nested lambda abstractions from binders and a body.
#[pyfunction]
pub fn lam(binders: Vec<(String, ExprInput)>, body: ExprInput) -> Expr {
    let resolved: Vec<(String, Expr)> = binders.into_iter().map(|(n, ty)| (n, ty.0)).collect();
    abstract_lam_telescope(&resolved, body.0)
}

/// Build a let-binding expression with a single variable.
#[pyfunction]
pub fn let_(var_name: String, var_type: ExprInput, value: ExprInput, body: ExprInput) -> Expr {
    let abstracted = if var_name == "_" {
        body.0
    } else {
        bind(&body.0, &var_name)
    };
    Expr::let_(
        var_name,
        Arc::new(var_type.0),
        Arc::new(value.0),
        Arc::new(abstracted),
    )
}

/// Build nested Pi (dependent function) types from binders and a body.
#[pyfunction]
pub fn pi(binders: Vec<(String, ExprInput)>, body: ExprInput) -> Expr {
    let resolved: Vec<(String, Expr)> = binders.into_iter().map(|(n, ty)| (n, ty.0)).collect();
    abstract_pi_telescope(&resolved, body.0)
}

fn parse_univ_levels(levels: Option<Vec<UnivLevelInput>>) -> PyResult<Vec<UnivLevel>> {
    match levels {
        None => Ok(Vec::new()),
        Some(inputs) => inputs
            .into_iter()
            .map(try_build_univ_level)
            .collect::<PyResult<Vec<_>>>(),
    }
}

/// Build a constant reference expression.
#[pyfunction]
#[pyo3(signature = (name, *, env = None, univ_levels = None))]
pub fn const_(
    name: String,
    env: Option<&PyEnvironment>,
    univ_levels: Option<Vec<UnivLevelInput>>,
) -> PyResult<Expr> {
    let Some(env) = env else {
        let levels = parse_univ_levels(univ_levels)?;
        return Ok(Expr::const_(name, levels));
    };

    let shared = env.shared();
    let guard = shared
        .read()
        .map_err(|_| PyRuntimeError::new_err("Environment read lock poisoned"))?;
    let Some(decl) = guard.get(&name) else {
        return Err(PyValueError::new_err(format!(
            "Unknown constant '{name}' in environment"
        )));
    };

    let expected_params: &[String] = match decl {
        Declaration::Definition(d) => &d.level_params,
        Declaration::Axiom(d) => &d.level_params,
        Declaration::Inductive(d) => &d.level_params,
        Declaration::Constructor(d) => &d.level_params,
        Declaration::Recursor(d) => &d.level_params,
    };

    let resolved_levels = match univ_levels {
        None => expected_params
            .iter()
            .cloned()
            .map(UnivLevel::param)
            .collect(),
        Some(inputs) => {
            let lvls = parse_univ_levels(Some(inputs))?;
            if lvls.len() != expected_params.len() {
                return Err(PyValueError::new_err(format!(
                    "Constant '{name}' expects {} universe level(s), got {}",
                    expected_params.len(),
                    lvls.len()
                )));
            }
            lvls
        }
    };

    Ok(Expr::const_(name, resolved_levels))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(sort, m)?)?;
    m.add_function(wrap_pyfunction!(lit, m)?)?;
    m.add_function(wrap_pyfunction!(var, m)?)?;
    m.add_function(wrap_pyfunction!(free_var, m)?)?;
    m.add_function(wrap_pyfunction!(app, m)?)?;
    m.add_function(wrap_pyfunction!(lam, m)?)?;
    m.add_function(wrap_pyfunction!(let_, m)?)?;
    m.add_function(wrap_pyfunction!(pi, m)?)?;
    m.add_function(wrap_pyfunction!(const_, m)?)?;
    Ok(())
}

/// Expression-construction helpers for the bundle specifications in
/// `builders::preset`. The preset modules only hold the `Spec`
/// definitions themselves; building the expressions inside them is
/// builder work and lives here, with the other expression builders.
pub(crate) mod spec_expr {
    use std::sync::Arc;

    use crate::ast::expr::Expr;
    use crate::ast::ops::{abstract_lam_telescope, abstract_pi_telescope, build_app};
    use crate::ast::univ_level::UnivLevel;
    use crate::elaborator::declaration::{cases_on_name, rec_name};

    pub(crate) fn sort_prop() -> Expr {
        Expr::sort(UnivLevel::zero())
    }

    pub(crate) fn sort_type() -> Expr {
        Expr::sort(UnivLevel::succ(Arc::new(UnivLevel::zero())))
    }

    pub(crate) fn type_level() -> UnivLevel {
        UnivLevel::succ(Arc::new(UnivLevel::zero()))
    }

    pub(crate) fn const_(name: &str) -> Expr {
        Expr::const_(name, vec![])
    }

    pub(crate) fn const_at(name: &str, levels: Vec<UnivLevel>) -> Expr {
        Expr::const_(name, levels)
    }

    pub(crate) fn fvar(name: &str) -> Expr {
        Expr::fvar(name)
    }

    pub(crate) fn app(head: Expr, args: Vec<Expr>) -> Expr {
        build_app(head, args)
    }

    pub(crate) fn pi(binders: Vec<(&str, Expr)>, body: Expr) -> Expr {
        let binders: Vec<(String, Expr)> = binders
            .into_iter()
            .map(|(name, ty)| (name.to_string(), ty))
            .collect();
        abstract_pi_telescope(&binders, body)
    }

    pub(crate) fn lam(binders: Vec<(&str, Expr)>, body: Expr) -> Expr {
        let binders: Vec<(String, Expr)> = binders
            .into_iter()
            .map(|(name, ty)| (name.to_string(), ty))
            .collect();
        abstract_lam_telescope(&binders, body)
    }

    pub(crate) fn sort_u() -> Expr {
        Expr::sort(UnivLevel::param("u"))
    }

    pub(crate) fn level_u() -> Vec<UnivLevel> {
        vec![UnivLevel::param("u")]
    }

    pub(crate) fn sort_v() -> Expr {
        Expr::sort(UnivLevel::param("v"))
    }

    pub(crate) fn level_uv() -> Vec<UnivLevel> {
        vec![UnivLevel::param("u"), UnivLevel::param("v")]
    }

    pub(crate) fn univ_max_u_v() -> UnivLevel {
        UnivLevel::max(
            Arc::new(UnivLevel::param("u")),
            Arc::new(UnivLevel::param("v")),
        )
    }

    pub(crate) fn nat_ty() -> Expr {
        const_("Nat")
    }

    pub(crate) fn nat_binary_ty() -> Expr {
        pi(vec![("n", nat_ty()), ("m", nat_ty())], nat_ty())
    }

    pub(crate) fn nat_motive() -> Expr {
        lam(vec![("_", nat_ty())], nat_ty())
    }

    pub(crate) fn nat_rec(zero_case: Expr, succ_case: Expr, major: Expr) -> Expr {
        app(
            const_at(&rec_name("Nat"), vec![type_level()]),
            vec![nat_motive(), zero_case, succ_case, major],
        )
    }

    pub(crate) fn nat_succ(expr: Expr) -> Expr {
        app(const_("Nat.succ"), vec![expr])
    }

    pub(crate) fn nat_cases_on(major: Expr, zero_case: Expr, succ_case: Expr) -> Expr {
        nat_cases_on_to(nat_ty(), major, zero_case, succ_case)
    }

    pub(crate) fn nat_cases_on_to(
        result: Expr,
        major: Expr,
        zero_case: Expr,
        succ_case: Expr,
    ) -> Expr {
        app(
            const_at(&cases_on_name("Nat"), vec![type_level()]),
            vec![
                lam(vec![("_", nat_ty())], result),
                major,
                zero_case,
                succ_case,
            ],
        )
    }

    pub(crate) fn int_ty() -> Expr {
        const_("Int")
    }

    pub(crate) fn int_binary_ty() -> Expr {
        pi(vec![("a", int_ty()), ("b", int_ty())], int_ty())
    }

    pub(crate) fn int_cases_on(major: Expr, of_nat_case: Expr, neg_succ_case: Expr) -> Expr {
        int_cases_on_to(int_ty(), major, of_nat_case, neg_succ_case)
    }

    pub(crate) fn int_cases_on_to(
        result: Expr,
        major: Expr,
        of_nat_case: Expr,
        neg_succ_case: Expr,
    ) -> Expr {
        app(
            const_at(&cases_on_name("Int"), vec![type_level()]),
            vec![
                lam(vec![("_", int_ty())], result),
                major,
                of_nat_case,
                neg_succ_case,
            ],
        )
    }

    pub(crate) fn bool_ty() -> Expr {
        const_("Bool")
    }

    pub(crate) fn bool_cases_on_to(
        result: Expr,
        major: Expr,
        true_case: Expr,
        false_case: Expr,
    ) -> Expr {
        app(
            const_at(&cases_on_name("Bool"), vec![type_level()]),
            vec![
                lam(vec![("_", bool_ty())], result),
                major,
                true_case,
                false_case,
            ],
        )
    }

    pub(crate) fn float_ty() -> Expr {
        const_("Float")
    }

    pub(crate) fn float_cases_on_to(result: Expr, major: Expr, mk_case: Expr) -> Expr {
        app(
            const_at(&cases_on_name("Float"), vec![type_level()]),
            vec![lam(vec![("_", float_ty())], result), major, mk_case],
        )
    }

    pub(crate) fn nat_rec_to(motive: Expr, zero_case: Expr, succ_case: Expr, major: Expr) -> Expr {
        app(
            const_at(&rec_name("Nat"), vec![type_level()]),
            vec![motive, zero_case, succ_case, major],
        )
    }

    pub(crate) fn code_point_ty() -> Expr {
        const_("UnicodeCodePoint")
    }

    pub(crate) fn string_ty() -> Expr {
        const_("String")
    }

    pub(crate) fn list_code_point_ty() -> Expr {
        app(const_at("List", vec![type_level()]), vec![code_point_ty()])
    }

    pub(crate) fn list_rec(
        motive_result: Expr,
        nil_case: Expr,
        cons_case: Expr,
        major: Expr,
    ) -> Expr {
        app(
            const_at(&rec_name("List"), vec![type_level(), type_level()]),
            vec![
                code_point_ty(),
                lam(vec![("_", list_code_point_ty())], motive_result),
                nil_case,
                cons_case,
                major,
            ],
        )
    }
}
