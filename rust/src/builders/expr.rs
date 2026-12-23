use std::sync::Arc;

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;

use crate::ast::expr::{Expr, ExprInput, PrimitiveValue};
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

/// Build a `Nat` primitive value. Internal entry point for the typed
/// framework constructor; there is deliberately no generic primitive
/// builder in the public API.
#[pyfunction(name = "_nat_prim")]
pub fn nat_prim(value: u64) -> Expr {
    Expr::prim(PrimitiveValue::Nat(value))
}

/// Build a `String` primitive value. Internal entry point for the typed
/// framework constructor.
#[pyfunction(name = "_string_prim")]
pub fn string_prim(value: &Bound<'_, PyAny>) -> PyResult<Expr> {
    // Route through the payload conversion so lone surrogates round-trip.
    Ok(Expr::prim(PrimitiveValue::string_from_py(value)?))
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
    m.add_function(wrap_pyfunction!(nat_prim, m)?)?;
    m.add_function(wrap_pyfunction!(string_prim, m)?)?;
    m.add_function(wrap_pyfunction!(var, m)?)?;
    m.add_function(wrap_pyfunction!(free_var, m)?)?;
    m.add_function(wrap_pyfunction!(app, m)?)?;
    m.add_function(wrap_pyfunction!(lam, m)?)?;
    m.add_function(wrap_pyfunction!(let_, m)?)?;
    m.add_function(wrap_pyfunction!(pi, m)?)?;
    m.add_function(wrap_pyfunction!(const_, m)?)?;
    Ok(())
}
