//! `Float` primitive operations and constructor-form synthesis.
//!
//! `Float` follows Python `float` semantics: the payload is the
//! binary64 bit pattern, arithmetic rounds to nearest even, and
//! division by zero is a `Result` error rather than an infinity or
//! NaN. Floor division and modulo follow the Python computation
//! (truncated remainder, rounded quotient, sign adjustment,
//! floor stage), not the exact floor rounded. Each evaluator
//! mirrors the bundle definition of the same
//! name. A NaN result is canonicalized to the quiet NaN with the
//! sign of the first NaN operand (negative for an invalid
//! operation with no NaN operand), matching the bundle definition;
//! payloads are not propagated.

use std::sync::Arc;

use crate::ast::expr::{Expr, Literal};
use crate::ast::univ_level::UnivLevel;
use crate::environment::environment::Environment;
use crate::kernel::equality::is_def_eq_arc_ref;
use crate::kernel::primitive::prim::is_prim_decl;
use crate::state::goal::LocalDecl;

use super::prim::PrimOp;

const CANONICAL_NAN_FRACTION: u64 = 1 << 51;

fn lit_expr(bits: u64) -> Arc<Expr> {
    Arc::new(Expr::lit(Literal::Float(bits)))
}

fn is_nan_bits(bits: u64) -> bool {
    bits & 0x7ff0_0000_0000_0000 == 0x7ff0_0000_0000_0000 && bits & 0x000f_ffff_ffff_ffff != 0
}

fn canonical_nan(sign: bool) -> u64 {
    ((sign as u64) << 63) | 0x7ff0_0000_0000_0000 | CANONICAL_NAN_FRACTION
}

/// The result bits of an arithmetic operation, with a NaN result
/// canonicalized as the bundle definition specifies: the sign of
/// the first NaN operand, or negative when the operation itself is
/// invalid (for example infinity minus infinity).
fn result_bits(a: u64, b: u64, value: f64) -> u64 {
    if value.is_nan() {
        if is_nan_bits(a) {
            canonical_nan(a >> 63 != 0)
        } else if is_nan_bits(b) {
            canonical_nan(b >> 63 != 0)
        } else {
            canonical_nan(true)
        }
    } else {
        value.to_bits()
    }
}

fn binary(values: &[Literal], f: impl Fn(f64, f64) -> f64) -> Option<Arc<Expr>> {
    match values {
        [Literal::Float(a), Literal::Float(b)] => Some(lit_expr(result_bits(
            *a,
            *b,
            f(f64::from_bits(*a), f64::from_bits(*b)),
        ))),
        _ => None,
    }
}

fn add(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| a + b)
}

fn sub(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| a - b)
}

fn mul(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| a * b)
}

fn result_ok(bits: u64) -> Arc<Expr> {
    let type_level = || vec![UnivLevel::succ(Arc::new(UnivLevel::zero()))];
    Arc::new(Expr::app(
        Arc::new(Expr::app(
            Arc::new(Expr::app(
                Arc::new(Expr::const_(
                    "Result.ok",
                    [type_level(), type_level()].concat(),
                )),
                Arc::new(Expr::const_("Float", vec![])),
            )),
            Arc::new(Expr::const_("PyException", vec![])),
        )),
        lit_expr(bits),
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
                Arc::new(Expr::const_("Float", vec![])),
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

/// Python float division: a zero denominator (either sign, any
/// numerator including NaN and infinity) raises
/// `ZeroDivisionError`, represented as a `Result` error.
fn div(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Float(_), Literal::Float(b)] if b & 0x7fff_ffff_ffff_ffff == 0 => {
            Some(result_zero_division_error("float division by zero"))
        }
        [Literal::Float(a), Literal::Float(b)] => Some(result_ok(result_bits(
            *a,
            *b,
            f64::from_bits(*a) / f64::from_bits(*b),
        ))),
        _ => None,
    }
}

/// The Python floor-division and modulo computation on finite
/// or infinite operands with a non-zero denominator: the
/// truncated remainder (`%` on `f64` is exactly that, not the
/// Python reading), the rounded quotient `(a - remainder) / b`,
/// a step down and a sign adjustment when the remainder is
/// non-zero and the signs differ, then the floor stage. This
/// mirrors the bundle definitions step by step; the exact floor
/// rounded can differ for a quotient beyond `2 ^ 53`.
fn floor_div_mod(a: f64, b: f64) -> (f64, f64) {
    let remainder = a % b;
    let mut div = (a - remainder) / b;
    let modulo = if remainder != 0.0 {
        if (b < 0.0) != (remainder < 0.0) {
            div -= 1.0;
            remainder + b
        } else {
            remainder
        }
    } else {
        0.0_f64.copysign(b)
    };
    let floor_div = if div != 0.0 {
        let floored = div.floor();
        if div - floored > 0.5 {
            floored + 1.0
        } else {
            floored
        }
    } else {
        0.0_f64.copysign(a / b)
    };
    (floor_div, modulo)
}

fn floor_div(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Float(_), Literal::Float(b)] if b & 0x7fff_ffff_ffff_ffff == 0 => {
            Some(result_zero_division_error("float floor division by zero"))
        }
        [Literal::Float(a), Literal::Float(b)] => Some(result_ok(result_bits(
            *a,
            *b,
            floor_div_mod(f64::from_bits(*a), f64::from_bits(*b)).0,
        ))),
        _ => None,
    }
}

fn modulo(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Float(_), Literal::Float(b)] if b & 0x7fff_ffff_ffff_ffff == 0 => {
            Some(result_zero_division_error("float modulo"))
        }
        [Literal::Float(a), Literal::Float(b)] => Some(result_ok(result_bits(
            *a,
            *b,
            floor_div_mod(f64::from_bits(*a), f64::from_bits(*b)).1,
        ))),
        _ => None,
    }
}

fn bool_expr(value: bool) -> Arc<Expr> {
    Arc::new(Expr::const_(
        if value { "Bool.true" } else { "Bool.false" },
        vec![],
    ))
}

/// Python comparison semantics: every comparison with a NaN
/// operand is false except `neqb`, which is true, and `-0.0`
/// compares equal to `0.0`. The `f64` comparisons already give
/// exactly that.
fn compare(values: &[Literal], f: impl Fn(f64, f64) -> bool) -> Option<Arc<Expr>> {
    match values {
        [Literal::Float(a), Literal::Float(b)] => {
            Some(bool_expr(f(f64::from_bits(*a), f64::from_bits(*b))))
        }
        _ => None,
    }
}

fn eqb(values: &[Literal]) -> Option<Arc<Expr>> {
    compare(values, |a, b| a == b)
}

fn leb(values: &[Literal]) -> Option<Arc<Expr>> {
    compare(values, |a, b| a <= b)
}

fn ltb(values: &[Literal]) -> Option<Arc<Expr>> {
    compare(values, |a, b| a < b)
}

fn geb(values: &[Literal]) -> Option<Arc<Expr>> {
    compare(values, |a, b| a >= b)
}

fn gtb(values: &[Literal]) -> Option<Arc<Expr>> {
    compare(values, |a, b| a > b)
}

fn neqb(values: &[Literal]) -> Option<Arc<Expr>> {
    compare(values, |a, b| a != b)
}

/// Sign-bit flip, exactly as the definition: NaN payloads and
/// the exponent/fraction fields are unchanged.
fn neg(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Float(a)] => Some(lit_expr(a ^ (1u64 << 63))),
        _ => None,
    }
}

/// Sign-bit clear, exactly as the definition.
fn abs(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Float(a)] => Some(lit_expr(a & !(1u64 << 63))),
        _ => None,
    }
}

pub(crate) const OPS: &[PrimOp] = &[
    PrimOp {
        name: "Float.add",
        eval: add,
    },
    PrimOp {
        name: "Float.sub",
        eval: sub,
    },
    PrimOp {
        name: "Float.mul",
        eval: mul,
    },
    PrimOp {
        name: "Float.div",
        eval: div,
    },
    PrimOp {
        name: "Float.floorDiv",
        eval: floor_div,
    },
    PrimOp {
        name: "Float.mod",
        eval: modulo,
    },
    PrimOp {
        name: "Float.eqb",
        eval: eqb,
    },
    PrimOp {
        name: "Float.leb",
        eval: leb,
    },
    PrimOp {
        name: "Float.ltb",
        eval: ltb,
    },
    PrimOp {
        name: "Float.geb",
        eval: geb,
    },
    PrimOp {
        name: "Float.gtb",
        eval: gtb,
    },
    PrimOp {
        name: "Float.neqb",
        eval: neqb,
    },
    PrimOp {
        name: "Float.neg",
        eval: neg,
    },
    PrimOp {
        name: "Float.abs",
        eval: abs,
    },
];

/// One-step constructor form of a `Float` literal:
/// `Float.mk sign exponent fraction`, where `sign` is `Bool.true`
/// for a negative value and the exponent and fraction fields are
/// `Nat` literals. Callers gate this on `Float` being primitive in
/// the environment.
pub(crate) fn float_literal_constructor(bits: u64) -> Arc<Expr> {
    let sign = if bits >> 63 != 0 {
        "Bool.true"
    } else {
        "Bool.false"
    };
    Arc::new(Expr::app(
        Arc::new(Expr::app(
            Arc::new(Expr::app(
                Arc::new(Expr::const_("Float.mk", vec![])),
                Arc::new(Expr::const_(sign, vec![])),
            )),
            Arc::new(Expr::lit(Literal::Nat(((bits >> 52) & 0x7ff).into()))),
        )),
        Arc::new(Expr::lit(Literal::Nat(
            (bits & 0x000f_ffff_ffff_ffff).into(),
        ))),
    ))
}

/// Check a `Float` literal against its constructor form
/// `Float.mk sign exponent fraction`, with the fields
/// definitionally equal to the literal's fields. The caller has
/// checked that `Float` is primitive in this environment, which is
/// what binds the constructor to the bundle declaration.
pub(super) fn is_literal_equivalent(
    bits: u64,
    expr: &Expr,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    let (head, args) = expr.decompose_app();
    if !matches!(head, Expr::Const(c) if c.name == "Float.mk" && c.levels.is_empty())
        || args.len() != 3
    {
        return false;
    }
    let sign_name = if bits >> 63 != 0 {
        "Bool.true"
    } else {
        "Bool.false"
    };
    if !matches!(args[0], Expr::Const(c) if c.name == sign_name && c.levels.is_empty()) {
        return false;
    }
    is_def_eq_arc_ref(
        &Arc::new(args[1].clone()),
        &Arc::new(Expr::lit(Literal::Nat(((bits >> 52) & 0x7ff).into()))),
        env,
        local_context,
    ) && is_def_eq_arc_ref(
        &Arc::new(args[2].clone()),
        &Arc::new(Expr::lit(Literal::Nat(
            (bits & 0x000f_ffff_ffff_ffff).into(),
        ))),
        env,
        local_context,
    )
}

/// Whether `name` is the `Float` constructor that folds to a
/// literal in this environment. Both `Float` and `Nat` must be
/// primitive: the fields are `Nat` literals.
pub(super) fn is_fold_target(env: &Environment, name: &str) -> bool {
    is_prim_decl(env, "Float") && is_prim_decl(env, "Nat") && name == "Float.mk"
}

/// Fold `Float.mk sign exponent fraction` to a literal when the
/// fields are concrete and in binary64 range. Out-of-range fields
/// leave the constructor form untouched.
pub(super) fn fold_constructor<E>(
    _name: &str,
    args_whnf: impl FnOnce(usize) -> Result<Vec<Option<Arc<Expr>>>, E>,
) -> Result<Option<(Arc<Expr>, usize)>, E> {
    let args = args_whnf(3)?;
    let [Some(sign), Some(exponent), Some(fraction)] = args.as_slice() else {
        return Ok(None);
    };
    let sign_bit = match &**sign {
        Expr::Const(c) if c.name == "Bool.true" && c.levels.is_empty() => 1u64,
        Expr::Const(c) if c.name == "Bool.false" && c.levels.is_empty() => 0u64,
        _ => return Ok(None),
    };
    let (Expr::Lit(exp_lit), Expr::Lit(frac_lit)) = (&**exponent, &**fraction) else {
        return Ok(None);
    };
    let (Literal::Nat(exponent), Literal::Nat(fraction)) = (&exp_lit.lit, &frac_lit.lit) else {
        return Ok(None);
    };
    let (Some(exponent), Some(fraction)) = (exponent.to_u64(), fraction.to_u64()) else {
        return Ok(None);
    };
    if exponent > 2047 || fraction >= (1u64 << 52) {
        return Ok(None);
    }
    let bits = (sign_bit << 63) | (exponent << 52) | fraction;
    Ok(Some((lit_expr(bits), 3)))
}
