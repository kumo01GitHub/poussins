//! Primitive bundle definitions and registration.
//!
//! A primitive bundle is the only route that marks declarations
//! primitive (`is_prim`). Python chooses bundles by name through the
//! separate `primitives` argument of `environment`, never by mixing
//! them into the specification list; the bundle contents, and which
//! entries are primitive, are decided here. Overlapping entries
//! between bundles are identical, so enabling both deduplicates
//! them; a conflicting same-name declaration (for example a
//! user-registered non-primitive `Nat`)
//! is an error, never a silent overwrite or upgrade.

use pyo3::prelude::*;

use crate::elaborator::declaration::{
    elaborate_definition_with_prim, elaborate_inductive_with_prim, register_inductive_with_aux,
};
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};
use crate::environment::declaration::Declaration;
use crate::environment::environment::Environment;
use crate::error::KernelError;
use crate::kernel::declaration::register_definition;

use super::preset::{common, nat, string};

/// Bundle name for the primitive `Nat` declarations.
pub const NAT_PRIMITIVE: &str = "nat";

/// Bundle name for the primitive `String` declarations.
pub const STRING_PRIMITIVE: &str = "string";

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
        inductive(common::eq_spec(), false),
        inductive(common::exists_spec(), false),
        inductive(nat::nat_spec(), true),
        definition(nat::nat_add_spec(), true),
        definition(nat::nat_sub_spec(), true),
        definition(nat::nat_mul_spec(), true),
        definition(nat::nat_mod_spec(), true),
        definition(nat::nat_div_spec(), true),
        definition(nat::nat_le_spec(), false),
    ]
}

/// The String bundle: `String` and its accelerated operations are
/// primitive. `Nat` / `Nat.add` are primitive here too because
/// code-point bound proofs are primitive `Nat` values checked by
/// `Nat.add` acceleration; `List` and `UnicodeCodePoint` accompany
/// as ordinary declarations.
fn string_bundle() -> Vec<BundleEntry> {
    vec![
        inductive(common::eq_spec(), false),
        inductive(common::exists_spec(), false),
        inductive(nat::nat_spec(), true),
        definition(nat::nat_add_spec(), true),
        definition(nat::nat_le_spec(), false),
        inductive(common::list_spec(), false),
        inductive(string::unicode_code_point_spec(), false),
        definition(string::string_spec(), true),
        definition(string::string_append_spec(), true),
        definition(string::string_length_spec(), true),
    ]
}

fn bundle(name: &str) -> Option<Vec<BundleEntry>> {
    match name {
        NAT_PRIMITIVE => Some(nat_bundle()),
        STRING_PRIMITIVE => Some(string_bundle()),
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
/// entries that are already present exactly. Atomic: on error `env`
/// is unchanged. The bundle is selected by name so `environment`
/// can keep primitive bundles structurally separate from specs.
pub(crate) fn register_primitive_bundle(
    env: &mut Environment,
    name: &str,
) -> Result<(), KernelError> {
    let Some(entries) = bundle(name) else {
        return Err(KernelError::BuilderFailure {
            message: format!(
                "unknown primitive bundle '{name}'; expected '{NAT_PRIMITIVE}' or \
                 '{STRING_PRIMITIVE}'"
            ),
            target: Some(name.to_string()),
        });
    };
    let snapshot = env.clone();
    for entry in entries {
        if let Err(error) = register_entry(env, entry) {
            *env = snapshot;
            return Err(error);
        }
    }
    Ok(())
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("NAT_PRIMITIVE", NAT_PRIMITIVE)?;
    m.add("STRING_PRIMITIVE", STRING_PRIMITIVE)?;
    // Bundle specifications are public and re-exported from the
    // Python library modules. A specification carries no primitive
    // information: registering one through the ordinary declare path
    // creates a non-primitive declaration. Only this builder, when
    // registering a named bundle, asks the elaborator to mark the
    // root type and accelerated operations primitive.
    m.add("NAT_SPEC", nat::nat_spec())?;
    m.add("NAT_ADD_SPEC", nat::nat_add_spec())?;
    m.add("NAT_SUB_SPEC", nat::nat_sub_spec())?;
    m.add("NAT_MUL_SPEC", nat::nat_mul_spec())?;
    m.add("NAT_MOD_SPEC", nat::nat_mod_spec())?;
    m.add("NAT_DIV_SPEC", nat::nat_div_spec())?;
    m.add("NAT_LE_SPEC", nat::nat_le_spec())?;
    m.add("UNICODE_CODE_POINT_SPEC", string::unicode_code_point_spec())?;
    m.add("STRING_SPEC", string::string_spec())?;
    m.add("STRING_APPEND_SPEC", string::string_append_spec())?;
    m.add("STRING_LENGTH_SPEC", string::string_length_spec())?;
    Ok(())
}
