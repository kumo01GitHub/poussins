//! Bidirectional conversion between `Environment` and its tuple data form.

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;

use crate::environment::declaration::Declaration;
use crate::environment::environment::{Environment, PyEnvironment};

// ---------------------------------------------------------------------------
// Environment data conversion (`_environment_to_data` / `_environment_from_data`)
// ---------------------------------------------------------------------------
//
// The data format is owned by builders/data: Python only connects it to
// pickle. The data is a tuple of declaration entries, one per primitive
// declaration (inductive / axiom / admitted / definition / theorem) in
// registration order, which is dependency order, so restore replays them
// once through the same elaboration + kernel registration path as
// `declare_*` -- no dependency-retry loop, and generated declarations
// (constructors, recursors, `casesOn` / `recOn` / `indCasesOn` /
// `indRecOn`) are excluded via the
// metadata on `InductiveDecl`, never by name guessing, and regenerated on
// restore. Inductive and definition entries carry a trailing `is_prim`
// field so primitive declarations survive a round trip; entries without
// it (older data) restore as non-primitive, never inferred from the name.

use std::collections::HashSet;

use pyo3::exceptions::PyTypeError;
use pyo3::types::PyTuple;

use super::expr;
use crate::elaborator::declaration::{
    elaborate_admitted, elaborate_axiom, elaborate_definition_with_prim,
    elaborate_inductive_with_prim, elaborate_theorem, register_inductive_with_aux,
};
use crate::elaborator::spec::{
    AdmittedSpec, AxiomSpec, DefinitionSpec, InductiveSpec, TheoremSpec,
};
use crate::kernel::declaration::{register_axiom, register_definition, register_theorem};

fn entry<'py>(py: Python<'py>, fields: Vec<Py<PyAny>>) -> PyResult<Py<PyAny>> {
    Ok(PyTuple::new(py, fields)?.unbind().into_any())
}

fn text_field<'py>(py: Python<'py>, text: &str) -> PyResult<Py<PyAny>> {
    Ok(text.into_pyobject(py)?.unbind().into_any())
}

#[pyfunction(name = "_environment_to_data")]
pub(crate) fn py_environment_to_data(py: Python<'_>, env: &PyEnvironment) -> PyResult<Py<PyAny>> {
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

    let mut entries = Vec::new();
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
                    constructors.push(entry(
                        py,
                        vec![text_field(py, &ctor.name)?, expr::to_py_data(py, &ctor.ty)?],
                    )?);
                }
                vec![
                    text_field(py, "inductive")?,
                    text_field(py, &ind.name)?,
                    expr::to_py_data(py, &ind.ty)?,
                    PyTuple::new(py, constructors)?.unbind().into_any(),
                    ind.is_prim.into_py_any(py)?,
                ]
            }
            Declaration::Axiom(axiom) => vec![
                text_field(py, if axiom.admitted { "admitted" } else { "axiom" })?,
                text_field(py, &axiom.name)?,
                expr::to_py_data(py, &axiom.ty)?,
            ],
            Declaration::Definition(definition) => {
                let mut fields = vec![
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
                ];
                if !definition.is_opaque {
                    fields.push(definition.is_prim.into_py_any(py)?);
                }
                fields
            }
            // Constructors and recursors only exist as generated
            // declarations of an inductive, handled above.
            Declaration::Constructor(_) | Declaration::Recursor(_) => continue,
        };
        entries.push(entry(py, fields)?);
    }
    Ok(PyTuple::new(py, entries)?.unbind().into_any())
}

#[pyfunction(name = "_environment_from_data")]
pub(crate) fn py_environment_from_data(data: &Bound<'_, PyAny>) -> PyResult<PyEnvironment> {
    let py = data.py();
    let entries = data.extract::<Vec<Py<PyAny>>>()?;
    let mut env = Environment::new();
    // Entries are in registration (dependency) order, so a single replay
    // pass suffices; a failure is a real error, reported as-is.
    for entry in &entries {
        let fields = entry.bind(py).extract::<Vec<Py<PyAny>>>()?;
        let field = |index: usize| -> PyResult<&Bound<'_, PyAny>> {
            fields
                .get(index)
                .map(|item| item.bind(py))
                .ok_or_else(|| PyTypeError::new_err("Incomplete declaration entry"))
        };
        let kind = field(0)?.extract::<String>()?;
        match kind.as_str() {
            "inductive" if fields.len() == 4 || fields.len() == 5 => {
                let constructors = field(3)?
                    .extract::<Vec<Py<PyAny>>>()?
                    .iter()
                    .map(|ctor| {
                        let ctor = ctor.bind(py).extract::<Vec<Py<PyAny>>>()?;
                        if ctor.len() != 2 {
                            return Err(PyTypeError::new_err("Invalid constructor entry"));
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
                let is_prim = if fields.len() == 5 {
                    field(4)?.extract::<bool>()?
                } else {
                    false
                };
                let (ind_decl, ctor_decls, rec_decls, aux_defs) =
                    elaborate_inductive_with_prim(&env, &spec, is_prim)?;
                register_inductive_with_aux(&mut env, ind_decl, ctor_decls, rec_decls, aux_defs)?;
            }
            "axiom" if fields.len() == 3 => {
                let spec = AxiomSpec {
                    name: field(1)?.extract()?,
                    ty: expr::from_py_data(field(2)?)?,
                };
                register_axiom(&mut env, elaborate_axiom(&spec))?;
            }
            "admitted" if fields.len() == 3 => {
                let spec = AdmittedSpec {
                    name: field(1)?.extract()?,
                    ty: expr::from_py_data(field(2)?)?,
                };
                register_axiom(&mut env, elaborate_admitted(&spec))?;
            }
            "definition" if fields.len() == 4 || fields.len() == 5 => {
                let spec = DefinitionSpec {
                    name: field(1)?.extract()?,
                    ty: expr::from_py_data(field(2)?)?,
                    value: expr::from_py_data(field(3)?)?,
                    is_opaque: false,
                };
                let is_prim = if fields.len() == 5 {
                    field(4)?.extract::<bool>()?
                } else {
                    false
                };
                register_definition(&mut env, elaborate_definition_with_prim(&spec, is_prim))?;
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
                    "Unknown declaration entry '{kind}'"
                )));
            }
        }
    }
    Ok(PyEnvironment::from_inner(env))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(py_environment_to_data, m)?)?;
    m.add_function(wrap_pyfunction!(py_environment_from_data, m)?)?;
    Ok(())
}
