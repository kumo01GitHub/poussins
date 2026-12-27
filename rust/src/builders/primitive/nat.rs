//! The Nat primitive bundle.

use crate::builders::preset::{bool_, eq, exists, nat};

use crate::builders::environment::{BundleEntry, definition, inductive};

/// `Nat` and its accelerated operations are primitive; `Eq`,
/// `Exists`, `Bool` with its operations, and `Nat.le` accompany
/// them as ordinary declarations. `Bool` accompanies because
/// the comparison operations return it; its operations are not
/// primitive.
pub(in crate::builders) fn bundle() -> Vec<BundleEntry> {
    vec![
        inductive(eq::EQ_SPEC.clone(), false),
        definition(eq::EQ_SYMM_SPEC.clone(), false),
        definition(eq::EQ_TRANS_SPEC.clone(), false),
        inductive(exists::EXISTS_SPEC.clone(), false),
        inductive(nat::NAT_SPEC.clone(), true),
        definition(nat::NAT_ADD_SPEC.clone(), true),
        definition(nat::NAT_SUB_SPEC.clone(), true),
        definition(nat::NAT_MUL_SPEC.clone(), true),
        definition(nat::NAT_MOD_SPEC.clone(), true),
        definition(nat::NAT_DIV_SPEC.clone(), true),
        definition(nat::NAT_POW_SPEC.clone(), true),
        inductive(bool_::BOOL_SPEC.clone(), false),
        definition(bool_::BOOL_AND_SPEC.clone(), false),
        definition(bool_::BOOL_OR_SPEC.clone(), false),
        definition(bool_::BOOL_NOT_SPEC.clone(), false),
        definition(bool_::BOOL_XOR_SPEC.clone(), false),
        definition(nat::NAT_LEB_SPEC.clone(), true),
        definition(nat::NAT_EQB_SPEC.clone(), true),
        definition(nat::NAT_LTB_SPEC.clone(), true),
        definition(nat::NAT_GEB_SPEC.clone(), true),
        definition(nat::NAT_GTB_SPEC.clone(), true),
        definition(nat::NAT_NEQB_SPEC.clone(), true),
        definition(nat::NAT_PRED_SPEC.clone(), true),
        definition(nat::NAT_GCD_SPEC.clone(), true),
        definition(nat::NAT_LAND_SPEC.clone(), true),
        definition(nat::NAT_LOR_SPEC.clone(), true),
        definition(nat::NAT_XOR_SPEC.clone(), true),
        definition(nat::NAT_SHIFT_LEFT_SPEC.clone(), true),
        definition(nat::NAT_SHIFT_RIGHT_SPEC.clone(), true),
        definition(nat::NAT_LE_SPEC.clone(), false),
    ]
}
