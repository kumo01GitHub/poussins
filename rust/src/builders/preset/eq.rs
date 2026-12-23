//! `Eq` preset specification.

use std::sync::LazyLock;

use crate::builders::expr::spec_expr::{app, const_at, fvar, level_u, pi, sort_prop, sort_u};

use crate::elaborator::spec::InductiveSpec;

pub(crate) static EQ_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "Eq".to_string(),
    ty: pi(
        vec![("A", sort_u()), ("x", fvar("A")), ("y", fvar("A"))],
        sort_prop(),
    ),
    constructors: vec![(
        "Eq.refl".to_string(),
        pi(
            vec![("A", sort_u()), ("x", fvar("A"))],
            app(
                const_at("Eq", level_u()),
                vec![fvar("A"), fvar("x"), fvar("x")],
            ),
        ),
    )],
});
