//! The Float primitive bundle.

use crate::builders::preset::{bool_, float, py_exception, result};
use crate::builders::primitive::string;

use crate::builders::environment::{BundleEntry, definition, inductive};

/// `Float` and its accelerated operations are primitive. The
/// bundle builds on the String bundle (which brings the Nat
/// bundle; the reference model computes with `Nat` arithmetic and
/// the zero-division error carries a `String` literal message)
/// and adds `Bool`, `Result`, and `PyException` as ordinary
/// declarations. The reference-model helper definitions accompany
/// as ordinary declarations. This bundle is not part of the
/// standard environment; it is enabled only by naming it.
pub(in crate::builders) fn bundle() -> Vec<BundleEntry> {
    let mut entries = string::bundle();
    entries.push(inductive(bool_::BOOL_SPEC.clone(), false));
    entries.push(inductive(result::RESULT_SPEC.clone(), false));
    entries.push(inductive(py_exception::PY_EXCEPTION_SPEC.clone(), false));
    entries.push(inductive(float::FLOAT_SPEC.clone(), true));
    for spec in [
        &*float::FLOAT_NAT_LEB_SPEC,
        &*float::FLOAT_NAT_EQB_SPEC,
        &*float::FLOAT_NAT_LTB_SPEC,
        &*float::FLOAT_NAT_MIN_SPEC,
        &*float::FLOAT_NAT_MAX_SPEC,
        &*float::FLOAT_POW2_SPEC,
        &*float::FLOAT_BIT_LENGTH_FUEL_SPEC,
        &*float::FLOAT_BIT_LENGTH_SPEC,
        &*float::FLOAT_PACK_ROUNDED_SPEC,
        &*float::FLOAT_ROUND_QUOTIENT_SPEC,
        &*float::FLOAT_ROUND_SCALED_SPEC,
        &*float::FLOAT_ROUND_WITH_ULP_SPEC,
        &*float::FLOAT_ROUND_WITH_EXPONENT_SPEC,
        &*float::FLOAT_ROUND_WITH_BIT_LENGTHS_SPEC,
        &*float::FLOAT_ROUND_RATIONAL_SPEC,
        &*float::FLOAT_ADD_ALIGNED_SPEC,
        &*float::FLOAT_ADD_FINITE_SPEC,
    ] {
        entries.push(definition(spec.clone(), false));
    }
    entries.push(definition(float::FLOAT_ADD_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_SUB_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_MUL_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_DIV_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_EQB_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_LTB_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_LEB_SPEC.clone(), true));
    entries
}
