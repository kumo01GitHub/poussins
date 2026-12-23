//! Accompanying declarations shared by the Nat and String bundles.

use crate::ast::univ_level::UnivLevel;
use crate::elaborator::spec::InductiveSpec;

use super::{app, const_, const_at, fvar, pi, sort_prop};

fn sort_u() -> crate::ast::expr::Expr {
    crate::ast::expr::Expr::sort(UnivLevel::param("u"))
}

fn level_u() -> Vec<UnivLevel> {
    vec![UnivLevel::param("u")]
}

pub(crate) fn eq_spec() -> InductiveSpec {
    InductiveSpec {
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
    }
}

pub(crate) fn exists_spec() -> InductiveSpec {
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
}

pub(crate) fn list_spec() -> InductiveSpec {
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
}

pub(crate) fn nat_ty() -> crate::ast::expr::Expr {
    const_("Nat")
}
