//! `Eq` preset specifications: the inductive type and the derived
//! `Eq.symm` / `Eq.trans` definitions, which accompany `Eq`
//! wherever a bundle brings it in.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::ast::univ_level::UnivLevel;
use crate::builders::expr::spec_expr::{app, const_at, fvar, lam, pi, sort_prop};
use crate::elaborator::declaration::ind_rec_name;
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

use super::helper::def_spec;

pub(crate) static EQ_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "Eq".to_string(),
    ty: pi(
        vec![
            ("A", Expr::sort(UnivLevel::param("u"))),
            ("x", fvar("A")),
            ("y", fvar("A")),
        ],
        sort_prop(),
    ),
    constructors: vec![(
        "Eq.refl".to_string(),
        pi(
            vec![("A", Expr::sort(UnivLevel::param("u"))), ("x", fvar("A"))],
            app(
                const_at("Eq", vec![UnivLevel::param("u")]),
                vec![fvar("A"), fvar("x"), fvar("x")],
            ),
        ),
    )],
});

/// `Eq A x y` at universe level `u`.
fn eq_ty(x: &str, y: &str) -> Expr {
    app(
        const_at("Eq", vec![UnivLevel::param("u")]),
        vec![fvar("A"), fvar(x), fvar(y)],
    )
}

pub(crate) static EQ_SYMM_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Eq.symm",
        pi(
            vec![
                ("A", Expr::sort(UnivLevel::param("u"))),
                ("x", fvar("A")),
                ("y", fvar("A")),
                ("h", eq_ty("x", "y")),
            ],
            eq_ty("y", "x"),
        ),
        lam(
            vec![
                ("A", Expr::sort(UnivLevel::param("u"))),
                ("x", fvar("A")),
                ("y", fvar("A")),
                ("h", eq_ty("x", "y")),
            ],
            app(
                const_at(&ind_rec_name("Eq"), vec![UnivLevel::param("u")]),
                vec![
                    fvar("A"),
                    fvar("x"),
                    lam(
                        vec![("z", fvar("A")), ("_", eq_ty("x", "z"))],
                        eq_ty("z", "x"),
                    ),
                    app(
                        const_at("Eq.refl", vec![UnivLevel::param("u")]),
                        vec![fvar("A"), fvar("x")],
                    ),
                    fvar("y"),
                    fvar("h"),
                ],
            ),
        ),
    )
});

pub(crate) static EQ_TRANS_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Eq.trans",
        pi(
            vec![
                ("A", Expr::sort(UnivLevel::param("u"))),
                ("x", fvar("A")),
                ("y", fvar("A")),
                ("z", fvar("A")),
                ("h1", eq_ty("x", "y")),
                ("h2", eq_ty("y", "z")),
            ],
            eq_ty("x", "z"),
        ),
        lam(
            vec![
                ("A", Expr::sort(UnivLevel::param("u"))),
                ("x", fvar("A")),
                ("y", fvar("A")),
                ("z", fvar("A")),
                ("h1", eq_ty("x", "y")),
                ("h2", eq_ty("y", "z")),
            ],
            app(
                const_at(&ind_rec_name("Eq"), vec![UnivLevel::param("u")]),
                vec![
                    fvar("A"),
                    fvar("y"),
                    lam(
                        vec![("z'", fvar("A")), ("_", eq_ty("y", "z'"))],
                        eq_ty("x", "z'"),
                    ),
                    fvar("h1"),
                    fvar("z"),
                    fvar("h2"),
                ],
            ),
        ),
    )
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("EQ_SPEC", EQ_SPEC.clone())?;
    m.add("EQ_SYMM_SPEC", EQ_SYMM_SPEC.clone())?;
    m.add("EQ_TRANS_SPEC", EQ_TRANS_SPEC.clone())?;
    Ok(())
}
