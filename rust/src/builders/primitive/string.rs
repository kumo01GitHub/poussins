//! The String primitive bundle.

use crate::builders::preset::{option, py_string};

use super::int;
use crate::builders::environment::{BundleEntry, definition, inductive};

/// The String bundle builds on the Int bundle: `String` and its
/// accelerated operations are primitive, and the software wrapper
/// `PyString` (`PyString.mk (value : String)`) accompanies as
/// ordinary declarations. The wrapper's Python-specific
/// operations take `PyInt` indices and counts, so naming String
/// also brings the Int bundle in (which brings the Nat bundle;
/// code-point bound proofs are `Nat` literals checked by
/// `Nat.add` acceleration, and `String.length` returns a `Nat`).
/// `Option` accompanies for the slice bounds. Software wraps the
/// base type, so `PyString` is its own declaration, not
/// primitive, peeling to the primitive `String` operations
/// underneath.
pub(in crate::builders) fn bundle() -> Vec<BundleEntry> {
    let mut entries = int::bundle();
    entries.extend([
        inductive(option::OPTION_SPEC.clone(), false),
        inductive(py_string::PY_STRING_SPEC.clone(), false),
        definition(py_string::PY_STRING_NTH_AUX_SPEC.clone(), false),
        definition(py_string::PY_STRING_DROP_AUX_SPEC.clone(), false),
        definition(py_string::PY_STRING_REVERSE_AUX_SPEC.clone(), false),
        definition(py_string::PY_STRING_STRIDED_AUX_SPEC.clone(), false),
        definition(py_string::PY_STRING_REPEAT_AUX_SPEC.clone(), false),
        definition(py_string::PY_STRING_NAT_OF_INT_AUX_SPEC.clone(), false),
        definition(py_string::PY_STRING_CLAMP_INT_AUX_SPEC.clone(), false),
        definition(py_string::PY_STRING_TO_STRING_SPEC.clone(), false),
        definition(py_string::PY_STRING_OF_STRING_SPEC.clone(), false),
        definition(py_string::PY_STRING_APPEND_SPEC.clone(), false),
        definition(py_string::PY_STRING_LENGTH_SPEC.clone(), false),
        definition(py_string::PY_STRING_GET_ITEM_SPEC.clone(), false),
        definition(py_string::PY_STRING_SLICE_SPEC.clone(), false),
        definition(py_string::PY_STRING_REPEAT_SPEC.clone(), false),
    ]);
    entries
}
