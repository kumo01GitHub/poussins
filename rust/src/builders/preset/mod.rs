//! Bundle specifications held in Rust.
//!
//! A preset is a bundle of declarations generated through the ordinary
//! elaborator. The root type and accelerated operations carry
//! `is_prim`; accompanying declarations in the same bundle do not.
//! Python only chooses whether to enable a bundle; it cannot register
//! a primitive declaration itself.

pub(crate) mod common;
pub(crate) mod nat;
pub(crate) mod string;

use std::sync::Arc;

use crate::ast::expr::Expr;
use crate::ast::ops::{abstract_lam_telescope, abstract_pi_telescope, build_app};
use crate::ast::univ_level::UnivLevel;

pub(crate) fn sort_prop() -> Expr {
    Expr::sort(UnivLevel::zero())
}

pub(crate) fn sort_type() -> Expr {
    Expr::sort(UnivLevel::succ(Arc::new(UnivLevel::zero())))
}

pub(crate) fn type_level() -> UnivLevel {
    UnivLevel::succ(Arc::new(UnivLevel::zero()))
}

pub(crate) fn const_(name: &str) -> Expr {
    Expr::const_(name, vec![])
}

pub(crate) fn const_at(name: &str, levels: Vec<UnivLevel>) -> Expr {
    Expr::const_(name, levels)
}

pub(crate) fn fvar(name: &str) -> Expr {
    Expr::fvar(name)
}

pub(crate) fn app(head: Expr, args: Vec<Expr>) -> Expr {
    build_app(head, args)
}

pub(crate) fn pi(binders: Vec<(&str, Expr)>, body: Expr) -> Expr {
    let binders: Vec<(String, Expr)> = binders
        .into_iter()
        .map(|(name, ty)| (name.to_string(), ty))
        .collect();
    abstract_pi_telescope(&binders, body)
}

pub(crate) fn lam(binders: Vec<(&str, Expr)>, body: Expr) -> Expr {
    let binders: Vec<(String, Expr)> = binders
        .into_iter()
        .map(|(name, ty)| (name.to_string(), ty))
        .collect();
    abstract_lam_telescope(&binders, body)
}
