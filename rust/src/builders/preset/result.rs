//! `Result` preset specification.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::builders::expr::spec_expr::{
    app, const_at, fvar, level_uv, pi, sort_u, sort_v, univ_max_u_v,
};
use crate::elaborator::spec::InductiveSpec;

pub(crate) static RESULT_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| {
    let result_a_e = || app(const_at("Result", level_uv()), vec![fvar("A"), fvar("E")]);
    InductiveSpec {
        name: "Result".to_string(),
        ty: pi(
            vec![("A", sort_u()), ("E", sort_v())],
            Expr::sort(univ_max_u_v()),
        ),
        constructors: vec![
            (
                "Result.ok".to_string(),
                pi(
                    vec![("A", sort_u()), ("E", sort_v()), ("value", fvar("A"))],
                    result_a_e(),
                ),
            ),
            (
                "Result.error".to_string(),
                pi(
                    vec![("A", sort_u()), ("E", sort_v()), ("error", fvar("E"))],
                    result_a_e(),
                ),
            ),
        ],
    }
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("RESULT_SPEC", RESULT_SPEC.clone())?;
    Ok(())
}
