//! The Int primitive bundle.

use crate::builders::preset::{eq, exists, int, list, nat, py_exception, result, string};

use crate::builders::environment::{BundleEntry, definition, inductive};

/// `Int` and its accelerated operations (including the
/// Python-semantics `Int.pyDiv` / `Int.pyMod`) are primitive. The
/// Nat and String declarations they depend on enter with the same
/// primitive marks as in their own bundles: `Int` constructors carry
/// `Nat` magnitudes, and the zero-division error carries a `String`
/// literal message. `Result` and `PyException` accompany as ordinary
/// declarations. This bundle is not part of the standard
/// environment; it is enabled only by naming it.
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
