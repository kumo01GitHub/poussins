//! `Nat` primitive operations.
//!
//! Each evaluator mirrors the bundle definition of the same name,
//! including the edge semantics read from those definitions:
//! subtraction is truncated, `Nat.mod n 0 = 0`, and `Nat.div n 0 = n`.
//! The payload is arbitrary precision, so no operation declines
//! for range reasons, and `Nat.pow` / `Nat.shiftLeft` have no
//! result-size cap.

use std::sync::Arc;

use crate::ast::bigint::NatValue;
use crate::ast::expr::{Expr, Literal};
use crate::environment::environment::Environment;
use crate::kernel::equality::is_def_eq_arc_ref;
use crate::kernel::primitive::prim::is_prim_decl;
use crate::state::goal::LocalDecl;

use super::prim::PrimOp;

fn binary(values: &[Literal], f: impl Fn(&NatValue, &NatValue) -> NatValue) -> Option<Arc<Expr>> {
    match values {
        [Literal::Nat(a), Literal::Nat(b)] => Some(Arc::new(Expr::lit(Literal::Nat(f(a, b))))),
        _ => None,
    }
}

fn add(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, NatValue::add)
}

fn sub(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, NatValue::sub)
}

fn mul(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, NatValue::mul)
}

fn div(values: &[Literal]) -> Option<Arc<Expr>> {
    // The definition counts how many times the divisor fits; with a
    // zero divisor every step counts, giving `Nat.div n 0 = n`.
    binary(values, NatValue::div)
}

fn modulo(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, NatValue::rem)
}

fn pow(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Nat(a), Literal::Nat(b)] => Some(Arc::new(Expr::lit(Literal::Nat(a.pow(b))))),
        _ => None,
    }
}

fn bool_expr(value: bool) -> Arc<Expr> {
    Arc::new(Expr::const_(
        if value { "Bool.true" } else { "Bool.false" },
        vec![],
    ))
}

fn binary_bool(values: &[Literal], f: impl Fn(&NatValue, &NatValue) -> bool) -> Option<Arc<Expr>> {
    match values {
        [Literal::Nat(a), Literal::Nat(b)] => Some(bool_expr(f(a, b))),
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

fn pred(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Nat(a)] => Some(Arc::new(Expr::lit(Literal::Nat(
            a.pred().unwrap_or_else(NatValue::zero),
        )))),
        _ => None,
    }
}

fn gcd(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, NatValue::gcd)
}

fn land(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, NatValue::land)
}

fn lor(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, NatValue::lor)
}

fn xor(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, NatValue::xor)
}

fn shift_left(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Nat(a), Literal::Nat(b)] => a
            .shift_left(b)
            .map(|value| Arc::new(Expr::lit(Literal::Nat(value)))),
        _ => None,
    }
}

fn shift_right(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, NatValue::shift_right)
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
    PrimOp {
        name: "Nat.pow",
        eval: pow,
    },
    PrimOp {
        name: "Nat.eqb",
        eval: eqb,
    },
    PrimOp {
        name: "Nat.leb",
        eval: leb,
    },
    PrimOp {
        name: "Nat.ltb",
        eval: ltb,
    },
    PrimOp {
        name: "Nat.geb",
        eval: geb,
    },
    PrimOp {
        name: "Nat.gtb",
        eval: gtb,
    },
    PrimOp {
        name: "Nat.neqb",
        eval: neqb,
    },
    PrimOp {
        name: "Nat.pred",
        eval: pred,
    },
    PrimOp {
        name: "Nat.gcd",
        eval: gcd,
    },
    PrimOp {
        name: "Nat.land",
        eval: land,
    },
    PrimOp {
        name: "Nat.lor",
        eval: lor,
    },
    PrimOp {
        name: "Nat.xor",
        eval: xor,
    },
    PrimOp {
        name: "Nat.shiftLeft",
        eval: shift_left,
    },
    PrimOp {
        name: "Nat.shiftRight",
        eval: shift_right,
    },
];

/// Check a `Nat` literal against a constructor-headed term by
/// peeling one `Nat.succ` at a time and recursing on the argument
/// with full definitional equality, so the literal `2` matches
/// `Nat.succ` applied to the literal `1`, and arguments that only
/// reduce to a constructor form after delta/beta/let unfolding.
/// Peeling instead of building the unary constructor chain keeps
/// the work bounded by the size of the other term, even for huge
/// values. The caller has checked that `Nat` is primitive in this
/// environment, which is what binds `Nat.zero` / `Nat.succ` to the
/// bundle constructors.
pub(super) fn is_literal_equivalent(
    n: &NatValue,
    expr: &Expr,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    fn is_nat_ctor(expr: &Expr, name: &str) -> bool {
        matches!(expr, Expr::Const(c) if c.name == name && c.levels.is_empty())
    }

    let Some(pred) = n.pred() else {
        return is_nat_ctor(expr, "Nat.zero");
    };
    match expr {
        Expr::App(app) if is_nat_ctor(&app.f, "Nat.succ") => is_def_eq_arc_ref(
            &app.arg,
            &Arc::new(Expr::lit(Literal::Nat(pred))),
            env,
            local_context,
        ),
        _ => false,
    }
}

/// One-step constructor form of a `Nat` literal: `Nat.zero` for
/// zero, otherwise `Nat.succ` of the predecessor literal. Callers
/// gate this on `Nat` being primitive in the environment.
pub(super) fn nat_literal_constructor(n: &NatValue) -> Arc<Expr> {
    match n.pred() {
        None => Arc::new(Expr::const_("Nat.zero", vec![])),
        Some(pred) => Arc::new(Expr::app(
            Arc::new(Expr::const_("Nat.succ", vec![])),
            Arc::new(Expr::lit(Literal::Nat(pred))),
        )),
    }
}

/// Whether `name` is a `Nat` constructor that folds to a literal
/// in this environment.
pub(super) fn is_fold_target(env: &Environment, name: &str) -> bool {
    is_prim_decl(env, "Nat") && matches!(name, "Nat.zero" | "Nat.succ")
}

/// Fold `Nat.zero` / `Nat.succ` to a literal. The argument is
/// reduced only for `Nat.succ`.
pub(super) fn fold_constructor<E>(
    name: &str,
    args_whnf: impl FnOnce(usize) -> Result<Vec<Option<Arc<Expr>>>, E>,
) -> Result<Option<(Arc<Expr>, usize)>, E> {
    if name == "Nat.zero" {
        return Ok(Some((
            Arc::new(Expr::lit(Literal::Nat(NatValue::zero()))),
            0,
        )));
    }
    let Some(Some(arg_whnf)) = args_whnf(1)?.into_iter().next() else {
        return Ok(None);
    };
    if let Expr::Lit(lit) = &*arg_whnf
        && let Literal::Nat(n) = &lit.lit
    {
        return Ok(Some((Arc::new(Expr::lit(Literal::Nat(n.succ()))), 1)));
    }
    Ok(None)
}
