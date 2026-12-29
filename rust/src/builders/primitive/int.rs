//! The Int primitive bundle.

use crate::builders::preset::{
    bool_, eq, exists, int, list, nat, prod, py_exception, py_int, result, string,
};

use crate::builders::environment::{BundleEntry, definition, inductive};

/// `Int` and its accelerated operations are primitive; there
/// are no Python-semantics operations on `Int`. The
/// Nat and String declarations they depend on enter with the same
/// primitive marks as in their own bundles: `Int` constructors carry
/// `Nat` magnitudes, and the zero-division error carries a `String`
/// literal message. `Result` and `PyException` accompany as ordinary
/// declarations, as does the software wrapper `PyInt`
/// (`PyInt.mk (value : Int)`) with its operations: software wraps
/// mathematics, so `PyInt` is its own declaration, not primitive,
/// peeling to the primitive `Int` operations underneath.
/// `PyInt.pow` is the exception: its negative-exponent side
/// returns a `PyFloat`, so it needs the `Float` declarations
/// and `Sum`, which sit above this bundle in the dependency
/// order (Int, then String, then Float). It is registered
/// where those dependencies meet -- the standard environment
/// adds `PY_INT_POW_SPEC` as an ordinary specification -- not
/// here, so naming this bundle does not silently make `Float`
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
        inductive(list::LIST_SPEC.clone(), false),
        inductive(string::UNICODE_CODE_POINT_SPEC.clone(), false),
        definition(string::STRING_SPEC.clone(), true),
        definition(string::STRING_APPEND_SPEC.clone(), true),
        definition(string::STRING_LENGTH_SPEC.clone(), true),
        inductive(prod::PROD_SPEC.clone(), false),
        inductive(result::RESULT_SPEC.clone(), false),
        inductive(py_exception::PY_EXCEPTION_SPEC.clone(), false),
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
        inductive(py_int::PY_INT_SPEC.clone(), false),
        definition(py_int::PY_INT_TO_INT_SPEC.clone(), false),
        definition(py_int::PY_INT_OF_INT_SPEC.clone(), false),
        definition(py_int::PY_INT_ADD_SPEC.clone(), false),
        definition(py_int::PY_INT_SUB_SPEC.clone(), false),
        definition(py_int::PY_INT_MUL_SPEC.clone(), false),
        definition(py_int::PY_INT_EQB_SPEC.clone(), false),
        definition(py_int::PY_INT_LEB_SPEC.clone(), false),
        definition(py_int::PY_INT_LTB_SPEC.clone(), false),
        definition(py_int::PY_INT_GEB_SPEC.clone(), false),
        definition(py_int::PY_INT_GTB_SPEC.clone(), false),
        definition(py_int::PY_INT_NEQB_SPEC.clone(), false),
        definition(py_int::PY_INT_GCD_SPEC.clone(), false),
        definition(py_int::PY_INT_LAND_SPEC.clone(), false),
        definition(py_int::PY_INT_LOR_SPEC.clone(), false),
        definition(py_int::PY_INT_XOR_SPEC.clone(), false),
        definition(py_int::PY_INT_NEG_SPEC.clone(), false),
        definition(py_int::PY_INT_ABS_SPEC.clone(), false),
        definition(py_int::PY_INT_DIV_SPEC.clone(), false),
        definition(py_int::PY_INT_MOD_SPEC.clone(), false),
        definition(py_int::PY_INT_DIVMOD_SPEC.clone(), false),
        definition(py_int::PY_INT_SHIFT_LEFT_SPEC.clone(), false),
        definition(py_int::PY_INT_SHIFT_RIGHT_SPEC.clone(), false),
    ]
}
