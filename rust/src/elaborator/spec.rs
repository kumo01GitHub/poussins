//! PyO3 declaration specification classes (`*Spec`) passed from Python to the elaborator.

use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::ast::expr::ExprInput;

/// Specification for declaring an axiom in an [`Environment`].
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct AxiomSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
}

#[pymethods]
impl AxiomSpec {
    #[new]
    fn new(name: String, ty: ExprInput) -> Self {
        Self { name, ty: ty.0 }
    }
}

/// Specification for admitting an unproven theorem in an [`Environment`].
///
/// The elaborator lowers this to a valueless `AxiomDecl` with
/// `admitted = true`, keeping it distinguishable from an intended axiom.
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct AdmittedSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
}

#[pymethods]
impl AdmittedSpec {
    #[new]
    fn new(name: String, ty: ExprInput) -> Self {
        Self { name, ty: ty.0 }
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
    pub is_opaque: bool,
}

#[pymethods]
impl DefinitionSpec {
    #[new]
    #[pyo3(signature = (name, ty, value, is_opaque = false))]
    fn new(name: String, ty: ExprInput, value: ExprInput, is_opaque: bool) -> Self {
        Self {
            name,
            ty: ty.0,
            value: value.0,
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
}

#[pymethods]
impl TheoremSpec {
    #[new]
    fn new(name: String, ty: ExprInput, value: ExprInput) -> Self {
        Self {
            name,
            ty: ty.0,
            value: value.0,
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
}

#[pymethods]
impl InductiveSpec {
    #[new]
    fn new(name: String, ty: ExprInput, constructors: Vec<(String, ExprInput)>) -> Self {
        Self {
            name,
            ty: ty.0,
            constructors: constructors
                .into_iter()
                .map(|(cname, cty)| (cname, cty.0))
                .collect(),
        }
    }
}

/// Register declaration specification classes into the `poussins._core` Python module.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<AxiomSpec>()?;
    m.add_class::<AdmittedSpec>()?;
    m.add_class::<DefinitionSpec>()?;
    m.add_class::<TheoremSpec>()?;
    m.add_class::<InductiveSpec>()?;
    Ok(())
}
