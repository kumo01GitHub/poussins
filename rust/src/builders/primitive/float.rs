//! The Float primitive bundle.

use crate::builders::preset::{bool_, float, int, py_exception, py_float, py_int, result, sum};
use crate::builders::primitive::string;

use crate::builders::environment::{BundleEntry, definition, inductive};

/// `Float` (IEEE 754 binary64, all operations closed) and its
/// accelerated operations are primitive. The
/// bundle builds on the String bundle (which brings the Nat
/// bundle; the reference model computes with `Nat` arithmetic and
/// the zero-division error carries a `String` literal message)
/// and adds `Bool`, `Result`, and `PyException` as ordinary
/// declarations. The reference-model helper definitions accompany
/// as ordinary declarations, as does the software wrapper
/// `PyFloat` (`PyFloat.mk (value : Float)`) with its operations:
/// software wraps mathematics, so `PyFloat` is its own
/// declaration, not primitive, peeling to the primitive `Float`
/// operations underneath. `Sum` accompanies as an ordinary
/// declaration, and `PyInt.pow` needs `Sum`, `PyFloat`, and
/// `Float.reciprocalNat` on top of the `PyInt` the String
/// bundle already brought in. The Int/Float conversions
/// (`Float.ofInt` / `Int.ofFloat`, primitive, and the Python
/// readings `PyFloat.ofInt` / `PyInt.ofFloat`) also close
/// the bundle, since they need both the `Int` side this
/// bundle brings in and the `Float` side; this bundle is
/// where those dependencies are complete.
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
    entries.push(definition(float::FLOAT_EQB_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_LTB_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_LEB_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_GEB_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_GTB_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_NEQB_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_NEG_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_ABS_SPEC.clone(), true));
    // Remainder stages of the reference model, as ordinary
    // declarations.
    for spec in [
        &*float::FLOAT_REMAINDER_ALIGNED_SPEC,
        &*float::FLOAT_REMAINDER_FINITE_SPEC,
    ] {
        entries.push(definition(spec.clone(), false));
    }
    entries.push(definition(float::FLOAT_DIV_SPEC.clone(), true));
    // The canonical IEEE remainder and floor are primitive;
    // there is no canonical floor division, modulo, or
    // truncated remainder. The Python readings on `PyFloat`
    // are ordinary definitions composing these, with
    // acceleration firing through the unfolding.
    entries.push(definition(float::FLOAT_REMAINDER_SPEC.clone(), true));
    entries.push(definition(float::FLOAT_FLOOR_SPEC.clone(), true));
    // The exact reciprocal of a `Nat`, primitive for the
    // reason its specification states: unfolding the rounding
    // stage on a literal denominator recurses past the kernel
    // WHNF depth limit in the subnormal range.
    entries.push(definition(float::FLOAT_RECIPROCAL_NAT_SPEC.clone(), true));
    entries.push(inductive(py_float::PY_FLOAT_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_TO_FLOAT_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_OF_FLOAT_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_ADD_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_SUB_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_MUL_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_EQB_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_LEB_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_LTB_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_GEB_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_GTB_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_NEQB_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_NEG_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_ABS_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_DIV_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_FLOOR_DIV_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_MOD_SPEC.clone(), false));
    entries.push(definition(py_float::PY_FLOAT_DIVMOD_SPEC.clone(), false));
    entries.push(inductive(sum::SUM_SPEC.clone(), false));
    entries.push(definition(py_int::PY_INT_POW_SPEC.clone(), false));
    // The Int/Float conversions close the bundle: they need
    // both sides, and this bundle already brings the Int
    // bundle in through the String bundle. The canonical
    // conversions are primitive; the Python readings on
    // `PyFloat` / `PyInt` are ordinary definitions composing
    // them, with acceleration firing through the unfolding.
    entries.push(definition(float::FLOAT_OF_INT_SPEC.clone(), true));
    entries.push(definition(int::INT_OF_FLOAT_SPEC.clone(), true));
    entries.push(definition(py_float::PY_FLOAT_OF_INT_SPEC.clone(), false));
    entries.push(definition(py_int::PY_INT_OF_FLOAT_SPEC.clone(), false));
    entries
}
