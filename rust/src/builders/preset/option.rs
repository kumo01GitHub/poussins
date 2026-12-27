//! `Option` preset specification.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::builders::expr::spec_expr::{app, const_at, fvar, level_u, pi, sort_u};

use crate::elaborator::spec::InductiveSpec;

pub(crate) static OPTION_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| {
    let option_a = || app(const_at("Option", level_u()), vec![fvar("A")]);
    InductiveSpec {
        name: "Option".to_string(),
        ty: pi(vec![("A", sort_u())], sort_u()),
        constructors: vec![
            (
                "Option.none".to_string(),
                pi(vec![("A", sort_u())], option_a()),
            ),
            (
                "Option.some".to_string(),
                pi(vec![("A", sort_u()), ("value", fvar("A"))], option_a()),
            ),
        ],
    }
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("OPTION_SPEC", OPTION_SPEC.clone())?;
    Ok(())
}
