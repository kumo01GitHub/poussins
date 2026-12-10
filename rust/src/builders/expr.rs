use std::sync::Arc;

use pyo3::exceptions::{PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyAny;

use crate::ast::expr::Expr;
use crate::ast::ops::{abstract_lam_telescope, abstract_pi_telescope, bind, build_app};
use crate::ast::univ_level::UnivLevel;
use crate::builders::univ_level::{try_build_univ_level, UnivLevelInput};
use crate::environment::declaration::Declaration;
use crate::environment::environment::PyEnvironment;

/// Input wrapper accepting either an `Expr` or a `str` (coerced into `Expr::FVar`).
pub struct ExprInput(pub Expr);

impl<'a, 'py> FromPyObject<'a, 'py> for ExprInput {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(s) = ob.extract::<String>() {
            Ok(Self(Expr::fvar(s)))
        } else {
            ob.extract::<Expr>().map(Self)
        }
    }
}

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
///
/// Supports two call forms:
/// - `const_(env, name, levels=None)`: looks up `name` in `env` to auto-fill or validate universe level params.
/// - `const_(name, levels=None)`: builds a pure `Expr::Const` without environment lookup (for forward/self references).
#[pyfunction]
#[pyo3(signature = (env_or_name, name_or_levels = None, levels = None))]
pub fn const_(
    env_or_name: &Bound<'_, PyAny>,
    name_or_levels: Option<&Bound<'_, PyAny>>,
    levels: Option<Vec<UnivLevelInput>>,
) -> PyResult<Expr> {
    if let Ok(env) = env_or_name.extract::<PyRef<'_, PyEnvironment>>() {
        let Some(name_obj) = name_or_levels else {
            return Err(PyTypeError::new_err(
                "const_(env, name, levels=None) requires 'name' as the second argument",
            ));
        };
        let name = name_obj.extract::<String>()?;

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

        let resolved_levels = match levels {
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

        return Ok(Expr::const_(name, resolved_levels));
    }

    if let Ok(name) = env_or_name.extract::<String>() {
        if levels.is_some() {
            return Err(PyTypeError::new_err(
                "const_(name, levels=None) accepts at most 2 arguments",
            ));
        }
        let parsed_levels = match name_or_levels {
            None => Vec::new(),
            Some(obj) if obj.is_none() => Vec::new(),
            Some(obj) => {
                let inputs = obj.extract::<Vec<UnivLevelInput>>()?;
                parse_univ_levels(Some(inputs))?
            }
        };
        return Ok(Expr::const_(name, parsed_levels));
    }

    Err(PyTypeError::new_err(
        "Expected Environment or str as the first argument to const_",
    ))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(sort, m)?)?;
    m.add_function(wrap_pyfunction!(var, m)?)?;
    m.add_function(wrap_pyfunction!(free_var, m)?)?;
    m.add_function(wrap_pyfunction!(app, m)?)?;
    m.add_function(wrap_pyfunction!(lam, m)?)?;
    m.add_function(wrap_pyfunction!(let_, m)?)?;
    m.add_function(wrap_pyfunction!(pi, m)?)?;
    m.add_function(wrap_pyfunction!(const_, m)?)?;
    Ok(())
}
