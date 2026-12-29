//! `Float` primitive operations and constructor-form synthesis.
//!
//! `Float` is IEEE 754 binary64 pure: the payload is the binary64
//! bit pattern, arithmetic rounds to nearest even, and every
//! operation is closed -- division by zero gives a signed
//! infinity or NaN. Primitive operations live only on this
//! canonical side, and the canonical operations are the IEEE
//! 754 ones: `Float.remainder` is the IEEE remainder (exact,
//! quotient rounded to nearest even) and `Float.floor`
//! rounds toward negative infinity. There is no canonical
//! floor division, modulo, or truncated remainder; those are
//! Python readings on `PyFloat`, composed from these
//! operations. `Float.reciprocalNat` is the exact reciprocal
//! `1 / n` of a `Nat` rounded to binary64. The Python
//! deviations live on `PyFloat` as ordinary definitions
//! composing these operations; acceleration fires through the
//! unfolding underneath. Each evaluator mirrors the bundle
//! definition of the
//! same name. A NaN result is canonicalized to the quiet NaN with
//! the sign of the first NaN operand (negative for an invalid
//! operation with no NaN operand), matching the bundle
//! definition; payloads are not propagated.

use std::sync::Arc;

use crate::ast::bigint::NatValue;
use crate::ast::expr::{Expr, Literal};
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

/// IEEE 754 division: closed, with a signed infinity for a
/// non-zero numerator over a zero denominator and NaN for
/// `0.0 / 0.0`. The `f64` division already gives exactly that;
/// the NaN result is canonicalized as the definition specifies.
fn div(values: &[Literal]) -> Option<Arc<Expr>> {
    binary(values, |a, b| a / b)
}

/// Round a non-negative integer magnitude to binary64 bits
/// (nearest even, overflow to an infinity), with the given
/// sign. A zero magnitude gives a signed zero.
fn round_integer_magnitude(sign: bool, magnitude: &NatValue) -> u64 {
    let sign_bit = (sign as u64) << 63;
    if magnitude.is_zero() {
        return sign_bit;
    }
    let bits = magnitude.bits();
    if bits <= 53 {
        let value = magnitude.to_u64().expect("at most 53 bits") as f64;
        return sign_bit | value.to_bits();
    }
    let excess = NatValue::from(bits - 53);
    let mut significand = magnitude
        .shift_right(&excess)
        .to_u64()
        .expect("53-bit significand");
    let dropped = magnitude.sub(
        &NatValue::from(significand)
            .shift_left(&excess)
            .expect("shift amount fits u64"),
    );
    let half = NatValue::from(1u64)
        .shift_left(&NatValue::from(bits - 54))
        .expect("shift amount fits u64");
    if dropped > half || (dropped == half && significand % 2 == 1) {
        significand += 1;
    }
    let mut exponent = bits - 1;
    if significand == 1 << 53 {
        significand >>= 1;
        exponent += 1;
    }
    if exponent > 1023 {
        return sign_bit | 0x7ff0_0000_0000_0000;
    }
    sign_bit | ((exponent + 1023) << 52) | (significand - (1 << 52))
}

/// Decode a finite value into sign, significand, and exponent
/// offset, so the value is `significand * 2 ^ (offset - 2148)`,
/// as in the bundle definition.
fn decode_finite(bits: u64) -> (bool, u64, u64) {
    let sign = bits >> 63 != 0;
    let exponent = (bits >> 52) & 0x7ff;
    let fraction = bits & 0x000f_ffff_ffff_ffff;
    if exponent == 0 {
        (sign, fraction, 1074)
    } else {
        (sign, fraction + (1 << 52), exponent + 1073)
    }
}

/// Pack an exactly representable magnitude at exponent
/// offset `min_off` into binary64 bits with the given sign.
/// The value is the magnitude times `2 ^ (min_off - 2148)`,
/// with `min_off >= 1074`. The remainder result is exactly
/// representable, so the significand shifts below drop only
/// zero bits.
fn pack_scaled_magnitude(sign: bool, magnitude: &NatValue, min_off: u64) -> u64 {
    let sign_bit = (sign as u64) << 63;
    if magnitude.is_zero() {
        return sign_bit;
    }
    let exponent = magnitude.bits() as i64 - 1 + min_off as i64 - 2148;
    if exponent < -1022 {
        // Subnormal: the fraction field is the value in units
        // of `2 ^ -1074`, an exact left shift since
        // `min_off >= 1074`.
        let fraction = magnitude
            .shift_left(&NatValue::from(min_off - 1074))
            .expect("shift amount fits u64")
            .to_u64()
            .expect("subnormal fraction fits u64");
        return sign_bit | fraction;
    }
    let bits = magnitude.bits();
    let significand = if bits > 53 {
        magnitude
            .shift_right(&NatValue::from(bits - 53))
            .to_u64()
            .expect("53-bit significand")
    } else {
        magnitude.to_u64().expect("at most 53 bits") << (53 - bits)
    };
    sign_bit | (((exponent + 1023) as u64) << 52) | (significand - (1 << 52))
}

/// The IEEE remainder of two finite operands with a non-zero
/// denominator: align the significands, take the exact `Nat`
/// quotient and truncated remainder, and step to the next
/// multiple when twice the remainder exceeds the aligned
/// denominator, or equals it with an odd quotient (the
/// quotient rounded to nearest even), flipping the sign.
fn remainder_finite(a: u64, b: u64) -> u64 {
    let (sa, ma, xa) = decode_finite(a);
    let (_sb, mb, xb) = decode_finite(b);
    let min_off = xa.min(xb);
    let aligned_a = NatValue::from(ma)
        .shift_left(&NatValue::from(xa - min_off))
        .expect("shift amount fits u64");
    let aligned_b = NatValue::from(mb)
        .shift_left(&NatValue::from(xb - min_off))
        .expect("shift amount fits u64");
    let quotient = aligned_a.div(&aligned_b);
    let truncated = aligned_a.rem(&aligned_b);
    let twice = truncated.add(&truncated);
    let round_up =
        twice > aligned_b || (twice == aligned_b && !quotient.rem(&NatValue::from(2u64)).is_zero());
    let (sign, magnitude) = if round_up {
        (!sa, aligned_b.sub(&truncated))
    } else {
        (sa, truncated)
    };
    pack_scaled_magnitude(sign, &magnitude, min_off)
}

/// `Float.remainder`: the IEEE 754 remainder, exact with the
/// quotient rounded to nearest even, closed as division is.
/// The special cases mirror the bundle definition: a zero
/// denominator or an infinite first operand gives the
/// canonical NaN, and an infinite second operand returns
/// the first operand.
fn remainder(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Float(a), Literal::Float(b)] => {
            let (fa, fb) = (f64::from_bits(*a), f64::from_bits(*b));
            let bits = if fa.is_nan() || fb.is_nan() {
                result_bits(*a, *b, f64::NAN)
            } else if fb == 0.0 || fa.is_infinite() {
                canonical_nan(true)
            } else if fb.is_infinite() {
                *a
            } else {
                remainder_finite(*a, *b)
            };
            Some(lit_expr(bits))
        }
        _ => None,
    }
}

/// `Float.floor`: rounding toward negative infinity. A NaN
/// result is canonicalized with the operand's sign, as the
/// bundle definition specifies.
fn floor(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Float(a)] => {
            let value = f64::from_bits(*a).floor();
            let bits = if value.is_nan() {
                canonical_nan(a >> 63 != 0)
            } else {
                value.to_bits()
            };
            Some(lit_expr(bits))
        }
        _ => None,
    }
}

/// Round the exact quotient `2 ^ scale / n` to the nearest
/// integer, ties to even, for non-zero `n`. The quotient and
/// remainder come from one exact division, so the rounding
/// decision compares twice the remainder with `n` exactly.
fn round_scaled_reciprocal(scale: u64, n: &NatValue) -> NatValue {
    let numerator = NatValue::from(1u64)
        .shift_left(&NatValue::from(scale))
        .expect("scale fits u64");
    let quotient = numerator.div(n);
    let remainder = numerator.sub(&quotient.mul(n));
    let twice_remainder = remainder.mul(&NatValue::from(2u64));
    let round_up = twice_remainder > *n
        || (twice_remainder == *n && !quotient.rem(&NatValue::from(2u64)).is_zero());
    if round_up { quotient.succ() } else { quotient }
}

/// `Float.reciprocalNat`: the exact rational `1 / n` rounded
/// to binary64 nearest even, mirroring the bundle definition
/// (`Float.roundRational Bool.false 1 n 2148`, positive
/// infinity at `n = 0`). For a normal result the significand
/// is `round(2 ^ (bits + 52) / n)`, a 53-bit integer at
/// exponent `-bits` (stepping to `2 ^ 52` at the next
/// exponent when the rounding reaches `2 ^ 53`); below the
/// normal range the result is a count of smallest-subnormal
/// units, `round(2 ^ 1074 / n)`, which underflows to zero
/// past the halfway denominator `2 ^ 1075`. The definition's
/// bit-length fuel caps at 2200, past which its rounding
/// stage also yields zero for a numerator of one, so the
/// evaluator agrees with the definition at every `n`.
fn reciprocal_nat(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Nat(n)] => {
            if n.is_zero() {
                return Some(lit_expr(0x7ff0_0000_0000_0000));
            }
            let bits = n.bits();
            let result = if bits <= 1022 {
                let mut significand = round_scaled_reciprocal(bits + 52, n)
                    .to_u64()
                    .expect("53-bit significand");
                let mut exponent = -(bits as i64);
                if significand == 1 << 53 {
                    significand >>= 1;
                    exponent += 1;
                }
                ((exponent + 1023) as u64) << 52 | (significand - (1 << 52))
            } else {
                let units = round_scaled_reciprocal(1074, n)
                    .to_u64()
                    .expect("at most 2^52 subnormal units");
                if units == 1 << 52 {
                    // Rounded up to the smallest normal.
                    1 << 52
                } else {
                    units
                }
            };
            Some(lit_expr(result))
        }
        _ => None,
    }
}

fn bool_expr(value: bool) -> Arc<Expr> {
    Arc::new(Expr::const_(
        if value { "Bool.true" } else { "Bool.false" },
        vec![],
    ))
}

/// IEEE comparison semantics: every comparison with a NaN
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

/// `Float.ofInt`: the integer rounded to binary64, nearest
/// even, with a signed infinity when the magnitude is too
/// large, exactly as the bundle definition. The magnitude is
/// the absolute value read through its constructor form.
fn of_int(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::Int(value)] => Some(lit_expr(round_integer_magnitude(
            value.is_negative(),
            &value.abs().constructor_magnitude(),
        ))),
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
        name: "Float.remainder",
        eval: remainder,
    },
    PrimOp {
        name: "Float.floor",
        eval: floor,
    },
    PrimOp {
        name: "Float.reciprocalNat",
        eval: reciprocal_nat,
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
    PrimOp {
        name: "Float.ofInt",
        eval: of_int,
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
