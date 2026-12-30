//! `PyException` preset specification.
//!
//! The constructors name the exact exception class. Inheritance is
//! not part of the inductive: whether a handler for a superclass
//! catches a value is a separate definition over these constructors.
//! Only the exceptions needed by the current Python-semantics
//! operations are defined initially.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::builders::expr::spec_expr::{const_, pi, sort_type, string_ty};
use crate::elaborator::spec::InductiveSpec;

pub(crate) static PY_EXCEPTION_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "PyException".to_string(),
    ty: sort_type(),
    constructors: vec![
        (
            "PyException.zeroDivisionError".to_string(),
            pi(vec![("message", string_ty())], const_("PyException")),
        ),
        (
            "PyException.valueError".to_string(),
            pi(vec![("message", string_ty())], const_("PyException")),
        ),
        (
            "PyException.indexError".to_string(),
            pi(vec![("message", string_ty())], const_("PyException")),
        ),
        (
            "PyException.overflowError".to_string(),
            pi(vec![("message", string_ty())], const_("PyException")),
        ),
    ],
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("PY_EXCEPTION_SPEC", PY_EXCEPTION_SPEC.clone())?;
    Ok(())
}
