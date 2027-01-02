//! `Option` preset specification.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::ast::univ_level::UnivLevel;

use crate::builders::expr::spec_expr::{app, const_at, fvar, pi};

use crate::elaborator::spec::InductiveSpec;

pub(crate) static OPTION_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| {
    let option_a = || {
        app(
            const_at("Option", vec![UnivLevel::param("u")]),
            vec![fvar("A")],
        )
    };
    InductiveSpec {
        name: "Option".to_string(),
        ty: pi(
            vec![("A", Expr::sort(UnivLevel::param("u")))],
            Expr::sort(UnivLevel::param("u")),
        ),
        constructors: vec![
            (
                "Option.none".to_string(),
                pi(vec![("A", Expr::sort(UnivLevel::param("u")))], option_a()),
            ),
            (
                "Option.some".to_string(),
                pi(
                    vec![
                        ("A", Expr::sort(UnivLevel::param("u"))),
                        ("value", fvar("A")),
                    ],
                    option_a(),
                ),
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
