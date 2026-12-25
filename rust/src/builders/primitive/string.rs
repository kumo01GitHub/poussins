//! The String primitive bundle.

use crate::builders::preset::{list, string};

use super::nat;
use crate::builders::environment::{BundleEntry, definition, inductive};

/// The String bundle depends on the Nat bundle: naming String also
/// brings the whole Nat bundle in as primitive (code-point bound
/// proofs are `Nat` literals checked by `Nat.add` acceleration, and
/// `String.length` returns a `Nat`). `String` and its accelerated
/// operations are primitive; `List` and `UnicodeCodePoint`
/// accompany as ordinary declarations.
pub(in crate::builders) fn bundle() -> Vec<BundleEntry> {
    let mut entries = nat::bundle();
    entries.extend([
        inductive(list::LIST_SPEC.clone(), false),
        inductive(string::UNICODE_CODE_POINT_SPEC.clone(), false),
        definition(string::STRING_SPEC.clone(), true),
        definition(string::STRING_APPEND_SPEC.clone(), true),
        definition(string::STRING_LENGTH_SPEC.clone(), true),
    ]);
    entries
}
