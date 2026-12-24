//! `Nat` primitive operations.
//!
//! Each evaluator mirrors the bundle definition of the same name,
//! including the edge semantics read from those definitions:
//! subtraction is truncated, `Nat.mod n 0 = 0`, and `Nat.div n 0 = n`.
//! Addition and multiplication decline on `u64` overflow so reduction
//! falls back to the definition.

use std::sync::Arc;

use crate::ast::expr::{Expr, Literal};

use super::prim::PrimOp;

fn binary(values: &[Literal], f: impl Fn(u64, u64) -> Option<u64>) -> Option<Arc<Expr>> {
    match values {
        [Literal::Nat(a), Literal::Nat(b)] => {
            f(*a, *b).map(|value| Arc::new(Expr::lit(Literal::Nat(value))))
        }
        _ => None,
    }
}

fn add(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, u64::checked_add)
}

fn sub(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| Some(a.saturating_sub(b)))
}

fn mul(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, u64::checked_mul)
}

fn div(values: &[Literal]) -> Option<Arc<Expr>> {
    // The definition counts how many times the divisor fits; with a
    // zero divisor every step counts, giving `Nat.div n 0 = n`.
    binary(values, |a, b| Some(a.checked_div(b).unwrap_or(a)))
}

fn modulo(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| Some(a.checked_rem(b).unwrap_or(0)))
}

pub(crate) const OPS: &[PrimOp] = &[
    PrimOp {
        name: "Nat.add",
        eval: add,
    },
    PrimOp {
        name: "Nat.sub",
        eval: sub,
    },
    PrimOp {
        name: "Nat.mul",
        eval: mul,
    },
    PrimOp {
        name: "Nat.div",
        eval: div,
    },
    PrimOp {
        name: "Nat.mod",
        eval: modulo,
    },
];
