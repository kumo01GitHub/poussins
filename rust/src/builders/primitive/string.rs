//! The String primitive bundle.

use crate::builders::preset::option;

use super::int;
use crate::builders::environment::{BundleEntry, inductive};

/// The String bundle builds on the Int bundle: `String` and its
/// accelerated operations are primitive. `Option` accompanies
/// as an ordinary declaration. The software wrapper `PyString`
/// is not part of this bundle: its specifications are defined
/// in the Python library and enter the software environment as
/// ordinary declarations.
pub(in crate::builders) fn bundle() -> Vec<BundleEntry> {
    let mut entries = int::bundle();
    entries.extend([inductive(option::OPTION_SPEC.clone(), false)]);
    entries
}
