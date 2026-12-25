//! Primitive bundle definitions and registration.
//!
//! A primitive bundle is the only route that marks declarations
//! primitive (`is_prim`). Python chooses bundles by name through the
//! separate `primitives` argument of `environment`, never by mixing
//! them into the specification list. Each bundle's contents, and
//! which entries are primitive, are defined in the per-type module
//! (`nat`, `string`, `int`); the specifications themselves live in
//! `builders::preset` and carry no primitive information.
//! Overlapping entries between bundles are identical, so enabling
//! several bundles deduplicates them; a conflicting same-name
//! declaration is an error, never a silent overwrite or upgrade.

mod int;
mod nat;
mod string;

use pyo3::prelude::*;

use crate::elaborator::declaration::{
    elaborate_definition_with_prim, elaborate_inductive_with_prim, register_inductive_with_aux,
};
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};
use crate::environment::declaration::Declaration;
use crate::environment::environment::Environment;
use crate::error::KernelError;
use crate::kernel::declaration::register_definition;

use super::preset::{
    int as int_preset, nat as nat_preset, py_exception, result, string as string_preset,
};

/// Bundle name for the primitive `Nat` declarations.
pub(crate) const NAT_PRIMITIVE: &str = "nat";

/// Bundle name for the primitive `String` declarations.
pub(crate) const STRING_PRIMITIVE: &str = "string";

/// Bundle name for the primitive `Int` declarations.
pub(crate) const INT_PRIMITIVE: &str = "int";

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
/// by name so `environment` can keep primitive bundles structurally
/// separate from specs.
pub(crate) fn register_primitive_bundle(
    env: &mut Environment,
    name: &str,
) -> Result<(), KernelError> {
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

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("NAT_PRIMITIVE", NAT_PRIMITIVE)?;
    m.add("STRING_PRIMITIVE", STRING_PRIMITIVE)?;
    m.add("INT_PRIMITIVE", INT_PRIMITIVE)?;
    // Bundle specifications are public and re-exported from the
    // Python library modules. A specification carries no primitive
    // information: registering one through the ordinary declare path
    // creates a non-primitive declaration.
    m.add("NAT_SPEC", nat_preset::NAT_SPEC.clone())?;
    m.add("NAT_ADD_SPEC", nat_preset::NAT_ADD_SPEC.clone())?;
    m.add("NAT_SUB_SPEC", nat_preset::NAT_SUB_SPEC.clone())?;
    m.add("NAT_MUL_SPEC", nat_preset::NAT_MUL_SPEC.clone())?;
    m.add("NAT_MOD_SPEC", nat_preset::NAT_MOD_SPEC.clone())?;
    m.add("NAT_DIV_SPEC", nat_preset::NAT_DIV_SPEC.clone())?;
    m.add("NAT_LE_SPEC", nat_preset::NAT_LE_SPEC.clone())?;
    m.add(
        "UNICODE_CODE_POINT_SPEC",
        string_preset::UNICODE_CODE_POINT_SPEC.clone(),
    )?;
    m.add("STRING_SPEC", string_preset::STRING_SPEC.clone())?;
    m.add(
        "STRING_APPEND_SPEC",
        string_preset::STRING_APPEND_SPEC.clone(),
    )?;
    m.add(
        "STRING_LENGTH_SPEC",
        string_preset::STRING_LENGTH_SPEC.clone(),
    )?;
    m.add("RESULT_SPEC", result::RESULT_SPEC.clone())?;
    m.add("PY_EXCEPTION_SPEC", py_exception::PY_EXCEPTION_SPEC.clone())?;
    m.add("INT_SPEC", int_preset::INT_SPEC.clone())?;
    m.add("INT_ADD_SPEC", int_preset::INT_ADD_SPEC.clone())?;
    m.add("INT_SUB_SPEC", int_preset::INT_SUB_SPEC.clone())?;
    m.add("INT_MUL_SPEC", int_preset::INT_MUL_SPEC.clone())?;
    m.add("INT_MOD_SPEC", int_preset::INT_MOD_SPEC.clone())?;
    m.add("INT_DIV_SPEC", int_preset::INT_DIV_SPEC.clone())?;
    m.add("INT_PY_DIV_SPEC", int_preset::INT_PY_DIV_SPEC.clone())?;
    m.add("INT_PY_MOD_SPEC", int_preset::INT_PY_MOD_SPEC.clone())?;
    Ok(())
}
