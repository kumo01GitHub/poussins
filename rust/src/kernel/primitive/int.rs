//! `Int` primitive operations and constructor-form synthesis.
//!
//! Each evaluator mirrors the bundle definition of the same name.
//! The mathematical `Int.div` / `Int.mod` use floor division with
//! `Int.div a 0 = 0` and `Int.mod a 0 = 0`; `Int.pyDiv` /
//! `Int.pyMod` return a `Result`, with a zero denominator producing
//! `PyException.zeroDivisionError`. Results outside the `i64`
//! payload decline so reduction falls back to the definition, whose
//! constructor form is not range-limited.

use std::sync::Arc;

use crate::ast::expr::{Expr, Literal};
use crate::ast::univ_level::UnivLevel;

use super::prim::PrimOp;

fn lit_expr(value: i64) -> Arc<Expr> {
    Arc::new(Expr::lit(Literal::Int(value)))
}

fn binary(values: &[Literal], f: impl Fn(i64, i64) -> Option<i64>) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a), Literal::Int(b)] => f(*a, *b).map(lit_expr),
        _ => None,
    }
}

fn add(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, i64::checked_add)
}

fn sub(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, i64::checked_sub)
}

fn mul(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, i64::checked_mul)
}

/// Floor division: the quotient rounds toward negative infinity.
/// A zero denominator gives `0`, matching the bundle definition.
/// `i64::MIN / -1` declines because the result leaves the payload.
fn floor_div(a: i64, b: i64) -> Option<i64> {
    if b == 0 {
        return Some(0);
    }
    let quotient = a.checked_div(b)?;
    let remainder = a % b;
    if remainder != 0 && (remainder < 0) != (b < 0) {
        quotient.checked_sub(1)
    } else {
        Some(quotient)
    }
}

/// Floor-division remainder: it takes the divisor's sign. A zero
/// denominator gives `0`, matching the bundle definition.
fn floor_mod(a: i64, b: i64) -> Option<i64> {
    if b == 0 || b == -1 {
        return Some(0);
    }
    let remainder = a % b;
    if remainder != 0 && (remainder < 0) != (b < 0) {
        remainder.checked_add(b)
    } else {
        Some(remainder)
    }
}

fn div(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, floor_div)
}

fn modulo(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, floor_mod)
}

fn result_ok(value: i64) -> Arc<Expr> {
    let type_level = || vec![UnivLevel::succ(Arc::new(UnivLevel::zero()))];
    Arc::new(Expr::app(
        Arc::new(Expr::app(
            Arc::new(Expr::app(
                Arc::new(Expr::const_(
                    "Result.ok",
                    [type_level(), type_level()].concat(),
                )),
                Arc::new(Expr::const_("Int", vec![])),
            )),
            Arc::new(Expr::const_("PyException", vec![])),
        )),
        lit_expr(value),
    ))
}

fn result_zero_division_error(message: &str) -> Arc<Expr> {
    let type_level = || vec![UnivLevel::succ(Arc::new(UnivLevel::zero()))];
    Arc::new(Expr::app(
        Arc::new(Expr::app(
            Arc::new(Expr::app(
                Arc::new(Expr::const_(
                    "Result.error",
                    [type_level(), type_level()].concat(),
                )),
                Arc::new(Expr::const_("Int", vec![])),
            )),
            Arc::new(Expr::const_("PyException", vec![])),
        )),
        Arc::new(Expr::app(
            Arc::new(Expr::const_("PyException.zeroDivisionError", vec![])),
            Arc::new(Expr::lit(Literal::String(
                message.chars().map(|ch| ch as u32).collect(),
            ))),
        )),
    ))
}

fn py_div(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(_), Literal::Int(0)] => Some(result_zero_division_error(
            "integer division or modulo by zero",
        )),
        [Literal::Int(a), Literal::Int(b)] => floor_div(*a, *b).map(result_ok),
        _ => None,
    }
}

fn py_mod(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(_), Literal::Int(0)] => {
            Some(result_zero_division_error("integer modulo by zero"))
        }
        [Literal::Int(a), Literal::Int(b)] => floor_mod(*a, *b).map(result_ok),
        _ => None,
    }
}

pub(crate) const OPS: &[PrimOp] = &[
    PrimOp {
        name: "Int.add",
        eval: add,
    },
    PrimOp {
        name: "Int.sub",
        eval: sub,
    },
    PrimOp {
        name: "Int.mul",
        eval: mul,
    },
    PrimOp {
        name: "Int.div",
        eval: div,
    },
    PrimOp {
        name: "Int.mod",
        eval: modulo,
    },
    PrimOp {
        name: "Int.pyDiv",
        eval: py_div,
    },
    PrimOp {
        name: "Int.pyMod",
        eval: py_mod,
    },
];

/// One-step constructor form of an `Int` literal: `Int.ofNat n` for
/// a non-negative value, `Int.negSucc n` (meaning `-(n + 1)`) for a
/// negative value, with the magnitude as a `Nat` literal. Callers
/// gate this on `Int` being primitive in the environment.
pub(crate) fn int_literal_constructor(value: i64) -> Arc<Expr> {
    if value >= 0 {
        Arc::new(Expr::app(
            Arc::new(Expr::const_("Int.ofNat", vec![])),
            Arc::new(Expr::lit(Literal::Nat(value as u64))),
        ))
    } else {
        // `-(value + 1)` is the magnitude stored by `negSucc`; for
        // `i64::MIN` it is `i64::MAX`, which fits the `Nat` payload.
        let magnitude = (-(value + 1)) as u64;
        Arc::new(Expr::app(
            Arc::new(Expr::const_("Int.negSucc", vec![])),
            Arc::new(Expr::lit(Literal::Nat(magnitude))),
        ))
    }
}
