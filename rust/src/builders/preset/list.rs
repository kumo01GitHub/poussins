//! `List` preset specification.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::builders::expr::spec_expr::{app, const_at, fvar, level_u, pi, sort_u};

use crate::elaborator::spec::InductiveSpec;

pub(crate) static LIST_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| {
    let list_a = || app(const_at("List", level_u()), vec![fvar("A")]);
    InductiveSpec {
        name: "List".to_string(),
        ty: pi(vec![("A", sort_u())], sort_u()),
        constructors: vec![
            ("List.nil".to_string(), pi(vec![("A", sort_u())], list_a())),
            (
                "List.cons".to_string(),
                pi(
                    vec![("A", sort_u()), ("head", fvar("A")), ("tail", list_a())],
                    list_a(),
                ),
            ),
        ],
    }
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("LIST_SPEC", LIST_SPEC.clone())?;
    Ok(())
}
