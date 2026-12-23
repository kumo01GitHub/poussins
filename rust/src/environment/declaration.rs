use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;

use crate::ast::expr::Expr;

/// A definition declaration in the environment.
#[pyclass(module = "poussins._core", frozen, get_all)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionDecl {
    pub name: String,
    pub ty: Expr,
    pub value: Expr,
    pub level_params: Vec<String>,
    pub mutual_decls: Vec<String>,
    pub is_opaque: bool,
    /// True only for a primitive declaration registered through a Rust
    /// primitive bundle. The kernel accelerates / types primitive values
    /// only against declarations carrying this mark.
    pub is_prim: bool,
}

impl std::fmt::Display for DefinitionDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_opaque {
            write!(f, "theorem {} : {}", self.name, self.ty)
        } else {
            write!(f, "def {} : {} := {}", self.name, self.ty, self.value)
        }
    }
}

/// An axiom declaration in the environment.
#[pyclass(module = "poussins._core", frozen, get_all)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AxiomDecl {
    pub name: String,
    pub ty: Expr,
    pub level_params: Vec<String>,
    /// True for an admitted (unproven) theorem, false for an intended axiom.
    pub admitted: bool,
}

impl std::fmt::Display for AxiomDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.admitted {
            write!(f, "admitted {} : {}", self.name, self.ty)
        } else {
            write!(f, "axiom {} : {}", self.name, self.ty)
        }
    }
}

/// An inductive type declaration in the environment.
#[pyclass(module = "poussins._core", frozen, get_all)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InductiveDecl {
    pub name: String,
    pub ty: Expr,
    pub level_params: Vec<String>,
    pub num_params: usize,
    pub mutual_decls: Vec<String>,
    pub constructor_names: Vec<String>,
    pub recursor_names: Vec<String>,
    /// Name of the generated `casesOn` auxiliary definition, if any
    /// (absent for inductives without constructors).
    pub cases_on_name: Option<String>,
    /// Name of the generated `recOn` auxiliary definition, if any.
    pub rec_on_name: Option<String>,
    /// Name of the generated `indCasesOn` auxiliary definition (derived
    /// from `.ind`), if any.
    pub ind_cases_on_name: Option<String>,
    /// Name of the generated `indRecOn` auxiliary definition (derived
    /// from `.ind`), if any.
    pub ind_rec_on_name: Option<String>,
    /// True only for a primitive root type registered through a Rust
    /// primitive bundle (see `DefinitionDecl::is_prim`).
    pub is_prim: bool,
}

impl std::fmt::Display for InductiveDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "inductive {} : {}", self.name, self.ty)
    }
}

/// A constructor declaration in the environment.
#[pyclass(module = "poussins._core", frozen, get_all)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstructorDecl {
    pub name: String,
    pub ty: Expr,
    pub level_params: Vec<String>,
    pub inductive_name: String,
}

impl std::fmt::Display for ConstructorDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "constructor {} : {}", self.name, self.ty)
    }
}

/// A computation rule for a recursor applied to a specific constructor.
#[pyclass(module = "poussins._core", frozen, get_all)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecursorRule {
    pub constructor_name: String,
    pub num_fields: usize,
    pub rhs: Expr,
}

impl std::fmt::Display for RecursorRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}(num_fields={}) => {}",
            self.constructor_name, self.num_fields, self.rhs
        )
    }
}

/// A recursor declaration in the environment.
#[pyclass(module = "poussins._core", frozen, get_all)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecursorDecl {
    pub name: String,
    pub ty: Expr,
    pub level_params: Vec<String>,
    pub mutual_decls: Vec<String>,
    pub num_params: usize,
    pub num_indices: usize,
    pub num_motives: usize,
    pub num_minors: usize,
    pub rules: Vec<RecursorRule>,
}

impl std::fmt::Display for RecursorDecl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "recursor {} : {}", self.name, self.ty)
    }
}

#[pymethods]
impl DefinitionDecl {
    fn __str__(&self) -> String {
        self.to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pymethods]
impl AxiomDecl {
    fn __str__(&self) -> String {
        self.to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pymethods]
impl InductiveDecl {
    fn __str__(&self) -> String {
        self.to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pymethods]
impl ConstructorDecl {
    fn __str__(&self) -> String {
        self.to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pymethods]
impl RecursorRule {
    fn __str__(&self) -> String {
        self.to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

#[pymethods]
impl RecursorDecl {
    fn __str__(&self) -> String {
        self.to_string()
    }

    fn __repr__(&self) -> String {
        self.__str__()
    }
}

/// Represents a declaration in the environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declaration {
    Definition(DefinitionDecl),
    Axiom(AxiomDecl),
    Inductive(InductiveDecl),
    Constructor(ConstructorDecl),
    Recursor(RecursorDecl),
}

impl Declaration {
    pub fn name(&self) -> &str {
        match self {
            Declaration::Definition(d) => &d.name,
            Declaration::Axiom(a) => &a.name,
            Declaration::Inductive(i) => &i.name,
            Declaration::Constructor(c) => &c.name,
            Declaration::Recursor(r) => &r.name,
        }
    }

    /// Whether this declaration is a primitive declaration registered
    /// through a primitive bundle. Only inductive root types and definition
    /// declarations (a primitive type such as `String`, or an accelerated
    /// operation) can carry the mark.
    pub fn is_prim(&self) -> bool {
        match self {
            Declaration::Definition(d) => d.is_prim,
            Declaration::Inductive(i) => i.is_prim,
            Declaration::Axiom(_) | Declaration::Constructor(_) | Declaration::Recursor(_) => false,
        }
    }
}

impl<'py> IntoPyObject<'py> for Declaration {
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        match self {
            Declaration::Definition(d) => d.into_bound_py_any(py),
            Declaration::Axiom(a) => a.into_bound_py_any(py),
            Declaration::Inductive(i) => i.into_bound_py_any(py),
            Declaration::Constructor(c) => c.into_bound_py_any(py),
            Declaration::Recursor(r) => r.into_bound_py_any(py),
        }
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<DefinitionDecl>()?;
    m.add_class::<AxiomDecl>()?;
    m.add_class::<InductiveDecl>()?;
    m.add_class::<ConstructorDecl>()?;
    m.add_class::<RecursorRule>()?;
    m.add_class::<RecursorDecl>()?;
    Ok(())
}
