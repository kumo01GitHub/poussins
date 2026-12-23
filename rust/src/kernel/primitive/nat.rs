//! `Nat` primitive operations.
//!
//! Each evaluator mirrors the bundle definition of the same name,
//! including the edge semantics read from those definitions:
//! subtraction is truncated, `Nat.mod n 0 = 0`, and `Nat.div n 0 = n`.
//! Addition and multiplication decline on `u64` overflow so reduction
//! falls back to the definition.

use crate::ast::expr::PrimitiveValue;

use super::prim::PrimOp;

fn binary(
    values: &[PrimitiveValue],
    f: impl Fn(u64, u64) -> Option<u64>,
) -> Option<PrimitiveValue> {
    match values {
        [PrimitiveValue::Nat(a), PrimitiveValue::Nat(b)] => f(*a, *b).map(PrimitiveValue::Nat),
        _ => None,
    }
}

fn add(values: &[PrimitiveValue]) -> Option<PrimitiveValue> {
    binary(values, u64::checked_add)
}

fn sub(values: &[PrimitiveValue]) -> Option<PrimitiveValue> {
    binary(values, |a, b| Some(a.saturating_sub(b)))
}

fn mul(values: &[PrimitiveValue]) -> Option<PrimitiveValue> {
    binary(values, u64::checked_mul)
}

fn div(values: &[PrimitiveValue]) -> Option<PrimitiveValue> {
    // The definition counts how many times the divisor fits; with a
    // zero divisor every step counts, giving `Nat.div n 0 = n`.
    binary(values, |a, b| Some(a.checked_div(b).unwrap_or(a)))
}

fn modulo(values: &[PrimitiveValue]) -> Option<PrimitiveValue> {
    binary(values, |a, b| Some(a.checked_rem(b).unwrap_or(0)))
}

pub(crate) const OPS: &[PrimOp] = &[
    PrimOp {
        name: "Nat.add",
        arity: 2,
        eval: add,
    },
    PrimOp {
        name: "Nat.sub",
        arity: 2,
        eval: sub,
    },
    PrimOp {
        name: "Nat.mul",
        arity: 2,
        eval: mul,
    },
    PrimOp {
        name: "Nat.div",
        arity: 2,
        eval: div,
    },
    PrimOp {
        name: "Nat.mod",
        arity: 2,
        eval: modulo,
    },
];
