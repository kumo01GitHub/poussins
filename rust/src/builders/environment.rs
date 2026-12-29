//! Environment builder: assembles an `Environment` from ordinary
//! specifications and, separately, named primitive bundles. Bundle
//! contents are defined in `builders::primitive` (one module per
//! bundle); registering a named bundle into the environment being
//! built is done here, as part of building it.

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
use crate::environment::declaration::Declaration;
use crate::environment::environment::{Environment, PyEnvironment};
use crate::error::KernelError;
use crate::kernel::declaration::{register_axiom, register_definition, register_theorem};

use super::primitive::{float, int, nat, string};

/// Bundle name for the primitive `Nat` declarations. The bundle-name
/// constants are part of the `environment` argument vocabulary:
/// Python passes them as `environment(primitives=[NAT_PRIMITIVE])`.
/// Bundle contents live in `builders::primitive`; dispatch from
/// these names to a bundle happens here.
pub(crate) const NAT_PRIMITIVE: &str = "nat";

/// Bundle name for the primitive `String` declarations.
pub(crate) const STRING_PRIMITIVE: &str = "string";

/// Bundle name for the primitive `Int` declarations.
pub(crate) const INT_PRIMITIVE: &str = "int";

/// Bundle name for the primitive `Float` declarations.
pub(crate) const FLOAT_PRIMITIVE: &str = "float";

/// One entry of a primitive bundle: a preset specification and
/// whether registering it marks the declaration primitive. The
/// bundle modules in `builders::primitive` list these; only
/// registration here turns them into declarations.
pub(super) enum BundleEntry {
    Inductive { spec: InductiveSpec, is_prim: bool },
    Definition { spec: DefinitionSpec, is_prim: bool },
}

pub(super) fn inductive(spec: InductiveSpec, is_prim: bool) -> BundleEntry {
    BundleEntry::Inductive { spec, is_prim }
}

pub(super) fn definition(spec: DefinitionSpec, is_prim: bool) -> BundleEntry {
    BundleEntry::Definition { spec, is_prim }
}

fn bundle(name: &str) -> Option<Vec<BundleEntry>> {
    match name {
        NAT_PRIMITIVE => Some(nat::bundle()),
        STRING_PRIMITIVE => Some(string::bundle()),
        INT_PRIMITIVE => Some(int::bundle()),
        FLOAT_PRIMITIVE => Some(float::bundle()),
        _ => None,
    }
}

fn conflict(name: &str) -> KernelError {
    KernelError::BuilderError {
        message: format!(
            "primitive bundle declaration '{name}' conflicts with the existing declaration of the same \
             name; primitive bundles do not overwrite or upgrade existing declarations"
        ),
        target: Some(name.to_string()),
    }
}

fn register_entry(env: &mut Environment, entry: BundleEntry) -> PyResult<()> {
    match entry {
        BundleEntry::Definition { spec, is_prim } => {
            let decl = elaborate_definition(&spec, is_prim);
            match env.get(&decl.name) {
                None => Ok(register_definition(env, decl)?),
                Some(Declaration::Definition(existing)) if *existing == decl => Ok(()),
                Some(_) => Err(conflict(&decl.name).into()),
            }
        }
        BundleEntry::Inductive { spec, is_prim } => {
            let (ind_decl, ctor_decls, rec_decls, aux_defs) =
                elaborate_inductive(env, &spec, is_prim)?;
            if env.get(&ind_decl.name).is_none() {
                return Ok(register_inductive_with_aux(
                    env, ind_decl, ctor_decls, rec_decls, aux_defs,
                )?);
            }
            // Deduplicate only an exact match of the inductive and
            // its constructors, with every generated declaration
            // present. Recursor and auxiliary bodies carry fresh
            // binder names from elaboration, so they are identified
            // by presence: they are derived from this specification,
            // and the root/constructor match pins that specification.
            // Anything else is a same-name conflict.
            let root_exact = matches!(
                env.get(&ind_decl.name),
                Some(Declaration::Inductive(existing)) if *existing == ind_decl
            );
            let ctors_exact = ctor_decls.iter().all(|ctor| {
                matches!(
                    env.get(&ctor.name),
                    Some(Declaration::Constructor(existing)) if *existing == *ctor
                )
            });
            let generated_present = rec_decls
                .iter()
                .map(|rec| &rec.name)
                .chain(aux_defs.iter().map(|aux| &aux.name))
                .all(|name| env.get(name).is_some());
            let exact = root_exact && ctors_exact && generated_present;
            if exact {
                Ok(())
            } else {
                Err(conflict(&ind_decl.name).into())
            }
        }
    }
}

/// Register a whole primitive bundle into `env`, deduplicating
/// entries that are already present exactly. Overlapping entries
/// between bundles are identical, so enabling several bundles
/// deduplicates them; a conflicting same-name declaration is an
/// error, never a silent overwrite or upgrade. The bundle is
/// selected by name so `environment` can keep primitive bundles
/// structurally separate from specs.
fn register_primitive_bundle(env: &mut Environment, name: &str) -> PyResult<()> {
    let Some(entries) = bundle(name) else {
        return Err(KernelError::BuilderError {
            message: format!("unknown primitive bundle '{name}'; it is not supported"),
            target: Some(name.to_string()),
        }
        .into());
    };
    for entry in entries {
        register_entry(env, entry)?;
    }
    Ok(())
}

/// Build an environment from ordinary declaration specifications
/// and, separately, named primitive bundles.
///
/// `primitives` contains bundle-name constants, never specifications. Keeping the two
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
                let decl = elaborate_definition(&spec, false);
                if decl.is_opaque {
                    register_theorem(&mut env, decl)?;
                } else {
                    register_definition(&mut env, decl)?;
                }
            } else if let Ok(spec) = item.extract::<PyRef<'_, TheoremSpec>>() {
                let decl = elaborate_theorem(&spec);
                register_theorem(&mut env, decl)?;
            } else if let Ok(spec) = item.extract::<PyRef<'_, InductiveSpec>>() {
                let (ind_decl, ctor_decls, rec_decls, aux_defs) =
                    elaborate_inductive(&env, &spec, false)?;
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
    m.add("FLOAT_PRIMITIVE", FLOAT_PRIMITIVE)?;
    Ok(())
}
