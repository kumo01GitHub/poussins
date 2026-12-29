//! `Int` primitive operations and constructor-form synthesis.
//!
//! Each evaluator mirrors the bundle definition of the same name.
//! The mathematical `Int.div` / `Int.mod` use floor division with
//! `Int.div a 0 = 0` and `Int.mod a 0 = 0`. There are no
//! Python-semantics operations here: primitive operations live
//! only on the canonical side, and the Python readings on
//! `PyInt` are ordinary definitions whose acceleration fires
//! through the unfolding on these operations. The payload is
//! arbitrary precision, so no operation declines for range
//! reasons, and `Int.pow` / `Int.shiftLeft` have no result-size
//! cap.

use std::sync::Arc;

use crate::ast::bigint::{IntValue, NatValue};
use crate::ast::expr::{Expr, Literal};
use crate::ast::univ_level::UnivLevel;
use crate::environment::environment::Environment;
use crate::kernel::equality::is_def_eq_arc_ref;
use crate::kernel::primitive::prim::is_prim_decl;
use crate::state::goal::LocalDecl;

use super::prim::PrimOp;

fn lit_expr(value: IntValue) -> Arc<Expr> {
    Arc::new(Expr::lit(Literal::Int(value)))
}

fn binary(values: &[Literal], f: impl Fn(&IntValue, &IntValue) -> IntValue) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a), Literal::Int(b)] => Some(lit_expr(f(a, b))),
        _ => None,
    }
}

fn add(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, IntValue::add)
}

fn sub(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, IntValue::sub)
}

fn mul(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, IntValue::mul)
}

fn div(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, IntValue::div_floor)
}

fn modulo(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, IntValue::mod_floor)
}

fn pow(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a), Literal::Nat(n)] => Some(lit_expr(a.pow(n))),
        _ => None,
    }
}

fn bool_expr(value: bool) -> Arc<Expr> {
    Arc::new(Expr::const_(
        if value { "Bool.true" } else { "Bool.false" },
        vec![],
    ))
}

fn binary_bool(values: &[Literal], f: impl Fn(&IntValue, &IntValue) -> bool) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a), Literal::Int(b)] => Some(bool_expr(f(a, b))),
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

fn geb(values: &[Literal]) -> Option<Arc<Expr>> {
    binary_bool(values, |a, b| a >= b)
}

fn gtb(values: &[Literal]) -> Option<Arc<Expr>> {
    binary_bool(values, |a, b| a > b)
}

fn neqb(values: &[Literal]) -> Option<Arc<Expr>> {
    binary_bool(values, |a, b| a != b)
}

fn neg(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a)] => Some(lit_expr(a.neg())),
        _ => None,
    }
}

fn abs(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a)] => Some(lit_expr(a.abs())),
        _ => None,
    }
}

fn gcd(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, IntValue::gcd)
}

fn land(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, IntValue::land)
}

fn lor(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, IntValue::lor)
}

fn xor(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, IntValue::xor)
}

fn shift_left(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a), Literal::Nat(n)] => a.shift_left(n).map(lit_expr),
        _ => None,
    }
}

fn shift_right(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(a), Literal::Nat(n)] => Some(lit_expr(a.shift_right(n))),
        _ => None,
    }
}

/// `Int.ofFloat`: truncation toward zero as an `Option Int`,
/// `Option.none` for an infinity or a NaN, exactly as the
/// bundle definition. A finite value is the significand (the
/// fraction field, plus the hidden bit for a normal value)
/// shifted by the exponent field minus 1075; a negative
/// result with a non-zero magnitude reads back through
/// `Int.negSucc`, and a negative value below one in magnitude
/// truncates to `Int.ofNat 0`.
fn of_float(values: &[Literal]) -> Option<Arc<Expr>> {
    let [Literal::Float(bits)] = values else {
        return None;
    };
    let type_level = || vec![UnivLevel::succ(Arc::new(UnivLevel::zero()))];
    let exponent = (bits >> 52) & 0x7ff;
    if exponent == 2047 {
        return Some(Arc::new(Expr::app(
            Arc::new(Expr::const_("Option.none", type_level())),
            Arc::new(Expr::const_("Int", vec![])),
        )));
    }
    let fraction = bits & 0x000f_ffff_ffff_ffff;
    let significand = NatValue::from(if exponent == 0 {
        fraction
    } else {
        fraction + (1 << 52)
    });
    let magnitude = if exponent >= 1075 {
        significand
            .shift_left(&NatValue::from(exponent - 1075))
            .expect("shift amount fits u64")
    } else {
        significand.shift_right(&NatValue::from(1075 - exponent))
    };
    let value = if bits >> 63 != 0 && !magnitude.is_zero() {
        IntValue::neg_succ_from_nat(&magnitude.pred().expect("non-zero magnitude"))
    } else {
        IntValue::from_nat(&magnitude)
    };
    Some(Arc::new(Expr::app(
        Arc::new(Expr::app(
            Arc::new(Expr::const_("Option.some", type_level())),
            Arc::new(Expr::const_("Int", vec![])),
        )),
        lit_expr(value),
    )))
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
        name: "Int.geb",
        eval: geb,
    },
    PrimOp {
        name: "Int.gtb",
        eval: gtb,
    },
    PrimOp {
        name: "Int.neqb",
        eval: neqb,
    },
    PrimOp {
        name: "Int.neg",
        eval: neg,
    },
    PrimOp {
        name: "Int.abs",
        eval: abs,
    },
    PrimOp {
        name: "Int.gcd",
        eval: gcd,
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
        name: "Int.ofFloat",
        eval: of_float,
    },
];

/// One-step constructor form of an `Int` literal: `Int.ofNat n` for
/// a non-negative value, `Int.negSucc n` (meaning `-(n + 1)`) for a
/// negative value, with the magnitude as a `Nat` literal. Callers
/// gate this on `Int` being primitive in the environment.
pub(crate) fn int_literal_constructor(value: &IntValue) -> Arc<Expr> {
    let ctor_name = if value.is_negative() {
        "Int.negSucc"
    } else {
        "Int.ofNat"
    };
    Arc::new(Expr::app(
        Arc::new(Expr::const_(ctor_name, vec![])),
        Arc::new(Expr::lit(Literal::Nat(value.constructor_magnitude()))),
    ))
}

/// Check an `Int` literal against its constructor form:
/// `Int.ofNat n` for a non-negative value and `Int.negSucc n`
/// (meaning `-(n + 1)`) for a negative value, with the magnitude
/// definitionally equal to the corresponding `Nat` literal. The
/// caller has checked that `Int` is primitive in this environment,
/// which is what binds the constructors to the bundle declarations.
pub(super) fn is_literal_equivalent(
    value: &IntValue,
    expr: &Expr,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    let ctor_name = if value.is_negative() {
        "Int.negSucc"
    } else {
        "Int.ofNat"
    };
    let magnitude = value.constructor_magnitude();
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
/// literal `-(n + 1)`.
pub(super) fn fold_constructor<E>(
    name: &str,
    args_whnf: impl FnOnce(usize) -> Result<Vec<Option<Arc<Expr>>>, E>,
) -> Result<Option<(Arc<Expr>, usize)>, E> {
    let Some(Some(arg_whnf)) = args_whnf(1)?.into_iter().next() else {
        return Ok(None);
    };
    if let Expr::Lit(lit) = &*arg_whnf
        && let Literal::Nat(n) = &lit.lit
    {
        let folded = if name == "Int.ofNat" {
            IntValue::from_nat(n)
        } else {
            IntValue::neg_succ_from_nat(n)
        };
        return Ok(Some((Arc::new(Expr::lit(Literal::Int(folded))), 1)));
    }
    Ok(None)
}
