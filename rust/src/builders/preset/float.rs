//! `Float` bundle specifications: the binary64 reference model.
//!
//! `Float` is IEEE 754 binary64 pure: every operation is closed.
//! A value is `Float.mk sign exponent fraction`, the binary64
//! fields directly: `sign` is `Bool.true` for a negative value,
//! `exponent` is the biased exponent field, and `fraction` is the
//! stored fraction field. The definitions below are the
//! specification for the accelerated operations in
//! `kernel::primitive::float`: arithmetic is computed exactly on
//! the decoded significands and rounded to nearest even, a NaN
//! result is the canonical quiet NaN with the sign of the first
//! NaN operand (negative for an invalid operation with no NaN
//! operand), and division by zero gives a signed infinity (NaN
//! for `0.0 / 0.0`), as IEEE 754 specifies. The Python deviations
//! live on `PyFloat`: `PyFloat.div` / `PyFloat.floorDiv` /
//! `PyFloat.mod` return `Result PyFloat PyException` because
//! Python raises on a zero denominator. Primitive operations
//! live only on the canonical side: `Float.floorDiv` is the
//! exact floor of the quotient, `Float.mod` the exact remainder
//! with the sign of the denominator, `Float.rem` the truncated
//! remainder, `Float.floor` rounding toward negative
//! infinity, and `Float.reciprocalNat` the exact reciprocal
//! `1 / n` of a `Nat` rounded to binary64 (positive infinity
//! at `n = 0`), all closed. `PyFloat.floorDiv` reproduces the
//! Python computation step by step (truncated remainder,
//! rounded quotient, sign adjustment, floor stage) as an
//! ordinary definition composing these operations, which can
//! differ from the exact floor rounded when the quotient
//! exceeds `2 ^ 53`; acceleration fires through the unfolding
//! on the canonical operations underneath.
//!
//! The `Float.natEqb`-style helpers are internal parts of the
//! reference model, not public operations. Public comparisons
//! (`Float.eqb` / `Float.leb` / `Float.ltb` / `Float.geb` /
//! `Float.gtb` / `Float.neqb`, with the `b` suffix used on the
//! other numeric types) are the IEEE comparisons: every
//! comparison with a NaN operand is `Bool.false` except
//! `Float.neqb`, which is `Bool.true`, and `-0.0` compares equal
//! to `0.0`. Definitional equality of literals stays bit
//! equality; the NaN and signed-zero conditions live in these
//! comparison definitions, not in definitional equality.
//!
//! Inside the model, a finite value is a significand times a power
//! of two. Exponents are carried as `Nat` values offset by 2148
//! (so the smallest exponent arising, -2148, is 0), which keeps
//! the model on `Nat` arithmetic alone.

use pyo3::prelude::*;

use std::sync::{Arc, LazyLock};

use super::helper::{bool_const, def_spec, nat_binary_bool_ty, nat_op};
use crate::ast::expr::{Expr, Literal};
use crate::ast::ops::bind;
use crate::builders::expr::spec_expr::{
    app, bool_cases_on_to, bool_ty, const_, float_cases_on_to, float_ty, fvar, lam,
    nat_cases_on_to, nat_rec_to, nat_succ, nat_ty, pi, sort_type,
};
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

const FRACTION_BITS: u64 = 52;
const HIDDEN_BIT: u64 = 1 << FRACTION_BITS;
const EXPONENT_MAX: u64 = 2047;
const CANONICAL_NAN_FRACTION: u64 = 1 << 51;

pub(crate) static FLOAT_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "Float".to_string(),
    ty: sort_type(),
    constructors: vec![(
        "Float.mk".to_string(),
        pi(
            vec![
                ("sign", bool_ty()),
                ("exponent", nat_ty()),
                ("fraction", nat_ty()),
            ],
            float_ty(),
        ),
    )],
});

fn v(name: &str) -> Expr {
    fvar(name)
}

fn call(name: &str, args: Vec<Expr>) -> Expr {
    app(const_(name), args)
}

fn nat_lit(value: u64) -> Expr {
    Expr::lit(Literal::Nat((value).into()))
}

fn let_(name: &str, ty: Expr, value: Expr, body: Expr) -> Expr {
    Expr::let_(
        name,
        Arc::new(ty),
        Arc::new(value),
        Arc::new(bind(&body, name)),
    )
}

fn if_bool(result: Expr, cond: Expr, then: Expr, otherwise: Expr) -> Expr {
    bool_cases_on_to(result, cond, then, otherwise)
}

fn bool_not(a: Expr) -> Expr {
    if_bool(bool_ty(), a, bool_const(false), bool_const(true))
}

fn bool_and(a: Expr, b: Expr) -> Expr {
    if_bool(bool_ty(), a, b, bool_const(false))
}

fn bool_or(a: Expr, b: Expr) -> Expr {
    if_bool(bool_ty(), a, bool_const(true), b)
}

fn bool_xor(a: Expr, b: Expr) -> Expr {
    if_bool(bool_ty(), a, bool_not(b.clone()), b)
}

fn bool_eqb(a: Expr, b: Expr) -> Expr {
    if_bool(bool_ty(), a, b.clone(), bool_not(b))
}

fn nat_eqb(a: Expr, b: Expr) -> Expr {
    call("Float.natEqb", vec![a, b])
}

fn nat_leb(a: Expr, b: Expr) -> Expr {
    call("Float.natLeb", vec![a, b])
}

fn nat_ltb(a: Expr, b: Expr) -> Expr {
    call("Float.natLtb", vec![a, b])
}

fn mk(sign: Expr, exponent: Expr, fraction: Expr) -> Expr {
    call("Float.mk", vec![sign, exponent, fraction])
}

fn canonical_nan(sign: Expr) -> Expr {
    mk(sign, nat_lit(EXPONENT_MAX), nat_lit(CANONICAL_NAN_FRACTION))
}

/// `n <= m` on `Nat` as a `Bool`, through `Nat.sub`: the
/// truncated difference is zero exactly when `n <= m`. Internal
/// to the reference model.
pub(crate) static FLOAT_NAT_LEB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.natLeb",
        nat_binary_bool_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_cases_on_to(
                bool_ty(),
                nat_op("Nat.sub", v("n"), v("m")),
                bool_const(true),
                lam(vec![("_", nat_ty())], bool_const(false)),
            ),
        ),
    )
});

/// Equality on `Nat` as a `Bool`. Internal to the reference
/// model.
pub(crate) static FLOAT_NAT_EQB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.natEqb",
        nat_binary_bool_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            bool_and(nat_leb(v("n"), v("m")), nat_leb(v("m"), v("n"))),
        ),
    )
});

pub(crate) static FLOAT_NAT_LTB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.natLtb",
        nat_binary_bool_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_leb(nat_succ(v("n")), v("m")),
        ),
    )
});

/// `2 ^ n`. Internal to the reference model.
pub(crate) static FLOAT_POW2_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.pow2",
        pi(vec![("n", nat_ty())], nat_ty()),
        lam(
            vec![("n", nat_ty())],
            nat_rec_to(
                lam(vec![("_", nat_ty())], nat_ty()),
                nat_lit(1),
                lam(
                    vec![("_", nat_ty()), ("ih", nat_ty())],
                    nat_op("Nat.mul", nat_lit(2), v("ih")),
                ),
                v("n"),
            ),
        ),
    )
});

/// Bit length with an explicit fuel bound, recursing on the fuel.
/// Internal to the reference model.
pub(crate) static FLOAT_BIT_LENGTH_FUEL_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.bitLengthFuel",
        pi(vec![("fuel", nat_ty()), ("n", nat_ty())], nat_ty()),
        lam(
            vec![("fuel", nat_ty())],
            nat_rec_to(
                lam(vec![("_", nat_ty())], pi(vec![("_", nat_ty())], nat_ty())),
                lam(vec![("_", nat_ty())], nat_lit(0)),
                lam(
                    vec![
                        ("fuel", nat_ty()),
                        ("ih", pi(vec![("_", nat_ty())], nat_ty())),
                        ("n", nat_ty()),
                    ],
                    if_bool(
                        nat_ty(),
                        nat_eqb(v("n"), nat_lit(0)),
                        nat_lit(0),
                        nat_succ(app(v("ih"), vec![nat_op("Nat.div", v("n"), nat_lit(2))])),
                    ),
                ),
                v("fuel"),
            ),
        ),
    )
});

/// Bit length of a magnitude arising in the reference model. The
/// fuel covers every magnitude the operations below construct:
/// aligned significands stay below 2^2100, so 2200 steps of
/// fuel are enough.
pub(crate) static FLOAT_BIT_LENGTH_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.bitLength",
        pi(vec![("n", nat_ty())], nat_ty()),
        lam(
            vec![("n", nat_ty())],
            call("Float.bitLengthFuel", vec![nat_lit(2200), v("n")]),
        ),
    )
});

/// The smaller of two `Nat` values. Internal to the reference
/// model.
pub(crate) static FLOAT_NAT_MIN_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.natMin",
        pi(vec![("n", nat_ty()), ("m", nat_ty())], nat_ty()),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            if_bool(nat_ty(), nat_leb(v("n"), v("m")), v("n"), v("m")),
        ),
    )
});

/// The larger of two `Nat` values. Internal to the reference
/// model.
pub(crate) static FLOAT_NAT_MAX_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.natMax",
        pi(vec![("n", nat_ty()), ("m", nat_ty())], nat_ty()),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            if_bool(nat_ty(), nat_leb(v("n"), v("m")), v("m"), v("n")),
        ),
    )
});

/// Pack a rounded significand `m` at ulp exponent offset `tOff`
/// (the ulp is `2 ^ (tOff - 2148)`) into a `Float`. `m` is at
/// most `2 ^ 53`; overflow becomes an infinity.
pub(crate) static FLOAT_PACK_ROUNDED_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let rounded_up = nat_eqb(v("m"), nat_lit(2 * HIDDEN_BIT));
    let m2 = if_bool(nat_ty(), v("roundedUp"), nat_lit(HIDDEN_BIT), v("m"));
    let t2 = if_bool(nat_ty(), v("roundedUp"), nat_succ(v("tOff")), v("tOff"));
    // Exponent field for a normal result: (tOff - 2148) + 1075.
    let field = nat_op("Nat.sub", v("t2"), nat_lit(1073));
    let body = if_bool(
        float_ty(),
        nat_eqb(v("m"), nat_lit(0)),
        mk(v("sign"), nat_lit(0), nat_lit(0)),
        if_bool(
            float_ty(),
            nat_ltb(v("m2"), nat_lit(HIDDEN_BIT)),
            mk(v("sign"), nat_lit(0), v("m2")),
            if_bool(
                float_ty(),
                nat_leb(nat_lit(EXPONENT_MAX), v("field")),
                mk(v("sign"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                mk(
                    v("sign"),
                    v("field"),
                    nat_op("Nat.sub", v("m2"), nat_lit(HIDDEN_BIT)),
                ),
            ),
        ),
    );
    def_spec(
        "Float.packRounded",
        pi(
            vec![("sign", bool_ty()), ("m", nat_ty()), ("tOff", nat_ty())],
            float_ty(),
        ),
        lam(
            vec![("sign", bool_ty()), ("m", nat_ty()), ("tOff", nat_ty())],
            let_(
                "roundedUp",
                bool_ty(),
                rounded_up,
                let_(
                    "m2",
                    nat_ty(),
                    m2,
                    let_("t2", nat_ty(), t2, let_("field", nat_ty(), field, body)),
                ),
            ),
        ),
    )
});

/// Round the exact value `num / den * 2 ^ (eOff - 2148)` (with the
/// given sign) to binary64, nearest even. `den` must be non-zero.
/// The stages below pass computed values as arguments so each is
/// computed once; a chain of `let` bindings would substitute the
/// bound term at every use.
pub(crate) static FLOAT_ROUND_RATIONAL_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.roundRational",
        pi(
            vec![
                ("sign", bool_ty()),
                ("num", nat_ty()),
                ("den", nat_ty()),
                ("eOff", nat_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sign", bool_ty()),
                ("num", nat_ty()),
                ("den", nat_ty()),
                ("eOff", nat_ty()),
            ],
            if_bool(
                float_ty(),
                nat_eqb(v("num"), nat_lit(0)),
                mk(v("sign"), nat_lit(0), nat_lit(0)),
                call(
                    "Float.roundWithBitLengths",
                    vec![
                        v("sign"),
                        v("num"),
                        v("den"),
                        v("eOff"),
                        call("Float.bitLength", vec![v("num")]),
                        call("Float.bitLength", vec![v("den")]),
                    ],
                ),
            ),
        ),
    )
});

/// Rounding stage: from the bit lengths, find the binary exponent
/// offset `qOff` with the value in `[2 ^ (qOff - 2148), 2 ^ (qOff
/// - 2147))`.
pub(crate) static FLOAT_ROUND_WITH_BIT_LENGTHS_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| {
        let q0 = nat_op(
            "Nat.sub",
            nat_op("Nat.add", v("eOff"), v("blNum")),
            v("blDen"),
        );
        // Whether num / den >= 2 ^ (blNum - blDen).
        let ge = if_bool(
            bool_ty(),
            nat_leb(v("blDen"), v("blNum")),
            nat_leb(
                nat_op(
                    "Nat.mul",
                    v("den"),
                    call(
                        "Float.pow2",
                        vec![nat_op("Nat.sub", v("blNum"), v("blDen"))],
                    ),
                ),
                v("num"),
            ),
            nat_leb(
                v("den"),
                nat_op(
                    "Nat.mul",
                    v("num"),
                    call(
                        "Float.pow2",
                        vec![nat_op("Nat.sub", v("blDen"), v("blNum"))],
                    ),
                ),
            ),
        );
        let q = if_bool(
            nat_ty(),
            v("ge"),
            v("q0"),
            nat_op("Nat.sub", v("q0"), nat_lit(1)),
        );
        def_spec(
            "Float.roundWithBitLengths",
            pi(
                vec![
                    ("sign", bool_ty()),
                    ("num", nat_ty()),
                    ("den", nat_ty()),
                    ("eOff", nat_ty()),
                    ("blNum", nat_ty()),
                    ("blDen", nat_ty()),
                ],
                float_ty(),
            ),
            lam(
                vec![
                    ("sign", bool_ty()),
                    ("num", nat_ty()),
                    ("den", nat_ty()),
                    ("eOff", nat_ty()),
                    ("blNum", nat_ty()),
                    ("blDen", nat_ty()),
                ],
                let_(
                    "q0",
                    nat_ty(),
                    q0,
                    let_(
                        "ge",
                        bool_ty(),
                        ge,
                        call(
                            "Float.roundWithExponent",
                            vec![v("sign"), v("num"), v("den"), v("eOff"), q],
                        ),
                    ),
                ),
            ),
        )
    });

/// Rounding stage: from the binary exponent offset, find the ulp
/// exponent offset `max(qOff - 52, 1074)`.
pub(crate) static FLOAT_ROUND_WITH_EXPONENT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.roundWithExponent",
        pi(
            vec![
                ("sign", bool_ty()),
                ("num", nat_ty()),
                ("den", nat_ty()),
                ("eOff", nat_ty()),
                ("qOff", nat_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sign", bool_ty()),
                ("num", nat_ty()),
                ("den", nat_ty()),
                ("eOff", nat_ty()),
                ("qOff", nat_ty()),
            ],
            call(
                "Float.roundWithUlp",
                vec![
                    v("sign"),
                    v("num"),
                    v("den"),
                    v("eOff"),
                    call(
                        "Float.natMax",
                        vec![
                            nat_op("Nat.sub", v("qOff"), nat_lit(FRACTION_BITS)),
                            nat_lit(1074),
                        ],
                    ),
                ],
            ),
        ),
    )
});

/// Rounding stage: scale the exact value by `2 ^ (2148 - tOff)`.
pub(crate) static FLOAT_ROUND_WITH_ULP_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let scaled = if_bool(
        float_ty(),
        nat_leb(v("tOff"), v("eOff")),
        call(
            "Float.roundScaled",
            vec![
                v("sign"),
                nat_op(
                    "Nat.mul",
                    v("num"),
                    call("Float.pow2", vec![nat_op("Nat.sub", v("eOff"), v("tOff"))]),
                ),
                v("den"),
                v("tOff"),
            ],
        ),
        call(
            "Float.roundScaled",
            vec![
                v("sign"),
                v("num"),
                nat_op(
                    "Nat.mul",
                    v("den"),
                    call("Float.pow2", vec![nat_op("Nat.sub", v("tOff"), v("eOff"))]),
                ),
                v("tOff"),
            ],
        ),
    );
    def_spec(
        "Float.roundWithUlp",
        pi(
            vec![
                ("sign", bool_ty()),
                ("num", nat_ty()),
                ("den", nat_ty()),
                ("eOff", nat_ty()),
                ("tOff", nat_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sign", bool_ty()),
                ("num", nat_ty()),
                ("den", nat_ty()),
                ("eOff", nat_ty()),
                ("tOff", nat_ty()),
            ],
            scaled,
        ),
    )
});

/// Rounding stage: divide the scaled value.
pub(crate) static FLOAT_ROUND_SCALED_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.roundScaled",
        pi(
            vec![
                ("sign", bool_ty()),
                ("num", nat_ty()),
                ("den", nat_ty()),
                ("tOff", nat_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sign", bool_ty()),
                ("num", nat_ty()),
                ("den", nat_ty()),
                ("tOff", nat_ty()),
            ],
            call(
                "Float.roundQuotient",
                vec![
                    v("sign"),
                    nat_op("Nat.div", v("num"), v("den")),
                    nat_op("Nat.mod", v("num"), v("den")),
                    v("den"),
                    v("tOff"),
                ],
            ),
        ),
    )
});

/// Rounding stage: round the quotient to nearest even and pack.
pub(crate) static FLOAT_ROUND_QUOTIENT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let twice_rem = nat_op("Nat.mul", nat_lit(2), v("rem"));
    let round_up = bool_or(
        nat_ltb(v("den"), v("twiceRem")),
        bool_and(
            nat_eqb(v("den"), v("twiceRem")),
            nat_eqb(nat_op("Nat.mod", v("quot"), nat_lit(2)), nat_lit(1)),
        ),
    );
    let m = if_bool(nat_ty(), v("roundUp"), nat_succ(v("quot")), v("quot"));
    def_spec(
        "Float.roundQuotient",
        pi(
            vec![
                ("sign", bool_ty()),
                ("quot", nat_ty()),
                ("rem", nat_ty()),
                ("den", nat_ty()),
                ("tOff", nat_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sign", bool_ty()),
                ("quot", nat_ty()),
                ("rem", nat_ty()),
                ("den", nat_ty()),
                ("tOff", nat_ty()),
            ],
            let_(
                "twiceRem",
                nat_ty(),
                twice_rem,
                let_(
                    "roundUp",
                    bool_ty(),
                    round_up,
                    call("Float.packRounded", vec![v("sign"), m, v("tOff")]),
                ),
            ),
        ),
    )
});

fn is_nan(exponent: &str, fraction: &str) -> Expr {
    bool_and(
        nat_eqb(v(exponent), nat_lit(EXPONENT_MAX)),
        bool_not(nat_eqb(v(fraction), nat_lit(0))),
    )
}

fn is_infinite(exponent: &str, fraction: &str) -> Expr {
    bool_and(
        nat_eqb(v(exponent), nat_lit(EXPONENT_MAX)),
        nat_eqb(v(fraction), nat_lit(0)),
    )
}

fn is_zero(exponent: &str, fraction: &str) -> Expr {
    bool_and(
        nat_eqb(v(exponent), nat_lit(0)),
        nat_eqb(v(fraction), nat_lit(0)),
    )
}

/// The significand of a finite value: the fraction field, with the
/// hidden bit restored for a normal value.
fn significand(exponent: &str, fraction: &str) -> Expr {
    if_bool(
        nat_ty(),
        nat_eqb(v(exponent), nat_lit(0)),
        v(fraction),
        nat_op("Nat.add", nat_lit(HIDDEN_BIT), v(fraction)),
    )
}

/// The exponent offset of a finite value, so the value is
/// `significand * 2 ^ (offset - 2148)`.
fn exponent_offset(exponent: &str) -> Expr {
    if_bool(
        nat_ty(),
        nat_eqb(v(exponent), nat_lit(0)),
        nat_lit(1074),
        nat_op("Nat.add", v(exponent), nat_lit(1073)),
    )
}

/// Decode both operands and bind the classification, significand,
/// and exponent offset of each around `body`. The second sign is
/// bound as `sbEff`, already flipped for subtraction when
/// `flip_second` is set, except that a NaN operand keeps its own
/// sign for the canonical NaN result.
fn decode_binary(flip_second: bool, body: Expr) -> Expr {
    let sb_eff = if flip_second {
        if_bool(bool_ty(), v("nanB"), v("sb"), bool_not(v("sb")))
    } else {
        v("sb")
    };
    let bindings: Vec<(&str, Expr, Expr)> = vec![
        ("nanA", bool_ty(), is_nan("ea", "fa")),
        ("nanB", bool_ty(), is_nan("eb", "fb")),
        ("infA", bool_ty(), is_infinite("ea", "fa")),
        ("infB", bool_ty(), is_infinite("eb", "fb")),
        ("zeroA", bool_ty(), is_zero("ea", "fa")),
        ("zeroB", bool_ty(), is_zero("eb", "fb")),
        ("ma", nat_ty(), significand("ea", "fa")),
        ("mb", nat_ty(), significand("eb", "fb")),
        ("xaOff", nat_ty(), exponent_offset("ea")),
        ("xbOff", nat_ty(), exponent_offset("eb")),
        ("sbEff", bool_ty(), sb_eff),
    ];
    bindings
        .into_iter()
        .rev()
        .fold(body, |body, (name, ty, value)| let_(name, ty, value, body))
}

/// A binary operation definition: destructure both operands, then
/// evaluate `body` with the decoded bindings in scope.
fn binary_op(name: &str, flip_second: bool, body: Expr) -> DefinitionSpec {
    let destructure = |major: &str, binders: Vec<(&'static str, Expr)>, inner: Expr| {
        float_cases_on_to(float_ty(), v(major), lam(binders, inner))
    };
    def_spec(
        name,
        pi(vec![("a", float_ty()), ("b", float_ty())], float_ty()),
        lam(
            vec![("a", float_ty()), ("b", float_ty())],
            destructure(
                "a",
                vec![("sa", bool_ty()), ("ea", nat_ty()), ("fa", nat_ty())],
                destructure(
                    "b",
                    vec![("sb", bool_ty()), ("eb", nat_ty()), ("fb", nat_ty())],
                    decode_binary(flip_second, body),
                ),
            ),
        ),
    )
}

/// The finite case of addition (and subtraction, through the
/// flipped second sign): align the significands to the smaller
/// exponent. A separate declaration so the decoded significands
/// and exponents are passed as arguments and computed once.
pub(crate) static FLOAT_ADD_FINITE_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let min_off = call("Float.natMin", vec![v("xaOff"), v("xbOff")]);
    let ma_aligned = nat_op(
        "Nat.mul",
        v("ma"),
        call(
            "Float.pow2",
            vec![nat_op("Nat.sub", v("xaOff"), v("minOff"))],
        ),
    );
    let mb_aligned = nat_op(
        "Nat.mul",
        v("mb"),
        call(
            "Float.pow2",
            vec![nat_op("Nat.sub", v("xbOff"), v("minOff"))],
        ),
    );
    def_spec(
        "Float.addFinite",
        pi(
            vec![
                ("sa", bool_ty()),
                ("sbEff", bool_ty()),
                ("ma", nat_ty()),
                ("mb", nat_ty()),
                ("xaOff", nat_ty()),
                ("xbOff", nat_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sa", bool_ty()),
                ("sbEff", bool_ty()),
                ("ma", nat_ty()),
                ("mb", nat_ty()),
                ("xaOff", nat_ty()),
                ("xbOff", nat_ty()),
            ],
            let_(
                "minOff",
                nat_ty(),
                min_off,
                call(
                    "Float.addAligned",
                    vec![v("sa"), v("sbEff"), ma_aligned, mb_aligned, v("minOff")],
                ),
            ),
        ),
    )
});

/// Addition stage: add or subtract the aligned magnitudes and
/// round. Exact cancellation is positive zero, except that
/// -0 + -0 (same sign) stays negative.
pub(crate) static FLOAT_ADD_ALIGNED_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let same_sign = bool_eqb(v("sa"), v("sbEff"));
    let magnitude = if_bool(
        nat_ty(),
        v("sameSign"),
        nat_op("Nat.add", v("maAligned"), v("mbAligned")),
        if_bool(
            nat_ty(),
            nat_leb(v("mbAligned"), v("maAligned")),
            nat_op("Nat.sub", v("maAligned"), v("mbAligned")),
            nat_op("Nat.sub", v("mbAligned"), v("maAligned")),
        ),
    );
    let sign = if_bool(
        bool_ty(),
        v("sameSign"),
        v("sa"),
        if_bool(
            bool_ty(),
            nat_ltb(v("mbAligned"), v("maAligned")),
            v("sa"),
            if_bool(
                bool_ty(),
                nat_ltb(v("maAligned"), v("mbAligned")),
                v("sbEff"),
                bool_const(false),
            ),
        ),
    );
    def_spec(
        "Float.addAligned",
        pi(
            vec![
                ("sa", bool_ty()),
                ("sbEff", bool_ty()),
                ("maAligned", nat_ty()),
                ("mbAligned", nat_ty()),
                ("minOff", nat_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sa", bool_ty()),
                ("sbEff", bool_ty()),
                ("maAligned", nat_ty()),
                ("mbAligned", nat_ty()),
                ("minOff", nat_ty()),
            ],
            let_(
                "sameSign",
                bool_ty(),
                same_sign,
                call(
                    "Float.roundRational",
                    vec![sign, magnitude, nat_lit(1), v("minOff")],
                ),
            ),
        ),
    )
});

fn add_finite() -> Expr {
    call(
        "Float.addFinite",
        vec![
            v("sa"),
            v("sbEff"),
            v("ma"),
            v("mb"),
            v("xaOff"),
            v("xbOff"),
        ],
    )
}

fn add_body() -> Expr {
    if_bool(
        float_ty(),
        v("nanA"),
        canonical_nan(v("sa")),
        if_bool(
            float_ty(),
            v("nanB"),
            canonical_nan(v("sb")),
            if_bool(
                float_ty(),
                v("infA"),
                if_bool(
                    float_ty(),
                    bool_and(v("infB"), bool_not(bool_eqb(v("sa"), v("sbEff")))),
                    canonical_nan(bool_const(true)),
                    mk(v("sa"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                ),
                if_bool(
                    float_ty(),
                    v("infB"),
                    mk(v("sbEff"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                    add_finite(),
                ),
            ),
        ),
    )
}

pub(crate) static FLOAT_ADD_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| binary_op("Float.add", false, add_body()));

pub(crate) static FLOAT_SUB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| binary_op("Float.sub", true, add_body()));

pub(crate) static FLOAT_MUL_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let sign = bool_xor(v("sa"), v("sb"));
    let finite = call(
        "Float.roundRational",
        vec![
            v("sign"),
            nat_op("Nat.mul", v("ma"), v("mb")),
            nat_lit(1),
            nat_op(
                "Nat.sub",
                nat_op("Nat.add", v("xaOff"), v("xbOff")),
                nat_lit(2148),
            ),
        ],
    );
    let body = if_bool(
        float_ty(),
        v("nanA"),
        canonical_nan(v("sa")),
        if_bool(
            float_ty(),
            v("nanB"),
            canonical_nan(v("sb")),
            if_bool(
                float_ty(),
                bool_or(v("infA"), v("infB")),
                if_bool(
                    float_ty(),
                    bool_or(v("zeroA"), v("zeroB")),
                    canonical_nan(bool_const(true)),
                    mk(v("sign"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                ),
                finite,
            ),
        ),
    );
    binary_op("Float.mul", false, let_("sign", bool_ty(), sign, body))
});

/// Remainder stage: `alignedA` / `alignedB` are the operand
/// magnitudes aligned to the smaller exponent offset `minOff`,
/// so the exact remainder magnitude is
/// `Nat.mod alignedA alignedB` at that offset. With `adjust`
/// false this is the truncated remainder (sign of the first
/// operand); with `adjust` true the sign follows the second
/// operand, as Python `%` requires. The result is exactly
/// representable, so the rounding in `Float.roundRational` does
/// not change it. Internal to the reference model.
pub(crate) static FLOAT_REMAINDER_ALIGNED_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let r = nat_op("Nat.mod", v("alignedA"), v("alignedB"));
    let adjust_magnitude = bool_and(
        v("adjust"),
        bool_and(
            bool_not(bool_eqb(v("sa"), v("sb"))),
            bool_not(nat_eqb(v("r"), nat_lit(0))),
        ),
    );
    let magnitude = if_bool(
        nat_ty(),
        adjust_magnitude,
        nat_op("Nat.sub", v("alignedB"), v("r")),
        v("r"),
    );
    let sign = if_bool(bool_ty(), v("adjust"), v("sb"), v("sa"));
    def_spec(
        "Float.remainderAligned",
        pi(
            vec![
                ("sa", bool_ty()),
                ("sb", bool_ty()),
                ("alignedA", nat_ty()),
                ("alignedB", nat_ty()),
                ("minOff", nat_ty()),
                ("adjust", bool_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sa", bool_ty()),
                ("sb", bool_ty()),
                ("alignedA", nat_ty()),
                ("alignedB", nat_ty()),
                ("minOff", nat_ty()),
                ("adjust", bool_ty()),
            ],
            let_(
                "r",
                nat_ty(),
                r,
                call(
                    "Float.roundRational",
                    vec![sign, magnitude, nat_lit(1), v("minOff")],
                ),
            ),
        ),
    )
});

/// Remainder of two finite operands: align the significands to
/// the smaller exponent offset and take the exact remainder.
/// The second operand must be non-zero. Internal to the
/// reference model.
pub(crate) static FLOAT_REMAINDER_FINITE_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let min_off = call("Float.natMin", vec![v("xaOff"), v("xbOff")]);
    let aligned_a = nat_op(
        "Nat.mul",
        v("ma"),
        call(
            "Float.pow2",
            vec![nat_op("Nat.sub", v("xaOff"), v("minOff"))],
        ),
    );
    let aligned_b = nat_op(
        "Nat.mul",
        v("mb"),
        call(
            "Float.pow2",
            vec![nat_op("Nat.sub", v("xbOff"), v("minOff"))],
        ),
    );
    def_spec(
        "Float.remainderFinite",
        pi(
            vec![
                ("sa", bool_ty()),
                ("sb", bool_ty()),
                ("ma", nat_ty()),
                ("mb", nat_ty()),
                ("xaOff", nat_ty()),
                ("xbOff", nat_ty()),
                ("adjust", bool_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sa", bool_ty()),
                ("sb", bool_ty()),
                ("ma", nat_ty()),
                ("mb", nat_ty()),
                ("xaOff", nat_ty()),
                ("xbOff", nat_ty()),
                ("adjust", bool_ty()),
            ],
            let_(
                "minOff",
                nat_ty(),
                min_off,
                call(
                    "Float.remainderAligned",
                    vec![
                        v("sa"),
                        v("sb"),
                        aligned_a,
                        aligned_b,
                        v("minOff"),
                        v("adjust"),
                    ],
                ),
            ),
        ),
    )
});

fn remainder_finite(adjust: bool) -> Expr {
    call(
        "Float.remainderFinite",
        vec![
            v("sa"),
            v("sb"),
            v("ma"),
            v("mb"),
            v("xaOff"),
            v("xbOff"),
            bool_const(adjust),
        ],
    )
}

/// The truncated remainder `Float.rem`: exact, with the sign
/// of the first operand. A zero denominator or an infinite
/// first operand gives the canonical NaN; an infinite second
/// operand returns the first operand.
pub(crate) static FLOAT_REM_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let body = if_bool(
        float_ty(),
        v("nanA"),
        canonical_nan(v("sa")),
        if_bool(
            float_ty(),
            v("nanB"),
            canonical_nan(v("sb")),
            if_bool(
                float_ty(),
                bool_or(v("infA"), v("zeroB")),
                canonical_nan(bool_const(true)),
                if_bool(
                    float_ty(),
                    v("infB"),
                    mk(v("sa"), v("ea"), v("fa")),
                    remainder_finite(false),
                ),
            ),
        ),
    );
    binary_op("Float.rem", false, body)
});

/// IEEE 754 division: closed, with a signed infinity for a
/// non-zero numerator over a zero denominator and NaN for
/// `0.0 / 0.0`. The Python reading, which raises on a zero
/// denominator, is `PyFloat.div`.
pub(crate) static FLOAT_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let sign = bool_xor(v("sa"), v("sb"));
    let finite = call(
        "Float.roundRational",
        vec![
            v("sign"),
            v("ma"),
            v("mb"),
            nat_op(
                "Nat.sub",
                nat_op("Nat.add", v("xaOff"), nat_lit(2148)),
                v("xbOff"),
            ),
        ],
    );
    let body = if_bool(
        float_ty(),
        v("nanA"),
        canonical_nan(v("sa")),
        if_bool(
            float_ty(),
            v("nanB"),
            canonical_nan(v("sb")),
            if_bool(
                float_ty(),
                v("zeroB"),
                if_bool(
                    float_ty(),
                    v("zeroA"),
                    canonical_nan(bool_const(true)),
                    mk(v("sign"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                ),
                if_bool(
                    float_ty(),
                    v("infA"),
                    if_bool(
                        float_ty(),
                        v("infB"),
                        canonical_nan(bool_const(true)),
                        mk(v("sign"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                    ),
                    if_bool(
                        float_ty(),
                        v("infB"),
                        mk(v("sign"), nat_lit(0), nat_lit(0)),
                        finite,
                    ),
                ),
            ),
        ),
    );
    binary_op("Float.div", false, let_("sign", bool_ty(), sign, body))
});

fn float_const(sign: bool, exponent: u64, fraction: u64) -> Expr {
    mk(bool_const(sign), nat_lit(exponent), nat_lit(fraction))
}

/// `Float.floor`: rounding toward negative infinity. NaN gives
/// the canonical NaN with the operand's sign, an infinity and a
/// zero pass through with their sign, and a finite non-zero
/// value below one in magnitude floors to `0` or `-1`.
pub(crate) static FLOAT_FLOOR_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    // From the fields: at or above `2 ^ 52` the value is
    // already an integer; between one and `2 ^ 52`, truncate
    // the fraction bits below the integer place, rounding the
    // magnitude up for a negative value with a dropped part.
    let unit = call(
        "Float.pow2",
        vec![nat_op("Nat.sub", nat_lit(1075), v("ea"))],
    );
    let kept = nat_op("Nat.mul", nat_op("Nat.div", v("fa"), v("unit")), v("unit"));
    let dropped = nat_op("Nat.sub", v("fa"), v("kept"));
    let ceil_fraction = nat_op("Nat.add", v("kept"), v("unit"));
    let truncated = if_bool(
        float_ty(),
        bool_and(v("sa"), bool_not(nat_eqb(v("dropped"), nat_lit(0)))),
        if_bool(
            float_ty(),
            nat_eqb(v("ceilFraction"), nat_lit(HIDDEN_BIT)),
            mk(v("sa"), nat_succ(v("ea")), nat_lit(0)),
            mk(v("sa"), v("ea"), v("ceilFraction")),
        ),
        mk(v("sa"), v("ea"), v("kept")),
    );
    let finite = if_bool(
        float_ty(),
        nat_ltb(v("ea"), nat_lit(1023)),
        if_bool(
            float_ty(),
            v("sa"),
            float_const(true, 1023, 0),
            float_const(false, 0, 0),
        ),
        if_bool(
            float_ty(),
            nat_leb(nat_lit(1075), v("ea")),
            mk(v("sa"), v("ea"), v("fa")),
            let_(
                "unit",
                nat_ty(),
                unit,
                let_(
                    "kept",
                    nat_ty(),
                    kept,
                    let_(
                        "dropped",
                        nat_ty(),
                        dropped,
                        let_("ceilFraction", nat_ty(), ceil_fraction, truncated),
                    ),
                ),
            ),
        ),
    );
    let body = if_bool(
        float_ty(),
        nat_eqb(v("ea"), nat_lit(EXPONENT_MAX)),
        if_bool(
            float_ty(),
            nat_eqb(v("fa"), nat_lit(0)),
            mk(v("sa"), v("ea"), v("fa")),
            canonical_nan(v("sa")),
        ),
        if_bool(
            float_ty(),
            is_zero("ea", "fa"),
            mk(v("sa"), nat_lit(0), nat_lit(0)),
            finite,
        ),
    );
    unary_op("Float.floor", body)
});

/// `Float.reciprocalNat`: the exact rational `1 / n` rounded
/// to binary64 nearest even, closed as division is: `n = 0`
/// gives positive infinity, and a large `n` gives a subnormal
/// result or positive zero by underflow. This is the
/// canonical operation the negative-exponent side of
/// `PyInt.pow` composes (over `Nat.pow`, with `Float.neg`
/// for the sign); it is not a general `Float` power and not
/// a general integer-to-`Float` conversion. The definition
/// is the reference model's rounding stage at scale one,
/// `Float.roundRational Bool.false 1 n 2148`. It is
/// primitive, with an evaluator mirroring this definition,
/// because unfolding the rounding stage on a literal
/// denominator recurses through the bit-length and power-of-
/// two stages to a depth past the kernel WHNF limit in the
/// subnormal range, where the accelerated operations on
/// `Float` literals never unfold their definitions.
pub(crate) static FLOAT_RECIPROCAL_NAT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.reciprocalNat",
        pi(vec![("n", nat_ty())], float_ty()),
        lam(
            vec![("n", nat_ty())],
            if_bool(
                float_ty(),
                nat_eqb(v("n"), nat_lit(0)),
                mk(bool_const(false), nat_lit(EXPONENT_MAX), nat_lit(0)),
                call(
                    "Float.roundRational",
                    vec![bool_const(false), nat_lit(1), v("n"), nat_lit(2148)],
                ),
            ),
        ),
    )
});

/// Floor-division stage: `alignedA` / `alignedB` are the operand
/// magnitudes aligned to a common exponent offset, so the exact
/// quotient magnitude is their `Nat` quotient, stepped up when
/// the signs differ and a remainder is left. The integer result
/// is rounded to binary64 (nearest even, overflow to an
/// infinity); a zero result takes the sign of the quotient.
/// Internal to the reference model.
pub(crate) static FLOAT_FLOOR_DIV_ALIGNED_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let adjust = bool_and(
        bool_not(bool_eqb(v("sa"), v("sb"))),
        bool_not(nat_eqb(
            nat_op("Nat.mod", v("alignedA"), v("alignedB")),
            nat_lit(0),
        )),
    );
    let magnitude = if_bool(
        nat_ty(),
        adjust,
        nat_succ(nat_op("Nat.div", v("alignedA"), v("alignedB"))),
        nat_op("Nat.div", v("alignedA"), v("alignedB")),
    );
    def_spec(
        "Float.floorDivAligned",
        pi(
            vec![
                ("sa", bool_ty()),
                ("sb", bool_ty()),
                ("alignedA", nat_ty()),
                ("alignedB", nat_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sa", bool_ty()),
                ("sb", bool_ty()),
                ("alignedA", nat_ty()),
                ("alignedB", nat_ty()),
            ],
            call(
                "Float.roundRational",
                vec![
                    bool_xor(v("sa"), v("sb")),
                    magnitude,
                    nat_lit(1),
                    nat_lit(2148),
                ],
            ),
        ),
    )
});

/// Exact floor division of two finite operands: align the
/// significands to the smaller exponent offset and take the
/// exact quotient floor. The second operand must be non-zero.
/// Internal to the reference model.
pub(crate) static FLOAT_FLOOR_DIV_FINITE_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let min_off = call("Float.natMin", vec![v("xaOff"), v("xbOff")]);
    let aligned_a = nat_op(
        "Nat.mul",
        v("ma"),
        call(
            "Float.pow2",
            vec![nat_op("Nat.sub", v("xaOff"), v("minOff"))],
        ),
    );
    let aligned_b = nat_op(
        "Nat.mul",
        v("mb"),
        call(
            "Float.pow2",
            vec![nat_op("Nat.sub", v("xbOff"), v("minOff"))],
        ),
    );
    def_spec(
        "Float.floorDivFinite",
        pi(
            vec![
                ("sa", bool_ty()),
                ("sb", bool_ty()),
                ("ma", nat_ty()),
                ("mb", nat_ty()),
                ("xaOff", nat_ty()),
                ("xbOff", nat_ty()),
            ],
            float_ty(),
        ),
        lam(
            vec![
                ("sa", bool_ty()),
                ("sb", bool_ty()),
                ("ma", nat_ty()),
                ("mb", nat_ty()),
                ("xaOff", nat_ty()),
                ("xbOff", nat_ty()),
            ],
            let_(
                "minOff",
                nat_ty(),
                min_off,
                call(
                    "Float.floorDivAligned",
                    vec![v("sa"), v("sb"), aligned_a, aligned_b],
                ),
            ),
        ),
    )
});

/// `Float.floorDiv`: the exact floor of the quotient, rounded
/// to binary64, closed as IEEE division is: a non-zero operand
/// over a zero denominator gives a signed infinity, `0.0` over
/// `0.0` and an infinity over an infinity give the canonical
/// NaN, an infinite first operand over a finite one gives a
/// signed infinity, and a finite first operand over an infinite
/// one gives a signed zero when the signs agree (or the first
/// operand is zero) and `-1` when they differ. A zero result
/// takes the sign of the quotient. The Python reading, which
/// raises on a zero denominator and follows the Python
/// computation step by step, is `PyFloat.floorDiv`.
pub(crate) static FLOAT_FLOOR_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let sign = bool_xor(v("sa"), v("sb"));
    let body = if_bool(
        float_ty(),
        v("nanA"),
        canonical_nan(v("sa")),
        if_bool(
            float_ty(),
            v("nanB"),
            canonical_nan(v("sb")),
            if_bool(
                float_ty(),
                v("zeroB"),
                if_bool(
                    float_ty(),
                    v("zeroA"),
                    canonical_nan(bool_const(true)),
                    mk(v("sign"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                ),
                if_bool(
                    float_ty(),
                    v("infA"),
                    if_bool(
                        float_ty(),
                        v("infB"),
                        canonical_nan(bool_const(true)),
                        mk(v("sign"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                    ),
                    if_bool(
                        float_ty(),
                        v("infB"),
                        if_bool(
                            float_ty(),
                            bool_or(v("zeroA"), bool_eqb(v("sa"), v("sb"))),
                            mk(v("sign"), nat_lit(0), nat_lit(0)),
                            float_const(true, 1023, 0),
                        ),
                        call(
                            "Float.floorDivFinite",
                            vec![v("sa"), v("sb"), v("ma"), v("mb"), v("xaOff"), v("xbOff")],
                        ),
                    ),
                ),
            ),
        ),
    );
    binary_op("Float.floorDiv", false, let_("sign", bool_ty(), sign, body))
});

/// `Float.mod`: the exact remainder with the sign of the second
/// operand (a zero result takes that sign too), closed: a zero
/// denominator or an infinite first operand gives the canonical
/// NaN, and an infinite second operand gives the first operand
/// when the signs agree (a signed zero for a zero first
/// operand) and an infinity with the second operand's sign when
/// they differ. The Python reading, which raises on a zero
/// denominator, is `PyFloat.mod`.
pub(crate) static FLOAT_MOD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let body = if_bool(
        float_ty(),
        v("zeroB"),
        if_bool(
            float_ty(),
            bool_or(v("nanA"), v("nanB")),
            if_bool(
                float_ty(),
                v("nanA"),
                canonical_nan(v("sa")),
                canonical_nan(v("sb")),
            ),
            canonical_nan(bool_const(true)),
        ),
        if_bool(
            float_ty(),
            v("nanA"),
            canonical_nan(v("sa")),
            if_bool(
                float_ty(),
                v("nanB"),
                canonical_nan(v("sb")),
                if_bool(
                    float_ty(),
                    v("infA"),
                    canonical_nan(bool_const(true)),
                    if_bool(
                        float_ty(),
                        v("infB"),
                        if_bool(
                            float_ty(),
                            v("zeroA"),
                            mk(v("sb"), nat_lit(0), nat_lit(0)),
                            if_bool(
                                float_ty(),
                                bool_eqb(v("sa"), v("sb")),
                                mk(v("sa"), v("ea"), v("fa")),
                                mk(v("sb"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                            ),
                        ),
                        remainder_finite(true),
                    ),
                ),
            ),
        ),
    );
    binary_op("Float.mod", false, body)
});

/// A comparison definition: destructure both operands, then
/// evaluate `body` with the decoded bindings in scope.
fn compare_op(name: &str, body: Expr) -> DefinitionSpec {
    let destructure = |major: &str, binders: Vec<(&'static str, Expr)>, inner: Expr| {
        float_cases_on_to(bool_ty(), v(major), lam(binders, inner))
    };
    def_spec(
        name,
        pi(vec![("a", float_ty()), ("b", float_ty())], bool_ty()),
        lam(
            vec![("a", float_ty()), ("b", float_ty())],
            destructure(
                "a",
                vec![("sa", bool_ty()), ("ea", nat_ty()), ("fa", nat_ty())],
                destructure(
                    "b",
                    vec![("sb", bool_ty()), ("eb", nat_ty()), ("fb", nat_ty())],
                    decode_binary(false, body),
                ),
            ),
        ),
    )
}

/// Magnitude comparison of the exponent/fraction fields, which
/// orders finite values and infinities alike.
fn magnitude_ltb() -> Expr {
    bool_or(
        nat_ltb(v("ea"), v("eb")),
        bool_and(nat_eqb(v("ea"), v("eb")), nat_ltb(v("fa"), v("fb"))),
    )
}

fn magnitude_eqb() -> Expr {
    bool_and(nat_eqb(v("ea"), v("eb")), nat_eqb(v("fa"), v("fb")))
}

fn any_nan() -> Expr {
    bool_or(v("nanA"), v("nanB"))
}

fn both_zero() -> Expr {
    bool_and(v("zeroA"), v("zeroB"))
}

/// IEEE `a == b`: false when either operand is NaN, and
/// `-0.0 == 0.0` is true.
pub(crate) static FLOAT_EQB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    compare_op(
        "Float.eqb",
        if_bool(
            bool_ty(),
            any_nan(),
            bool_const(false),
            bool_or(
                both_zero(),
                bool_and(bool_eqb(v("sa"), v("sb")), magnitude_eqb()),
            ),
        ),
    )
});

/// IEEE `a < b`: false when either operand is NaN or both are
/// zero (either sign).
pub(crate) static FLOAT_LTB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let same_sign = if_bool(
        bool_ty(),
        v("sa"),
        // Both negative: the larger magnitude is smaller.
        bool_or(
            nat_ltb(v("eb"), v("ea")),
            bool_and(nat_eqb(v("ea"), v("eb")), nat_ltb(v("fb"), v("fa"))),
        ),
        magnitude_ltb(),
    );
    compare_op(
        "Float.ltb",
        if_bool(
            bool_ty(),
            bool_or(any_nan(), both_zero()),
            bool_const(false),
            if_bool(
                bool_ty(),
                bool_eqb(v("sa"), v("sb")),
                same_sign,
                // Signs differ and the values are not both zero:
                // the negative operand is smaller.
                v("sa"),
            ),
        ),
    )
});

/// IEEE `a <= b`: `a < b` or `a == b`, so false when either
/// operand is NaN.
pub(crate) static FLOAT_LEB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.leb",
        pi(vec![("a", float_ty()), ("b", float_ty())], bool_ty()),
        lam(
            vec![("a", float_ty()), ("b", float_ty())],
            bool_or(
                call("Float.ltb", vec![v("a"), v("b")]),
                call("Float.eqb", vec![v("a"), v("b")]),
            ),
        ),
    )
});

/// IEEE `a >= b`: `Float.leb` with the operands swapped, so
/// false when either operand is NaN and `-0.0 >= 0.0` is true.
pub(crate) static FLOAT_GEB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.geb",
        pi(vec![("a", float_ty()), ("b", float_ty())], bool_ty()),
        lam(
            vec![("a", float_ty()), ("b", float_ty())],
            call("Float.leb", vec![v("b"), v("a")]),
        ),
    )
});

/// IEEE `a > b`: `Float.ltb` with the operands swapped, so
/// false when either operand is NaN and `-0.0 > 0.0` is false.
pub(crate) static FLOAT_GTB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.gtb",
        pi(vec![("a", float_ty()), ("b", float_ty())], bool_ty()),
        lam(
            vec![("a", float_ty()), ("b", float_ty())],
            call("Float.ltb", vec![v("b"), v("a")]),
        ),
    )
});

/// IEEE `a != b`: the negation of `Float.eqb`, so true when
/// either operand is NaN and `-0.0 != 0.0` is false.
pub(crate) static FLOAT_NEQB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Float.neqb",
        pi(vec![("a", float_ty()), ("b", float_ty())], bool_ty()),
        lam(
            vec![("a", float_ty()), ("b", float_ty())],
            if_bool(
                bool_ty(),
                call("Float.eqb", vec![v("a"), v("b")]),
                bool_const(false),
                bool_const(true),
            ),
        ),
    )
});

/// A unary operation definition: destructure the operand, then
/// evaluate `body` with the fields `sa` / `ea` / `fa` in scope.
fn unary_op(name: &str, body: Expr) -> DefinitionSpec {
    def_spec(
        name,
        pi(vec![("a", float_ty())], float_ty()),
        lam(
            vec![("a", float_ty())],
            float_cases_on_to(
                float_ty(),
                v("a"),
                lam(
                    vec![("sa", bool_ty()), ("ea", nat_ty()), ("fa", nat_ty())],
                    body,
                ),
            ),
        ),
    )
}

/// IEEE negation `-a`: the sign bit flipped, including for NaN and
/// zero, with the exponent and fraction fields unchanged.
pub(crate) static FLOAT_NEG_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| unary_op("Float.neg", mk(bool_not(v("sa")), v("ea"), v("fa"))));

/// IEEE `abs(a)`: the sign bit cleared, including for NaN,
/// with the exponent and fraction fields unchanged.
pub(crate) static FLOAT_ABS_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| unary_op("Float.abs", mk(bool_const(false), v("ea"), v("fa"))));

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("FLOAT_SPEC", FLOAT_SPEC.clone())?;
    m.add("FLOAT_ADD_SPEC", FLOAT_ADD_SPEC.clone())?;
    m.add("FLOAT_SUB_SPEC", FLOAT_SUB_SPEC.clone())?;
    m.add("FLOAT_MUL_SPEC", FLOAT_MUL_SPEC.clone())?;
    m.add("FLOAT_DIV_SPEC", FLOAT_DIV_SPEC.clone())?;
    m.add("FLOAT_FLOOR_DIV_SPEC", FLOAT_FLOOR_DIV_SPEC.clone())?;
    m.add("FLOAT_MOD_SPEC", FLOAT_MOD_SPEC.clone())?;
    m.add("FLOAT_REM_SPEC", FLOAT_REM_SPEC.clone())?;
    m.add("FLOAT_FLOOR_SPEC", FLOAT_FLOOR_SPEC.clone())?;
    m.add(
        "FLOAT_RECIPROCAL_NAT_SPEC",
        FLOAT_RECIPROCAL_NAT_SPEC.clone(),
    )?;
    m.add("FLOAT_EQB_SPEC", FLOAT_EQB_SPEC.clone())?;
    m.add("FLOAT_LEB_SPEC", FLOAT_LEB_SPEC.clone())?;
    m.add("FLOAT_LTB_SPEC", FLOAT_LTB_SPEC.clone())?;
    m.add("FLOAT_GEB_SPEC", FLOAT_GEB_SPEC.clone())?;
    m.add("FLOAT_GTB_SPEC", FLOAT_GTB_SPEC.clone())?;
    m.add("FLOAT_NEQB_SPEC", FLOAT_NEQB_SPEC.clone())?;
    m.add("FLOAT_NEG_SPEC", FLOAT_NEG_SPEC.clone())?;
    m.add("FLOAT_ABS_SPEC", FLOAT_ABS_SPEC.clone())?;
    Ok(())
}
