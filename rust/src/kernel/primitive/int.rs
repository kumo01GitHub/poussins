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
use crate::environment::environment::Environment;
use crate::kernel::equality::is_def_eq_arc_ref;
use crate::kernel::primitive::prim::is_prim_decl;
use crate::state::goal::LocalDecl;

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

fn result_value_error(message: &str) -> Arc<Expr> {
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
            Arc::new(Expr::const_("PyException.valueError", vec![])),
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

fn pow(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a), Literal::Nat(n)] => u32::try_from(*n)
            .ok()
            .and_then(|n| a.checked_pow(n))
            .map(lit_expr),
        _ => None,
    }
}

fn bool_expr(value: bool) -> Arc<Expr> {
    Arc::new(Expr::const_(
        if value { "Bool.true" } else { "Bool.false" },
        vec![],
    ))
}

fn binary_bool(values: &[Literal], f: impl Fn(i64, i64) -> bool) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a), Literal::Int(b)] => Some(bool_expr(f(*a, *b))),
        _ => None,
    }
}

fn eqb(values: &[Literal]) -> Option<Arc<Expr>> {
    binary_bool(values, |a, b| a == b)
}

fn leb(values: &[Literal]) -> Option<Arc<Expr>> {
    binary_bool(values, |a, b| a <= b)
}

fn ltb(values: &[Literal]) -> Option<Arc<Expr>> {
    binary_bool(values, |a, b| a < b)
}

fn land(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| Some(a & b))
}

fn lor(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| Some(a | b))
}

fn xor(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| Some(a ^ b))
}

fn shift_left(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(0), Literal::Nat(_)] => Some(lit_expr(0)),
        [Literal::Int(a), Literal::Nat(n)] => u32::try_from(*n)
            .ok()
            .filter(|n| *n < 63)
            .and_then(|n| a.checked_mul(1i64 << n))
            .map(lit_expr),
        _ => None,
    }
}

fn shift_right(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a), Literal::Nat(n)] => Some(lit_expr(if *n >= 63 {
            if *a < 0 { -1 } else { 0 }
        } else {
            a >> n
        })),
        _ => None,
    }
}

fn py_shift_left(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(_), Literal::Int(b)] if *b < 0 => {
            Some(result_value_error("negative shift count"))
        }
        [Literal::Int(a), Literal::Int(b)] => {
            shift_left(&[Literal::Int(*a), Literal::Nat(*b as u64)]).and_then(|expr| match &*expr {
                Expr::Lit(lit) => match lit.lit {
                    Literal::Int(value) => Some(result_ok(value)),
                    _ => None,
                },
                _ => None,
            })
        }
        _ => None,
    }
}

fn py_shift_right(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(_), Literal::Int(b)] if *b < 0 => {
            Some(result_value_error("negative shift count"))
        }
        [Literal::Int(a), Literal::Int(b)] => {
            shift_right(&[Literal::Int(*a), Literal::Nat(*b as u64)]).and_then(
                |expr| match &*expr {
                    Expr::Lit(lit) => match lit.lit {
                        Literal::Int(value) => Some(result_ok(value)),
                        _ => None,
                    },
                    _ => None,
                },
            )
        }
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
    PrimOp {
        name: "Int.pow",
        eval: pow,
    },
    PrimOp {
        name: "Int.eqb",
        eval: eqb,
    },
    PrimOp {
        name: "Int.leb",
        eval: leb,
    },
    PrimOp {
        name: "Int.ltb",
        eval: ltb,
    },
    PrimOp {
        name: "Int.land",
        eval: land,
    },
    PrimOp {
        name: "Int.lor",
        eval: lor,
    },
    PrimOp {
        name: "Int.xor",
        eval: xor,
    },
    PrimOp {
        name: "Int.shiftLeft",
        eval: shift_left,
    },
    PrimOp {
        name: "Int.shiftRight",
        eval: shift_right,
    },
    PrimOp {
        name: "Int.pyShiftLeft",
        eval: py_shift_left,
    },
    PrimOp {
        name: "Int.pyShiftRight",
        eval: py_shift_right,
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

/// Check an `Int` literal against its constructor form:
/// `Int.ofNat n` for a non-negative value and `Int.negSucc n`
/// (meaning `-(n + 1)`) for a negative value, with the magnitude
/// definitionally equal to the corresponding `Nat` literal. The
/// caller has checked that `Int` is primitive in this environment,
/// which is what binds the constructors to the bundle declarations.
pub(super) fn is_literal_equivalent(
    value: i64,
    expr: &Expr,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    let (ctor_name, magnitude) = if value >= 0 {
        ("Int.ofNat", value as u64)
    } else {
        ("Int.negSucc", (-(value + 1)) as u64)
    };
    match expr {
        Expr::App(app) if matches!(&*app.f, Expr::Const(c) if c.name == ctor_name && c.levels.is_empty()) => {
            is_def_eq_arc_ref(
                &app.arg,
                &Arc::new(Expr::lit(Literal::Nat(magnitude))),
                env,
                local_context,
            )
        }
        _ => false,
    }
}

/// Whether `name` is an `Int` constructor that folds to a literal
/// in this environment. Both `Int` and `Nat` must be primitive:
/// the magnitude is a `Nat` literal.
pub(super) fn is_fold_target(env: &Environment, name: &str) -> bool {
    is_prim_decl(env, "Int")
        && is_prim_decl(env, "Nat")
        && matches!(name, "Int.ofNat" | "Int.negSucc")
}

/// Fold `Int.ofNat n` to literal `n` and `Int.negSucc n` to
/// literal `-(n + 1)`. A magnitude outside the `i64` payload
/// leaves the constructor form untouched.
pub(super) fn fold_constructor<E>(
    name: &str,
    args_whnf: impl FnOnce(usize) -> Result<Vec<Option<Arc<Expr>>>, E>,
) -> Result<Option<(Arc<Expr>, usize)>, E> {
    let Some(Some(arg_whnf)) = args_whnf(1)?.into_iter().next() else {
        return Ok(None);
    };
    if let Expr::Lit(lit) = &*arg_whnf
        && let Literal::Nat(n) = lit.lit
    {
        let folded = if name == "Int.ofNat" {
            i64::try_from(n).ok()
        } else {
            i64::try_from(n)
                .ok()
                .and_then(|n| n.checked_add(1))
                .map(|n| -n)
        };
        if let Some(value) = folded {
            return Ok(Some((Arc::new(Expr::lit(Literal::Int(value))), 1)));
        }
    }
    Ok(None)
}
