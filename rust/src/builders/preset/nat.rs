//! `Nat` bundle specifications.
//!
//! The definitions are the specification for the accelerated
//! operations in `kernel::primitive::nat`; in particular the
//! definitions give `Nat.mod n 0 = 0` and `Nat.div n 0 = n`.

use crate::ast::expr::Expr;
use crate::elaborator::declaration::{cases_on_name, rec_name};
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

use super::common::nat_ty;
use super::{app, const_, const_at, fvar, lam, pi, sort_prop, sort_type, type_level};

fn binary_ty() -> Expr {
    pi(vec![("n", nat_ty()), ("m", nat_ty())], nat_ty())
}

fn motive() -> Expr {
    lam(vec![("_", nat_ty())], nat_ty())
}

fn nat_rec(zero_case: Expr, succ_case: Expr, major: Expr) -> Expr {
    app(
        const_at(&rec_name("Nat"), vec![type_level()]),
        vec![motive(), zero_case, succ_case, major],
    )
}

fn succ(expr: Expr) -> Expr {
    app(const_("Nat.succ"), vec![expr])
}

pub(crate) fn nat_spec() -> InductiveSpec {
    InductiveSpec {
        name: "Nat".to_string(),
        ty: sort_type(),
        constructors: vec![
            ("Nat.zero".to_string(), nat_ty()),
            ("Nat.succ".to_string(), pi(vec![("n", nat_ty())], nat_ty())),
        ],
    }
}

pub(crate) fn nat_add_spec() -> DefinitionSpec {
    DefinitionSpec {
        name: "Nat.add".to_string(),
        ty: binary_ty(),
        value: lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_rec(
                fvar("m"),
                lam(vec![("n", nat_ty()), ("ih", nat_ty())], succ(fvar("ih"))),
                fvar("n"),
            ),
        ),
        is_opaque: false,
    }
}

pub(crate) fn nat_sub_spec() -> DefinitionSpec {
    DefinitionSpec {
        name: "Nat.sub".to_string(),
        ty: binary_ty(),
        value: lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_rec(
                fvar("n"),
                lam(
                    vec![("m", nat_ty()), ("ih", nat_ty())],
                    nat_rec(
                        const_("Nat.zero"),
                        lam(vec![("k", nat_ty()), ("_", nat_ty())], fvar("k")),
                        fvar("ih"),
                    ),
                ),
                fvar("m"),
            ),
        ),
        is_opaque: false,
    }
}

pub(crate) fn nat_mul_spec() -> DefinitionSpec {
    DefinitionSpec {
        name: "Nat.mul".to_string(),
        ty: binary_ty(),
        value: lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_rec(
                const_("Nat.zero"),
                lam(
                    vec![("n", nat_ty()), ("ih", nat_ty())],
                    app(const_("Nat.add"), vec![fvar("ih"), fvar("m")]),
                ),
                fvar("n"),
            ),
        ),
        is_opaque: false,
    }
}

fn nat_cases_on(major: Expr, zero_case: Expr, succ_case: Expr) -> Expr {
    app(
        const_at(&cases_on_name("Nat"), vec![type_level()]),
        vec![motive(), major, zero_case, succ_case],
    )
}

pub(crate) fn nat_mod_spec() -> DefinitionSpec {
    DefinitionSpec {
        name: "Nat.mod".to_string(),
        ty: binary_ty(),
        value: lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_rec(
                const_("Nat.zero"),
                lam(
                    vec![("n_ih", nat_ty()), ("ih", nat_ty())],
                    nat_cases_on(
                        app(const_("Nat.sub"), vec![fvar("m"), succ(fvar("ih"))]),
                        const_("Nat.zero"),
                        lam(vec![("k", nat_ty())], succ(fvar("ih"))),
                    ),
                ),
                fvar("n"),
            ),
        ),
        is_opaque: false,
    }
}

pub(crate) fn nat_div_spec() -> DefinitionSpec {
    DefinitionSpec {
        name: "Nat.div".to_string(),
        ty: binary_ty(),
        value: lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_rec(
                const_("Nat.zero"),
                lam(
                    vec![("n_ih", nat_ty()), ("ih", nat_ty())],
                    nat_cases_on(
                        app(
                            const_("Nat.sub"),
                            vec![
                                fvar("m"),
                                succ(app(const_("Nat.mod"), vec![fvar("n_ih"), fvar("m")])),
                            ],
                        ),
                        succ(fvar("ih")),
                        lam(vec![("k", nat_ty())], fvar("ih")),
                    ),
                ),
                fvar("n"),
            ),
        ),
        is_opaque: false,
    }
}

pub(crate) fn nat_le_spec() -> DefinitionSpec {
    DefinitionSpec {
        name: "Nat.le".to_string(),
        ty: pi(vec![("n", nat_ty()), ("m", nat_ty())], sort_prop()),
        value: lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            app(
                const_at("Exists", vec![type_level()]),
                vec![
                    nat_ty(),
                    lam(
                        vec![("k", nat_ty())],
                        app(
                            const_at("Eq", vec![type_level()]),
                            vec![
                                nat_ty(),
                                app(const_("Nat.add"), vec![fvar("n"), fvar("k")]),
                                fvar("m"),
                            ],
                        ),
                    ),
                ],
            ),
        ),
        is_opaque: false,
    }
}
