//! `Float` bundle specifications: the binary64 reference model.
//!
//! `Float` follows Python `float` semantics. A value is
//! `Float.mk sign exponent fraction`, the binary64 fields directly:
//! `sign` is `Bool.true` for a negative value, `exponent` is the
//! biased exponent field, and `fraction` is the stored fraction
//! field. The definitions below are the specification for the
//! accelerated operations in `kernel::primitive::float`: arithmetic
//! is computed exactly on the decoded significands and rounded to
//! nearest even, a NaN result is the canonical quiet NaN with the
//! sign of the first NaN operand (negative for an invalid operation
//! with no NaN operand), and division by zero returns
//! `Result.error (PyException.zeroDivisionError message)` instead
//! of an infinity or NaN, matching Python.
//!
//! The `Float.natEqb`-style helpers are internal parts of the
//! reference model, not public operations. Public comparisons
//! (`Float.eqb` / `Float.leb` / `Float.ltb`, with the `b` suffix
//! used on the other numeric types) follow Python: every
//! comparison with a NaN operand is `Bool.false`, and `-0.0`
//! compares equal to `0.0`. Definitional equality of literals
//! stays bit equality; the NaN and signed-zero conditions live
//! in these comparison definitions, not in definitional equality.
//!
//! Inside the model, a finite value is a significand times a power
//! of two. Exponents are carried as `Nat` values offset by 2148
//! (so the smallest exponent arising, -2148, is 0), which keeps
//! the model on `Nat` arithmetic alone.

use std::sync::{Arc, LazyLock};

use crate::ast::expr::{Expr, Literal};
use crate::ast::ops::bind;
use crate::builders::expr::spec_expr::{
    app, bool_cases_on_to, bool_ty, const_, const_at, float_cases_on_to, float_ty, fvar, lam,
    nat_cases_on_to, nat_rec_to, nat_succ, nat_ty, pi, sort_type, type_level,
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

fn bool_lit(value: bool) -> Expr {
    const_(if value { "Bool.true" } else { "Bool.false" })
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
    if_bool(bool_ty(), a, bool_lit(false), bool_lit(true))
}

fn bool_and(a: Expr, b: Expr) -> Expr {
    if_bool(bool_ty(), a, b, bool_lit(false))
}

fn bool_or(a: Expr, b: Expr) -> Expr {
    if_bool(bool_ty(), a, bool_lit(true), b)
}

fn bool_xor(a: Expr, b: Expr) -> Expr {
    if_bool(bool_ty(), a, bool_not(b.clone()), b)
}

fn bool_eqb(a: Expr, b: Expr) -> Expr {
    if_bool(bool_ty(), a, b.clone(), bool_not(b))
}

fn nat_op(name: &str, a: Expr, b: Expr) -> Expr {
    call(name, vec![a, b])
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

fn def_spec(name: &str, ty: Expr, value: Expr) -> DefinitionSpec {
    DefinitionSpec {
        name: name.to_string(),
        ty,
        value,
        is_opaque: false,
    }
}

fn nat_binary_bool_ty() -> Expr {
    pi(vec![("n", nat_ty()), ("m", nat_ty())], bool_ty())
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
                bool_lit(true),
                lam(vec![("_", nat_ty())], bool_lit(false)),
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
                bool_lit(false),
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
                    canonical_nan(bool_lit(true)),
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
                    canonical_nan(bool_lit(true)),
                    mk(v("sign"), nat_lit(EXPONENT_MAX), nat_lit(0)),
                ),
                finite,
            ),
        ),
    );
    binary_op("Float.mul", false, let_("sign", bool_ty(), sign, body))
});

pub(crate) static FLOAT_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let sign = bool_xor(v("sa"), v("sb"));
    let result_ty = app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![float_ty(), const_("PyException")],
    );
    let ok = |value: Expr| {
        app(
            const_at("Result.ok", vec![type_level(), type_level()]),
            vec![float_ty(), const_("PyException"), value],
        )
    };
    let error = app(
        const_at("Result.error", vec![type_level(), type_level()]),
        vec![
            float_ty(),
            const_("PyException"),
            call(
                "PyException.zeroDivisionError",
                vec![Expr::lit(Literal::String(
                    "float division by zero".chars().map(|c| c as u32).collect(),
                ))],
            ),
        ],
    );
    let finite = ok(call(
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
    ));
    let body = if_bool(
        result_ty.clone(),
        v("zeroB"),
        error,
        if_bool(
            result_ty.clone(),
            v("nanA"),
            ok(canonical_nan(v("sa"))),
            if_bool(
                result_ty.clone(),
                v("nanB"),
                ok(canonical_nan(v("sb"))),
                if_bool(
                    result_ty.clone(),
                    v("infA"),
                    if_bool(
                        result_ty.clone(),
                        v("infB"),
                        ok(canonical_nan(bool_lit(true))),
                        ok(mk(v("sign"), nat_lit(EXPONENT_MAX), nat_lit(0))),
                    ),
                    if_bool(
                        result_ty.clone(),
                        v("infB"),
                        ok(mk(v("sign"), nat_lit(0), nat_lit(0))),
                        finite,
                    ),
                ),
            ),
        ),
    );
    // `Float.div` returns `Result Float PyException`, so it cannot
    // reuse `binary_op`'s result type; build it directly.
    let destructure = |major: &str, binders: Vec<(&'static str, Expr)>, inner: Expr| {
        float_cases_on_to(result_ty.clone(), v(major), lam(binders, inner))
    };
    def_spec(
        "Float.div",
        pi(
            vec![("a", float_ty()), ("b", float_ty())],
            result_ty.clone(),
        ),
        lam(
            vec![("a", float_ty()), ("b", float_ty())],
            destructure(
                "a",
                vec![("sa", bool_ty()), ("ea", nat_ty()), ("fa", nat_ty())],
                destructure(
                    "b",
                    vec![("sb", bool_ty()), ("eb", nat_ty()), ("fb", nat_ty())],
                    decode_binary(false, let_("sign", bool_ty(), sign, body)),
                ),
            ),
        ),
    )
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

/// Python `a == b`: false when either operand is NaN, and
/// `-0.0 == 0.0` is true.
pub(crate) static FLOAT_EQB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    compare_op(
        "Float.eqb",
        if_bool(
            bool_ty(),
            any_nan(),
            bool_lit(false),
            bool_or(
                both_zero(),
                bool_and(bool_eqb(v("sa"), v("sb")), magnitude_eqb()),
            ),
        ),
    )
});

/// Python `a < b`: false when either operand is NaN or both are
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
            bool_lit(false),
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

/// Python `a <= b`: `a < b` or `a == b`, so false when either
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
