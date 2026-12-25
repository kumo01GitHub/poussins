//! `Exists` preset specification.

use std::sync::LazyLock;

use crate::builders::expr::spec_expr::{app, const_at, fvar, level_u, pi, sort_prop, sort_u};

use crate::elaborator::spec::InductiveSpec;

pub(crate) static EXISTS_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| {
    let predicate_ty = || pi(vec![("_", fvar("A"))], sort_prop());
    InductiveSpec {
        name: "Exists".to_string(),
        ty: pi(vec![("A", sort_u()), ("p", predicate_ty())], sort_prop()),
        constructors: vec![(
            "Exists.intro".to_string(),
            pi(
                vec![
                    ("A", sort_u()),
                    ("p", predicate_ty()),
                    ("w", fvar("A")),
                    ("h", app(fvar("p"), vec![fvar("w")])),
                ],
                app(const_at("Exists", level_u()), vec![fvar("A"), fvar("p")]),
            ),
        )],
    }
});
