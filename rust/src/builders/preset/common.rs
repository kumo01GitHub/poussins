//! Accompanying declarations shared by the Nat and String bundles.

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
