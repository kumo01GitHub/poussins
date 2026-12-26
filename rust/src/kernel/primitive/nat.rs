//! `Nat` primitive operations.
//!
//! Each evaluator mirrors the bundle definition of the same name,
//! including the edge semantics read from those definitions:
//! subtraction is truncated, `Nat.mod n 0 = 0`, and `Nat.div n 0 = n`.
//! Addition and multiplication decline on `u64` overflow so reduction
//! falls back to the definition.

use std::sync::Arc;

use crate::ast::expr::{Expr, Literal};
use crate::environment::environment::Environment;
use crate::kernel::equality::is_def_eq_arc_ref;
use crate::kernel::primitive::prim::is_prim_decl;
use crate::state::goal::LocalDecl;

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

fn pow(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| {
        u32::try_from(b).ok().and_then(|b| a.checked_pow(b))
    })
}

fn bool_expr(value: bool) -> Arc<Expr> {
    Arc::new(Expr::const_(
        if value { "Bool.true" } else { "Bool.false" },
        vec![],
    ))
}

fn binary_bool(values: &[Literal], f: impl Fn(u64, u64) -> bool) -> Option<Arc<Expr>> {
    match values {
        [Literal::Nat(a), Literal::Nat(b)] => Some(bool_expr(f(*a, *b))),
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
    binary(values, |a, b| {
        if a == 0 {
            Some(0)
        } else {
            u32::try_from(b)
                .ok()
                .and_then(|b| a.checked_shl(b))
                .filter(|value| value >> b == a)
        }
    })
}

fn shift_right(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| Some(if b >= 64 { 0 } else { a >> b }))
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
    n: u64,
    expr: &Expr,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    fn is_nat_ctor(expr: &Expr, name: &str) -> bool {
        matches!(expr, Expr::Const(c) if c.name == name && c.levels.is_empty())
    }

    if n == 0 {
        return is_nat_ctor(expr, "Nat.zero");
    }
    match expr {
        Expr::App(app) if is_nat_ctor(&app.f, "Nat.succ") => is_def_eq_arc_ref(
            &app.arg,
            &Arc::new(Expr::lit(Literal::Nat(n - 1))),
            env,
            local_context,
        ),
        _ => false,
    }
}

/// One-step constructor form of a `Nat` literal: `Nat.zero` for
/// zero, otherwise `Nat.succ` of the predecessor literal. Callers
/// gate this on `Nat` being primitive in the environment.
pub(super) fn nat_literal_constructor(n: u64) -> Arc<Expr> {
    if n == 0 {
        Arc::new(Expr::const_("Nat.zero", vec![]))
    } else {
        Arc::new(Expr::app(
            Arc::new(Expr::const_("Nat.succ", vec![])),
            Arc::new(Expr::lit(Literal::Nat(n - 1))),
        ))
    }
}

/// Whether `name` is a `Nat` constructor that folds to a literal
/// in this environment.
pub(super) fn is_fold_target(env: &Environment, name: &str) -> bool {
    is_prim_decl(env, "Nat") && matches!(name, "Nat.zero" | "Nat.succ")
}

/// Fold `Nat.zero` / `Nat.succ` to a literal. Overflow at
/// `u64::MAX` leaves the constructor form untouched. The argument
/// is reduced only for `Nat.succ`.
pub(super) fn fold_constructor<E>(
    name: &str,
    args_whnf: impl FnOnce(usize) -> Result<Vec<Option<Arc<Expr>>>, E>,
) -> Result<Option<(Arc<Expr>, usize)>, E> {
    if name == "Nat.zero" {
        return Ok(Some((Arc::new(Expr::lit(Literal::Nat(0))), 0)));
    }
    let Some(Some(arg_whnf)) = args_whnf(1)?.into_iter().next() else {
        return Ok(None);
    };
    if let Expr::Lit(lit) = &*arg_whnf
        && let Literal::Nat(n) = lit.lit
        && let Some(next) = n.checked_add(1)
    {
        return Ok(Some((Arc::new(Expr::lit(Literal::Nat(next))), 1)));
    }
    Ok(None)
}
