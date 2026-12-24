//! Environment builder: assembles an `Environment` from ordinary
//! specifications and, separately, named primitive bundles.
//!
//! There is no primitive-specific builder layer. The bundle contents
//! (which preset specifications, which entries are primitive) are
//! defined here because registering them is part of building the
//! environment; `builders::preset` only holds the specifications.

use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::PyAny;

use crate::elaborator::declaration::{
    elaborate_admitted, elaborate_axiom, elaborate_definition, elaborate_definition_with_prim,
    elaborate_inductive, elaborate_inductive_with_prim, elaborate_theorem,
    register_inductive_with_aux,
};
use crate::elaborator::spec::{
    AdmittedSpec, AxiomSpec, DefinitionSpec, InductiveSpec, TheoremSpec,
};
use crate::environment::declaration::Declaration;
use crate::environment::environment::{Environment, PyEnvironment};
use crate::error::KernelError;
use crate::kernel::declaration::{register_axiom, register_definition, register_theorem};

use super::preset::{eq, exists, int, list, nat, py_exception, result, string};

/// Bundle name for the primitive `Nat` declarations.
const NAT_PRIMITIVE: &str = "nat";

/// Bundle name for the primitive `String` declarations.
const STRING_PRIMITIVE: &str = "string";

/// Bundle name for the primitive `Int` declarations.
const INT_PRIMITIVE: &str = "int";

enum BundleEntry {
    Inductive { spec: InductiveSpec, is_prim: bool },
    Definition { spec: DefinitionSpec, is_prim: bool },
}

fn inductive(spec: InductiveSpec, is_prim: bool) -> BundleEntry {
    BundleEntry::Inductive { spec, is_prim }
}

fn definition(spec: DefinitionSpec, is_prim: bool) -> BundleEntry {
    BundleEntry::Definition { spec, is_prim }
}

/// The Nat bundle: `Nat` and its accelerated operations are
/// primitive; `Eq`, `Exists`, and `Nat.le` accompany them.
fn nat_bundle() -> Vec<BundleEntry> {
    vec![
        inductive(eq::EQ_SPEC.clone(), false),
        inductive(exists::EXISTS_SPEC.clone(), false),
        inductive(nat::NAT_SPEC.clone(), true),
        definition(nat::NAT_ADD_SPEC.clone(), true),
        definition(nat::NAT_SUB_SPEC.clone(), true),
        definition(nat::NAT_MUL_SPEC.clone(), true),
        definition(nat::NAT_MOD_SPEC.clone(), true),
        definition(nat::NAT_DIV_SPEC.clone(), true),
        definition(nat::NAT_LE_SPEC.clone(), false),
    ]
}

/// The String bundle: `String` and its accelerated operations are
/// primitive. `Nat` / `Nat.add` are primitive here too because
/// code-point bound proofs are `Nat` literals checked by
/// `Nat.add` acceleration; `List` and `UnicodeCodePoint` accompany
/// as ordinary declarations.
fn string_bundle() -> Vec<BundleEntry> {
    vec![
        inductive(eq::EQ_SPEC.clone(), false),
        inductive(exists::EXISTS_SPEC.clone(), false),
        inductive(nat::NAT_SPEC.clone(), true),
        definition(nat::NAT_ADD_SPEC.clone(), true),
        definition(nat::NAT_LE_SPEC.clone(), false),
        inductive(list::LIST_SPEC.clone(), false),
        inductive(string::UNICODE_CODE_POINT_SPEC.clone(), false),
        definition(string::STRING_SPEC.clone(), true),
        definition(string::STRING_APPEND_SPEC.clone(), true),
        definition(string::STRING_LENGTH_SPEC.clone(), true),
    ]
}

/// The Int bundle: `Int` and its accelerated operations (including
/// the Python-semantics `Int.pyDiv` / `Int.pyMod`) are primitive.
/// The Nat and String declarations they depend on enter with the
/// same primitive marks as in their own bundles: `Int` constructors
/// carry `Nat` magnitudes, and the zero-division error carries a
/// `String` literal message. `Result` and `PyException` accompany
/// as ordinary declarations. This bundle is not part of the
/// standard environment; it is enabled only by naming it.
fn int_bundle() -> Vec<BundleEntry> {
    vec![
        inductive(eq::EQ_SPEC.clone(), false),
        inductive(exists::EXISTS_SPEC.clone(), false),
        inductive(nat::NAT_SPEC.clone(), true),
        definition(nat::NAT_ADD_SPEC.clone(), true),
        definition(nat::NAT_SUB_SPEC.clone(), true),
        definition(nat::NAT_MUL_SPEC.clone(), true),
        definition(nat::NAT_MOD_SPEC.clone(), true),
        definition(nat::NAT_DIV_SPEC.clone(), true),
        definition(nat::NAT_LE_SPEC.clone(), false),
        inductive(list::LIST_SPEC.clone(), false),
        inductive(string::UNICODE_CODE_POINT_SPEC.clone(), false),
        definition(string::STRING_SPEC.clone(), true),
        definition(string::STRING_APPEND_SPEC.clone(), true),
        definition(string::STRING_LENGTH_SPEC.clone(), true),
        inductive(result::RESULT_SPEC.clone(), false),
        inductive(py_exception::PY_EXCEPTION_SPEC.clone(), false),
        inductive(int::INT_SPEC.clone(), true),
        definition(int::INT_ADD_SPEC.clone(), true),
        definition(int::INT_SUB_SPEC.clone(), true),
        definition(int::INT_MUL_SPEC.clone(), true),
        definition(int::INT_MOD_SPEC.clone(), true),
        definition(int::INT_DIV_SPEC.clone(), true),
        definition(int::INT_PY_DIV_SPEC.clone(), true),
        definition(int::INT_PY_MOD_SPEC.clone(), true),
    ]
}

fn bundle(name: &str) -> Option<Vec<BundleEntry>> {
    match name {
        NAT_PRIMITIVE => Some(nat_bundle()),
        STRING_PRIMITIVE => Some(string_bundle()),
        INT_PRIMITIVE => Some(int_bundle()),
        _ => None,
    }
}

fn conflict(name: &str) -> KernelError {
    KernelError::BuilderFailure {
        message: format!(
            "primitive bundle declaration '{name}' conflicts with the existing declaration of the same \
             name; primitive bundles do not overwrite or upgrade existing declarations"
        ),
        target: Some(name.to_string()),
    }
}

fn register_entry(env: &mut Environment, entry: BundleEntry) -> Result<(), KernelError> {
    match entry {
        BundleEntry::Definition { spec, is_prim } => {
            let decl = elaborate_definition_with_prim(&spec, is_prim);
            match env.get(&decl.name) {
                None => register_definition(env, decl),
                Some(existing) if *existing == Declaration::Definition(decl.clone()) => Ok(()),
                Some(_) => Err(conflict(&decl.name)),
            }
        }
        BundleEntry::Inductive { spec, is_prim } => {
            let (ind_decl, ctor_decls, rec_decls, aux_defs) =
                elaborate_inductive_with_prim(env, &spec, is_prim)?;
            if env.get(&ind_decl.name).is_none() {
                return register_inductive_with_aux(env, ind_decl, ctor_decls, rec_decls, aux_defs);
            }
            // Deduplicate only an exact match of the inductive and
            // its constructors, with every generated declaration
            // present. Recursor and auxiliary bodies carry fresh
            // binder names from elaboration, so they are identified
            // by presence: they are derived from this specification,
            // and the root/constructor match pins that specification.
            // Anything else is a same-name conflict.
            let root_exact = env
                .get(&ind_decl.name)
                .is_some_and(|existing| *existing == Declaration::Inductive(ind_decl.clone()));
            let ctors_exact = ctor_decls.iter().all(|ctor| {
                env.get(&ctor.name)
                    .is_some_and(|existing| *existing == Declaration::Constructor(ctor.clone()))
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
                Err(conflict(&ind_decl.name))
            }
        }
    }
}

/// Register a whole primitive bundle into `env`, deduplicating
/// entries that are already present exactly. The bundle is selected
/// by name so `environment`
/// can keep primitive bundles structurally separate from specs.
fn register_primitive_bundle(env: &mut Environment, name: &str) -> Result<(), KernelError> {
    let Some(entries) = bundle(name) else {
        return Err(KernelError::BuilderFailure {
            message: format!(
                "unknown primitive bundle '{name}'; expected '{NAT_PRIMITIVE}', \
                 '{STRING_PRIMITIVE}', or '{INT_PRIMITIVE}'"
            ),
            target: Some(name.to_string()),
        });
    };
    for entry in entries {
        register_entry(env, entry)?;
    }
    Ok(())
}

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
                    "primitives must contain bundle-name strings such as \
                     NAT_PRIMITIVE, STRING_PRIMITIVE, or INT_PRIMITIVE",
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
    // Bundle specifications are public and re-exported from the
    // Python library modules. A specification carries no primitive
    // information: registering one through the ordinary declare path
    // creates a non-primitive declaration.
    m.add("NAT_SPEC", nat::NAT_SPEC.clone())?;
    m.add("NAT_ADD_SPEC", nat::NAT_ADD_SPEC.clone())?;
    m.add("NAT_SUB_SPEC", nat::NAT_SUB_SPEC.clone())?;
    m.add("NAT_MUL_SPEC", nat::NAT_MUL_SPEC.clone())?;
    m.add("NAT_MOD_SPEC", nat::NAT_MOD_SPEC.clone())?;
    m.add("NAT_DIV_SPEC", nat::NAT_DIV_SPEC.clone())?;
    m.add("NAT_LE_SPEC", nat::NAT_LE_SPEC.clone())?;
    m.add(
        "UNICODE_CODE_POINT_SPEC",
        string::UNICODE_CODE_POINT_SPEC.clone(),
    )?;
    m.add("STRING_SPEC", string::STRING_SPEC.clone())?;
    m.add("STRING_APPEND_SPEC", string::STRING_APPEND_SPEC.clone())?;
    m.add("STRING_LENGTH_SPEC", string::STRING_LENGTH_SPEC.clone())?;
    m.add("RESULT_SPEC", result::RESULT_SPEC.clone())?;
    m.add("PY_EXCEPTION_SPEC", py_exception::PY_EXCEPTION_SPEC.clone())?;
    m.add("INT_SPEC", int::INT_SPEC.clone())?;
    m.add("INT_ADD_SPEC", int::INT_ADD_SPEC.clone())?;
    m.add("INT_SUB_SPEC", int::INT_SUB_SPEC.clone())?;
    m.add("INT_MUL_SPEC", int::INT_MUL_SPEC.clone())?;
    m.add("INT_MOD_SPEC", int::INT_MOD_SPEC.clone())?;
    m.add("INT_DIV_SPEC", int::INT_DIV_SPEC.clone())?;
    m.add("INT_PY_DIV_SPEC", int::INT_PY_DIV_SPEC.clone())?;
    m.add("INT_PY_MOD_SPEC", int::INT_PY_MOD_SPEC.clone())?;
    Ok(())
}
