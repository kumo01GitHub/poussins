//! The Int primitive bundle.

use crate::builders::preset::{bool_, eq, exists, int, list, nat, prod, string};

use crate::builders::environment::{BundleEntry, definition, inductive};

/// `Int` and its accelerated operations are primitive; there
/// are no Python-semantics operations on `Int`. The
/// Nat and String declarations they depend on enter with the same
/// primitive marks as in their own bundles: `Int` constructors carry
/// `Nat` magnitudes. The software wrapper `PyInt` is not part of
/// this bundle: its specifications are defined in the Python
/// library and enter the software environment as ordinary
/// declarations.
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
        inductive(list::LIST_SPEC.clone(), false),
        inductive(string::UNICODE_CODE_POINT_SPEC.clone(), false),
        definition(string::STRING_SPEC.clone(), true),
        definition(string::STRING_APPEND_SPEC.clone(), true),
        definition(string::STRING_LENGTH_SPEC.clone(), true),
        inductive(prod::PROD_SPEC.clone(), false),
        inductive(int::INT_SPEC.clone(), true),
        definition(int::INT_ADD_SPEC.clone(), true),
        definition(int::INT_SUB_SPEC.clone(), true),
        definition(int::INT_MUL_SPEC.clone(), true),
        definition(int::INT_MOD_SPEC.clone(), true),
        definition(int::INT_DIV_SPEC.clone(), true),
        definition(int::INT_POW_SPEC.clone(), true),
        definition(int::INT_EQB_SPEC.clone(), true),
        definition(int::INT_LEB_SPEC.clone(), true),
        definition(int::INT_LTB_SPEC.clone(), true),
        definition(int::INT_GEB_SPEC.clone(), true),
        definition(int::INT_GTB_SPEC.clone(), true),
        definition(int::INT_NEQB_SPEC.clone(), true),
        definition(int::INT_NEG_SPEC.clone(), true),
        definition(int::INT_ABS_SPEC.clone(), true),
        definition(int::INT_GCD_SPEC.clone(), true),
        definition(int::INT_LAND_SPEC.clone(), true),
        definition(int::INT_LOR_SPEC.clone(), true),
        definition(int::INT_XOR_SPEC.clone(), true),
        definition(int::INT_SHIFT_LEFT_SPEC.clone(), true),
        definition(int::INT_SHIFT_RIGHT_SPEC.clone(), true),
    ]
}
