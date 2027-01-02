//! `Exists` preset specification.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::ast::univ_level::UnivLevel;

use crate::builders::expr::spec_expr::{app, const_at, fvar, pi, sort_prop};

use crate::elaborator::spec::InductiveSpec;

pub(crate) static EXISTS_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| {
    let predicate_ty = || pi(vec![("_", fvar("A"))], sort_prop());
    InductiveSpec {
        name: "Exists".to_string(),
        ty: pi(
            vec![
                ("A", Expr::sort(UnivLevel::param("u"))),
                ("p", predicate_ty()),
            ],
            sort_prop(),
        ),
        constructors: vec![(
            "Exists.intro".to_string(),
            pi(
                vec![
                    ("A", Expr::sort(UnivLevel::param("u"))),
                    ("p", predicate_ty()),
                    ("w", fvar("A")),
                    ("h", app(fvar("p"), vec![fvar("w")])),
                ],
                app(
                    const_at("Exists", vec![UnivLevel::param("u")]),
                    vec![fvar("A"), fvar("p")],
                ),
            ),
        )],
    }
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("EXISTS_SPEC", EXISTS_SPEC.clone())?;
    Ok(())
}
