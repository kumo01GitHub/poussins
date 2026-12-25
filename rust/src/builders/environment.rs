//! Environment builder: assembles an `Environment` from ordinary
//! specifications and, separately, named primitive bundles (see
//! `builders::primitive` for the bundle definitions and
//! registration).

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

use super::primitive::register_primitive_bundle;

/// Bundle name for the primitive `Nat` declarations. The bundle-name
/// constants are part of the `environment` argument vocabulary:
/// Python passes them as `environment(primitives=[NAT_PRIMITIVE])`.
/// Bundle assembly itself lives in `builders::primitive`, which
/// refers to these constants for dispatch.
pub(crate) const NAT_PRIMITIVE: &str = "nat";

/// Bundle name for the primitive `String` declarations.
pub(crate) const STRING_PRIMITIVE: &str = "string";

/// Bundle name for the primitive `Int` declarations.
pub(crate) const INT_PRIMITIVE: &str = "int";

/// Build an environment from ordinary declaration specifications
/// and, separately, named primitive bundles.
///
/// `primitives` contains bundle-name constants (`NAT_PRIMITIVE`,
/// `STRING_PRIMITIVE`, `INT_PRIMITIVE`), never specifications. Keeping the two
/// arguments structurally separate is what lets Rust distinguish a
/// primitive bundle from an ordinary spec: a spec carries no
/// primitive information, and only the builder registering a named
/// bundle asks the elaborator to mark declarations primitive.
/// Primitive bundles are registered before `specs`, so specifications
/// may depend on primitive declarations.
#[pyfunction]
#[pyo3(signature = (specs = None, primitives = None, *, base = None))]
pub fn environment(
    specs: Option<&Bound<'_, PyAny>>,
    primitives: Option<&Bound<'_, PyAny>>,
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

    if let Some(primitives) = primitives {
        for item in primitives.try_iter()? {
            let item = item?;
            let name = item.extract::<String>().map_err(|_| {
                PyTypeError::new_err(
                    "primitives must contain bundle-name strings; other values are not supported",
                )
            })?;
            register_primitive_bundle(&mut env, &name)?;
        }
    }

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
                    "Expected one of: AxiomSpec, AdmittedSpec, DefinitionSpec, TheoremSpec, InductiveSpec; \
                     pass primitive bundle names separately as primitives=[...]",
                ));
            }
        }
    }

    Ok(PyEnvironment::from_inner(env))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(environment, m)?)?;
    m.add("NAT_PRIMITIVE", NAT_PRIMITIVE)?;
    m.add("STRING_PRIMITIVE", STRING_PRIMITIVE)?;
    m.add("INT_PRIMITIVE", INT_PRIMITIVE)?;
    Ok(())
}
