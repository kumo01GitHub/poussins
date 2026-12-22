use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use std::sync::{Arc, RwLock};

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;

use super::declaration::{ConstructorDecl, Declaration, RecursorDecl};
use crate::ast::ops::collect_const_names;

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

    pub(crate) fn read_guard(&self) -> PyResult<std::sync::RwLockReadGuard<'_, Environment>> {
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

    /// Return the names of admitted (unproven) declarations, in registration order.
    pub fn admitted_names(&self) -> PyResult<Vec<String>> {
        Ok(self
            .read_guard()?
            .iter()
            .filter_map(|(name, declaration)| match declaration {
                Declaration::Axiom(axiom) if axiom.admitted => Some(name.clone()),
                _ => None,
            })
            .collect())
    }

    /// Return the assumptions `name` transitively depends on.
    ///
    /// Intended axioms and admitted (unproven) declarations are reported
    /// separately, each in registration order. Dependencies are recomputed
    /// from declaration types, values, and recursor rules on every call;
    /// nothing is stored on the declarations themselves.
    pub fn assumptions(&self, name: &str) -> PyResult<HashMap<String, Vec<String>>> {
        let env = self.read_guard()?;
        if env.get(name).is_none() {
            return Err(PyValueError::new_err(format!(
                "'{name}' is not a declaration in this environment."
            )));
        }
        let mut visited: HashSet<String> = HashSet::new();
        let mut stack = vec![name.to_string()];
        while let Some(current) = stack.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            let Some(declaration) = env.get(&current) else {
                continue;
            };
            let mut referenced = HashSet::new();
            match declaration {
                Declaration::Definition(d) => {
                    referenced.extend(collect_const_names(&d.ty));
                    referenced.extend(collect_const_names(&d.value));
                }
                Declaration::Axiom(a) => referenced.extend(collect_const_names(&a.ty)),
                Declaration::Inductive(i) => referenced.extend(collect_const_names(&i.ty)),
                Declaration::Constructor(c) => referenced.extend(collect_const_names(&c.ty)),
                Declaration::Recursor(r) => {
                    referenced.extend(collect_const_names(&r.ty));
                    for rule in &r.rules {
                        referenced.extend(collect_const_names(&rule.rhs));
                    }
                }
            }
            stack.extend(referenced);
        }
        let mut axioms = Vec::new();
        let mut admitted = Vec::new();
        for (decl_name, declaration) in env.iter() {
            if !visited.contains(decl_name) {
                continue;
            }
            if let Declaration::Axiom(axiom) = declaration {
                if axiom.admitted {
                    admitted.push(decl_name.clone());
                } else {
                    axioms.push(decl_name.clone());
                }
            }
        }
        Ok(HashMap::from([
            ("axioms".to_string(), axioms),
            ("admitted".to_string(), admitted),
        ]))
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
    Ok(())
}
