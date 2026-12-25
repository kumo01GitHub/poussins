//! The Nat primitive bundle.

use crate::builders::preset::{eq, exists, nat};

use crate::builders::environment::{BundleEntry, definition, inductive};

/// `Nat` and its accelerated operations are primitive; `Eq`,
/// `Exists`, and `Nat.le` accompany them as ordinary declarations.
pub(in crate::builders) fn bundle() -> Vec<BundleEntry> {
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
