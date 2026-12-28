//! Proof goal representation for poussins.
//!
//! Unifies proof subgoals and metavariables into a single structure:
//! - An unassigned goal (`assignment == None`) represents an open proof obligation
//!   with target `statement` and an ordered `local_context` of accessible hypotheses/binders.
//! - An assigned goal (`assignment == Some(expr)`) holds a partial or complete proof term
//!   whose free variables are restricted to `local_context`.

use std::hash::{Hash, Hasher};

use pyo3::prelude::*;
use pyo3::types::PyTuple;
use uuid::Uuid;

use crate::ast::expr::Expr;

/// A declaration in a proof goal's ordered local context.
///
/// `value == None` represents a local hypothesis; `value == Some(_)` represents
/// a local `let` binding with a definition value.
#[pyclass(module = "poussins._core", eq, frozen, get_all)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalDecl {
    pub name: String,
    pub ty: Expr,
    pub value: Option<Expr>,
}

// Argument conversion at the Python boundary: a malformed tuple arity is a
// `ValueError` and a wrong argument type is a `TypeError`, following Python
// convention for `FromPyObject` extraction. These are not domain errors, so
// they deliberately stay builtin exceptions instead of `Elaboration*Error`.
impl<'a, 'py> FromPyObject<'a, 'py> for LocalDecl {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(binding) = ob.extract::<PyRef<LocalDecl>>() {
            return Ok(binding.clone());
        }
        if let Ok(tuple) = ob.cast::<PyTuple>() {
            if tuple.len() < 2 || tuple.len() > 3 {
                return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(
                    "LocalDecl tuple must contain (name, ty) or (name, ty, value)",
                ));
            }
            let name = tuple.get_item(0)?.extract::<String>()?;
            let ty = tuple.get_item(1)?.extract::<Expr>()?;
            let value = if tuple.len() == 3 {
                Some(tuple.get_item(2)?.extract::<Expr>()?)
            } else {
                None
            };
            return Ok(Self { name, ty, value });
        }
        Err(PyErr::new::<pyo3::exceptions::PyTypeError, _>(
            "Expected LocalDecl or (name, ty[, value]) tuple",
        ))
    }
}

#[pymethods]
impl LocalDecl {
    #[new]
    #[pyo3(signature = (name, ty, value = None))]
    fn new(name: String, ty: Expr, value: Option<Expr>) -> Self {
        Self { name, ty, value }
    }

    pub fn is_let(&self) -> bool {
        self.value.is_some()
    }

    pub fn is_hypothesis(&self) -> bool {
        self.value.is_none()
    }

    fn __str__(&self) -> String {
        self.to_string()
    }

    fn __repr__(&self) -> String {
        self.to_string()
    }
}

impl LocalDecl {
    pub fn hypothesis(name: impl Into<String>, ty: Expr) -> Self {
        Self {
            name: name.into(),
            ty,
            value: None,
        }
    }

    pub fn let_binding(name: impl Into<String>, ty: Expr, value: Expr) -> Self {
        Self {
            name: name.into(),
            ty,
            value: Some(value),
        }
    }

    pub fn from_hypotheses(bindings: &[(String, Expr)]) -> Vec<Self> {
        bindings
            .iter()
            .map(|(name, ty)| Self::hypothesis(name.clone(), ty.clone()))
            .collect()
    }
}

impl std::fmt::Display for LocalDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.value {
            Some(value) => write!(f, "{} : {} := {}", self.name, self.ty, value),
            None => write!(f, "{} : {}", self.name, self.ty),
        }
    }
}

/// A single proof goal, consisting of a target statement, an ordered local context
/// of hypotheses and binders, and an optional proof-term assignment.
#[pyclass(module = "poussins._core", eq, frozen, hash, get_all)]
#[derive(Clone, Debug)]
pub struct Goal {
    pub id: String,
    pub statement: Expr,
    pub local_context: Vec<LocalDecl>,
    pub assignment: Option<Expr>,
}

impl Goal {
    /// Create a new unassigned goal with a generated unique ID.
    pub fn new(statement: Expr, local_context: Vec<LocalDecl>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            statement,
            local_context,
            assignment: None,
        }
    }

    /// Create a new unassigned goal with an explicit ID (useful for deterministic tests).
    pub fn with_id(id: impl Into<String>, statement: Expr, local_context: Vec<LocalDecl>) -> Self {
        Self {
            id: id.into(),
            statement,
            local_context,
            assignment: None,
        }
    }

    /// Look up the type of the most recent local hypothesis with the given name.
    pub fn lookup_local(&self, name: &str) -> Option<&Expr> {
        self.local_context
            .iter()
            .rev()
            .find(|binding| binding.value.is_none() && binding.name == name)
            .map(|binding| &binding.ty)
    }
}

impl std::fmt::Display for Goal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for decl in &self.local_context {
            write!(f, "\n  {decl}")?;
        }
        write!(f, "\n⊢ {}", self.statement)
    }
}

#[pymethods]
impl Goal {
    pub fn is_closed(&self) -> bool {
        self.assignment.is_some()
    }

    pub fn has_local_hypothesis(&self, name: &str) -> bool {
        self.local_context
            .iter()
            .any(|binding| binding.value.is_none() && binding.name == name)
    }

    pub fn get_local_hypothesis(&self, name: &str) -> Option<Expr> {
        self.lookup_local(name).cloned()
    }

    fn __str__(&self) -> String {
        self.to_string()
    }

    fn __repr__(&self) -> String {
        self.to_string()
    }
}

impl PartialEq for Goal {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Goal {}

impl Hash for Goal {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

/// Register the `Goal` class into the `poussins._core` Python module.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<LocalDecl>()?;
    m.add_class::<Goal>()?;
    Ok(())
}
