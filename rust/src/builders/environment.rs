use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::PyAny;

use crate::elaborator::declaration::{
    elaborate_admitted, elaborate_axiom, elaborate_definition, elaborate_inductive,
    elaborate_theorem, register_inductive_with_aux,
};
use crate::elaborator::spec::{
    AdmittedSpec, AxiomSpec, DefinitionSpec, InductiveSpec, TheoremSpec,
};
use crate::environment::environment::{Environment, PyEnvironment};
use crate::kernel::declaration::{register_axiom, register_definition, register_theorem};

#[pyfunction]
#[pyo3(signature = (specs = None, *, base = None))]
pub fn environment(
    specs: Option<&Bound<'_, PyAny>>,
    base: Option<PyRef<'_, PyEnvironment>>,
) -> PyResult<PyEnvironment> {
    let mut env = if let Some(base_env) = base {
        base_env
            .shared()
            .read()
            .map_err(|_| PyRuntimeError::new_err("Environment read lock poisoned"))?
            .clone()
    } else {
        Environment::new()
    };

    if let Some(specs) = specs {
        for item in specs.try_iter()? {
            let item = item?;
            if let Ok(spec) = item.extract::<PyRef<'_, AxiomSpec>>() {
                let decl = elaborate_axiom(&spec);
                register_axiom(&mut env, decl)?;
            } else if let Ok(spec) = item.extract::<PyRef<'_, AdmittedSpec>>() {
                let decl = elaborate_admitted(&spec);
                register_axiom(&mut env, decl)?;
            } else if let Ok(spec) = item.extract::<PyRef<'_, DefinitionSpec>>() {
                let decl = elaborate_definition(&spec);
                if decl.is_opaque {
                    register_theorem(&mut env, decl)?;
                } else {
                    register_definition(&mut env, decl)?;
                }
            } else if let Ok(spec) = item.extract::<PyRef<'_, TheoremSpec>>() {
                let decl = elaborate_theorem(&spec);
                register_theorem(&mut env, decl)?;
            } else if let Ok(spec) = item.extract::<PyRef<'_, InductiveSpec>>() {
                let (ind_decl, ctor_decls, rec_decls, aux_defs) = elaborate_inductive(&env, &spec)?;
                register_inductive_with_aux(&mut env, ind_decl, ctor_decls, rec_decls, aux_defs)?;
            } else {
                return Err(PyTypeError::new_err(
                    "Expected one of: AxiomSpec, AdmittedSpec, DefinitionSpec, TheoremSpec, InductiveSpec",
                ));
            }
        }
    }

    Ok(PyEnvironment::from_inner(env))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(environment, m)?)?;
    Ok(())
}
