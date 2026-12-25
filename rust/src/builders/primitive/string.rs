//! The String primitive bundle.

use crate::builders::preset::{eq, exists, list, nat, string};

use crate::builders::environment::{BundleEntry, definition, inductive};

/// `String` and its accelerated operations are primitive. `Nat` /
/// `Nat.add` are primitive here too because code-point bound proofs
/// are `Nat` literals checked by `Nat.add` acceleration; `List` and
/// `UnicodeCodePoint` accompany as ordinary declarations.
pub(in crate::builders) fn bundle() -> Vec<BundleEntry> {
    vec![
        inductive(eq::EQ_SPEC.clone(), false),
        inductive(exists::EXISTS_SPEC.clone(), false),
        inductive(nat::NAT_SPEC.clone(), true),
        definition(nat::NAT_ADD_SPEC.clone(), true),
        definition(nat::NAT_LE_SPEC.clone(), false),
        inductive(list::LIST_SPEC.clone(), false),
        inductive(string::UNICODE_CODE_POINT_SPEC.clone(), false),
        definition(string::STRING_SPEC.clone(), true),
        definition(string::STRING_APPEND_SPEC.clone(), true),
        definition(string::STRING_LENGTH_SPEC.clone(), true),
    ]
}
