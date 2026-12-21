use indexmap::IndexMap;
use std::sync::{Arc, RwLock};

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;

use super::declaration::{ConstructorDecl, Declaration, RecursorDecl};

/// Pure Rust environment mapping declaration names to their kernel declarations.
///
/// Declarations are kept in registration order (`IndexMap`), which is also
/// dependency order: a declaration is only registered after everything it
/// references. Environment data conversion relies on this to replay
/// declarations without a dependency-retry loop.
#[derive(Clone, Default)]
pub struct Environment {
    declarations: IndexMap<String, Declaration>,
}

impl Environment {
    /// Create a new empty environment.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn has(&self, name: &str) -> bool {
        self.declarations.contains_key(name)
    }

    pub fn get(&self, name: &str) -> Option<&Declaration> {
        self.declarations.get(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Declaration)> {
        self.declarations.iter()
    }

    pub fn len(&self) -> usize {
        self.declarations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.declarations.is_empty()
    }

    /// Insert a declaration into the environment.
    pub fn insert(&mut self, name: String, declaration: Declaration) {
        self.declarations.insert(name, declaration);
    }

    /// Remove a declaration by name (used for crate-internal transactional rollback).
    pub(crate) fn remove(&mut self, name: &str) {
        self.declarations.shift_remove(name);
    }
}

/// Python-facing shared handle to a single [`Environment`] instance.
///
/// Constructed exclusively by Rust builders/entry points (no Python `__init__`),
/// backed by `Arc<RwLock<Environment>>` so Python and Rust share one backing store.
#[pyclass(name = "Environment", module = "poussins._core", frozen)]
#[derive(Clone)]
pub struct PyEnvironment {
    inner: Arc<RwLock<Environment>>,
}

impl PyEnvironment {
    /// Wrap an existing pure-Rust [`Environment`] in a shared handle.
    pub fn from_inner(env: Environment) -> Self {
        Self {
            inner: Arc::new(RwLock::new(env)),
        }
    }

    pub(crate) fn from_shared(inner: Arc<RwLock<Environment>>) -> Self {
        Self { inner }
    }

    /// Return a cloned `Arc` handle to the underlying shared environment.
    pub(crate) fn shared(&self) -> Arc<RwLock<Environment>> {
        Arc::clone(&self.inner)
    }

    fn read_guard(&self) -> PyResult<std::sync::RwLockReadGuard<'_, Environment>> {
        self.inner
            .read()
            .map_err(|_| PyRuntimeError::new_err("Environment read lock poisoned"))
    }
}

#[pymethods]
impl PyEnvironment {
    /// Check whether a declaration with `name` exists in the environment.
    pub fn has(&self, name: &str) -> PyResult<bool> {
        Ok(self.read_guard()?.has(name))
    }

    /// Return the declaration with `name`, if present.
    pub fn get(&self, name: &str) -> PyResult<Option<Declaration>> {
        Ok(self.read_guard()?.get(name).cloned())
    }

    /// Return all constructor declarations for the given inductive type name.
    pub fn get_ctors(&self, inductive_name: &str) -> PyResult<Vec<ConstructorDecl>> {
        let env = self.read_guard()?;
        let Some(Declaration::Inductive(ind)) = env.get(inductive_name) else {
            return Err(PyValueError::new_err(format!(
                "'{inductive_name}' is not a valid InductiveDeclaration."
            )));
        };
        ind.constructor_names
            .iter()
            .map(|ctor_name| match env.get(ctor_name) {
                Some(Declaration::Constructor(c)) => Ok(c.clone()),
                _ => Err(PyValueError::new_err(format!(
                    "Constructor '{ctor_name}' for inductive '{inductive_name}' is not valid."
                ))),
            })
            .collect()
    }

    /// Return all recursor declarations for the given inductive type name.
    pub fn get_recs(&self, inductive_name: &str) -> PyResult<Vec<RecursorDecl>> {
        let env = self.read_guard()?;
        let Some(Declaration::Inductive(ind)) = env.get(inductive_name) else {
            return Err(PyValueError::new_err(format!(
                "'{inductive_name}' is not a valid InductiveDeclaration."
            )));
        };
        ind.recursor_names
            .iter()
            .map(|rec_name| match env.get(rec_name) {
                Some(Declaration::Recursor(r)) => Ok(r.clone()),
                _ => Err(PyValueError::new_err(format!(
                    "Recursor '{rec_name}' for inductive '{inductive_name}' is not valid."
                ))),
            })
            .collect()
    }

    /// Return all registered declaration names.
    pub fn names(&self) -> PyResult<Vec<String>> {
        Ok(self.read_guard()?.iter().map(|(k, _)| k.clone()).collect())
    }

    /// Return all registered declarations in one boundary crossing.
    pub fn items(&self) -> PyResult<Vec<(String, Declaration)>> {
        Ok(self
            .read_guard()?
            .iter()
            .map(|(name, declaration)| (name.clone(), declaration.clone()))
            .collect())
    }

    fn __contains__(&self, name: &str) -> PyResult<bool> {
        self.has(name)
    }

    fn __len__(&self) -> PyResult<usize> {
        Ok(self.read_guard()?.len())
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyEnvironment>()?;
    m.add_function(wrap_pyfunction!(py_environment_to_data, m)?)?;
    m.add_function(wrap_pyfunction!(py_environment_from_data, m)?)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Environment data conversion (`_environment_to_data` / `_environment_from_data`)
// ---------------------------------------------------------------------------
//
// The tuple-record format is owned here, mirroring `_expr_to_data` /
// `_univ_level_to_data`: Python only connects it to pickle. Records are the
// primitive declarations (inductive / axiom / definition / theorem) in
// registration order, which is dependency order, so restore replays them
// once through the same elaboration + kernel registration path as
// `declare_*` -- no dependency-retry loop, and generated declarations
// (constructors, recursors, `casesOn` / `recOn` / `indCasesOn` /
// `indRecOn`) are excluded via the
// metadata on `InductiveDecl`, never by name guessing, and regenerated on
// restore.

use std::collections::HashSet;

use pyo3::exceptions::PyTypeError;
use pyo3::types::PyTuple;

use crate::ast::expr;
use crate::elaborator::declaration::{
    elaborate_axiom, elaborate_definition, elaborate_inductive, elaborate_theorem,
    register_inductive_with_aux,
};
use crate::elaborator::spec::{AxiomSpec, DefinitionSpec, InductiveSpec, TheoremSpec};
use crate::kernel::declaration::{register_axiom, register_definition, register_theorem};

fn record<'py>(py: Python<'py>, fields: Vec<Py<PyAny>>) -> PyResult<Py<PyAny>> {
    Ok(PyTuple::new(py, fields)?.unbind().into_any())
}

fn text_field<'py>(py: Python<'py>, text: &str) -> PyResult<Py<PyAny>> {
    Ok(text.into_pyobject(py)?.unbind().into_any())
}

#[pyfunction(name = "_environment_to_data")]
fn py_environment_to_data(py: Python<'_>, env: &PyEnvironment) -> PyResult<Py<PyAny>> {
    let env = env.read_guard()?;

    // Generated declarations are regenerated when their inductive is
    // replayed; exclude them by metadata, not by name pattern.
    let mut generated: HashSet<&str> = HashSet::new();
    for (_, declaration) in env.iter() {
        if let Declaration::Inductive(ind) = declaration {
            generated.extend(ind.constructor_names.iter().map(String::as_str));
            generated.extend(ind.recursor_names.iter().map(String::as_str));
            if let Some(name) = &ind.cases_on_name {
                generated.insert(name.as_str());
            }
            if let Some(name) = &ind.rec_on_name {
                generated.insert(name.as_str());
            }
            if let Some(name) = &ind.ind_cases_on_name {
                generated.insert(name.as_str());
            }
            if let Some(name) = &ind.ind_rec_on_name {
                generated.insert(name.as_str());
            }
        }
    }

    let mut records = Vec::new();
    for (name, declaration) in env.iter() {
        if generated.contains(name.as_str()) {
            continue;
        }
        let fields = match declaration {
            Declaration::Inductive(ind) => {
                let mut constructors = Vec::new();
                for ctor_name in &ind.constructor_names {
                    let Some(Declaration::Constructor(ctor)) = env.get(ctor_name) else {
                        return Err(PyTypeError::new_err(format!(
                            "'{ctor_name}' is not an inductive constructor"
                        )));
                    };
                    constructors.push(record(
                        py,
                        vec![text_field(py, &ctor.name)?, expr::to_py_data(py, &ctor.ty)?],
                    )?);
                }
                vec![
                    text_field(py, "inductive")?,
                    text_field(py, &ind.name)?,
                    expr::to_py_data(py, &ind.ty)?,
                    PyTuple::new(py, constructors)?.unbind().into_any(),
                ]
            }
            Declaration::Axiom(axiom) => vec![
                text_field(py, "axiom")?,
                text_field(py, &axiom.name)?,
                expr::to_py_data(py, &axiom.ty)?,
            ],
            Declaration::Definition(definition) => vec![
                text_field(
                    py,
                    if definition.is_opaque {
                        "theorem"
                    } else {
                        "definition"
                    },
                )?,
                text_field(py, &definition.name)?,
                expr::to_py_data(py, &definition.ty)?,
                expr::to_py_data(py, &definition.value)?,
            ],
            // Constructors and recursors only exist as generated
            // declarations of an inductive, handled above.
            Declaration::Constructor(_) | Declaration::Recursor(_) => continue,
        };
        records.push(record(py, fields)?);
    }
    Ok(PyTuple::new(py, records)?.unbind().into_any())
}

#[pyfunction(name = "_environment_from_data")]
fn py_environment_from_data(data: &Bound<'_, PyAny>) -> PyResult<PyEnvironment> {
    let py = data.py();
    let records = data.extract::<Vec<Py<PyAny>>>()?;
    let mut env = Environment::new();
    // Records are in registration (dependency) order, so a single replay
    // pass suffices; a failure is a real error, reported as-is.
    for record in &records {
        let fields = record.bind(py).extract::<Vec<Py<PyAny>>>()?;
        let field = |index: usize| -> PyResult<&Bound<'_, PyAny>> {
            fields
                .get(index)
                .map(|item| item.bind(py))
                .ok_or_else(|| PyTypeError::new_err("Incomplete environment data record"))
        };
        let kind = field(0)?.extract::<String>()?;
        match kind.as_str() {
            "inductive" if fields.len() == 4 => {
                let constructors = field(3)?
                    .extract::<Vec<Py<PyAny>>>()?
                    .iter()
                    .map(|ctor| {
                        let ctor = ctor.bind(py).extract::<Vec<Py<PyAny>>>()?;
                        if ctor.len() != 2 {
                            return Err(PyTypeError::new_err("Invalid constructor data record"));
                        }
                        Ok((
                            ctor[0].bind(py).extract::<String>()?,
                            expr::from_py_data(ctor[1].bind(py))?,
                        ))
                    })
                    .collect::<PyResult<Vec<_>>>()?;
                let spec = InductiveSpec {
                    name: field(1)?.extract()?,
                    ty: expr::from_py_data(field(2)?)?,
                    constructors,
                };
                let (ind_decl, ctor_decls, rec_decls, aux_defs) = elaborate_inductive(&env, &spec)?;
                register_inductive_with_aux(&mut env, ind_decl, ctor_decls, rec_decls, aux_defs)?;
            }
            "axiom" if fields.len() == 3 => {
                let spec = AxiomSpec {
                    name: field(1)?.extract()?,
                    ty: expr::from_py_data(field(2)?)?,
                };
                register_axiom(&mut env, elaborate_axiom(&spec))?;
            }
            "definition" if fields.len() == 4 => {
                let spec = DefinitionSpec {
                    name: field(1)?.extract()?,
                    ty: expr::from_py_data(field(2)?)?,
                    value: expr::from_py_data(field(3)?)?,
                    is_opaque: false,
                };
                register_definition(&mut env, elaborate_definition(&spec))?;
            }
            "theorem" if fields.len() == 4 => {
                let spec = TheoremSpec {
                    name: field(1)?.extract()?,
                    ty: expr::from_py_data(field(2)?)?,
                    value: expr::from_py_data(field(3)?)?,
                };
                register_theorem(&mut env, elaborate_theorem(&spec))?;
            }
            _ => {
                return Err(PyTypeError::new_err(format!(
                    "Unknown environment data record '{kind}'"
                )));
            }
        }
    }
    Ok(PyEnvironment::from_inner(env))
}
