//! PyO3 declaration specification classes (`*Spec`) passed from Python to the elaborator.

use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::builders::expr::ExprInput;

/// Specification for declaring an axiom in an [`Environment`].
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct AxiomSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
    #[pyo3(get)]
    pub level_params: Option<Vec<String>>,
}

#[pymethods]
impl AxiomSpec {
    #[new]
    #[pyo3(signature = (name, ty, level_params = None))]
    fn new(name: String, ty: ExprInput, level_params: Option<Vec<String>>) -> Self {
        Self {
            name,
            ty: ty.0,
            level_params,
        }
    }
}

/// Specification for declaring a transparent or opaque definition in an [`Environment`].
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct DefinitionSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
    #[pyo3(get)]
    pub value: Expr,
    #[pyo3(get)]
    pub level_params: Option<Vec<String>>,
    #[pyo3(get)]
    pub is_opaque: bool,
}

#[pymethods]
impl DefinitionSpec {
    #[new]
    #[pyo3(signature = (name, ty, value, level_params = None, is_opaque = false))]
    fn new(
        name: String,
        ty: ExprInput,
        value: ExprInput,
        level_params: Option<Vec<String>>,
        is_opaque: bool,
    ) -> Self {
        Self {
            name,
            ty: ty.0,
            value: value.0,
            level_params,
            is_opaque,
        }
    }
}

/// Specification for declaring an opaque theorem in an [`Environment`].
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct TheoremSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
    #[pyo3(get)]
    pub value: Expr,
    #[pyo3(get)]
    pub level_params: Option<Vec<String>>,
}

#[pymethods]
impl TheoremSpec {
    #[new]
    #[pyo3(signature = (name, ty, value, level_params = None))]
    fn new(
        name: String,
        ty: ExprInput,
        value: ExprInput,
        level_params: Option<Vec<String>>,
    ) -> Self {
        Self {
            name,
            ty: ty.0,
            value: value.0,
            level_params,
        }
    }
}

/// Specification for declaring an inductive type and its constructors in an [`Environment`].
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct InductiveSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
    #[pyo3(get)]
    pub constructors: Vec<(String, Expr)>,
    #[pyo3(get)]
    pub num_params: usize,
    #[pyo3(get)]
    pub level_params: Option<Vec<String>>,
}

#[pymethods]
impl InductiveSpec {
    #[new]
    #[pyo3(signature = (name, ty, constructors, num_params = 0, level_params = None))]
    fn new(
        name: String,
        ty: ExprInput,
        constructors: Vec<(String, ExprInput)>,
        num_params: usize,
        level_params: Option<Vec<String>>,
    ) -> Self {
        Self {
            name,
            ty: ty.0,
            constructors: constructors
                .into_iter()
                .map(|(cname, cty)| (cname, cty.0))
                .collect(),
            num_params,
            level_params,
        }
    }
}

/// Register declaration specification classes into the `poussins._core` Python module.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<AxiomSpec>()?;
    m.add_class::<DefinitionSpec>()?;
    m.add_class::<TheoremSpec>()?;
    m.add_class::<InductiveSpec>()?;
    Ok(())
}
