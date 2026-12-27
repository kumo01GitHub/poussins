//! `Prod` preset specification.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::builders::expr::spec_expr::{
    app, const_at, fvar, level_uv, pi, sort_u, sort_v, univ_max_u_v,
};
use crate::elaborator::spec::InductiveSpec;

pub(crate) static PROD_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| {
    let prod_a_b = || app(const_at("Prod", level_uv()), vec![fvar("A"), fvar("B")]);
    InductiveSpec {
        name: "Prod".to_string(),
        ty: pi(
            vec![("A", sort_u()), ("B", sort_v())],
            Expr::sort(univ_max_u_v()),
        ),
        constructors: vec![(
            "Prod.mk".to_string(),
            pi(
                vec![
                    ("A", sort_u()),
                    ("B", sort_v()),
                    ("fst", fvar("A")),
                    ("snd", fvar("B")),
                ],
                prod_a_b(),
            ),
        )],
    }
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("PROD_SPEC", PROD_SPEC.clone())?;
    Ok(())
}
