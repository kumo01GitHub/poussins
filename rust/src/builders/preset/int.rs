//! `Int` bundle specifications.
//!
//! `Int.ofNat n` is the non-negative integer `n` and
//! `Int.negSucc n` is `-(n + 1)`. The definitions are the
//! specification for the accelerated operations in
//! `kernel::primitive::int`.
//!
//! The mathematical `Int.div` / `Int.mod` use floor division, with
//! `Int.div a 0 = 0` and `Int.mod a 0 = 0`. There are no
//! Python-semantics operations on `Int`: primitive operations
//! live only on the canonical side, and the Python readings are
//! ordinary definitions on `PyInt` composing these operations
//! with the zero-denominator and negative-shift checks.
//!
//! Boolean comparisons carry a `b` suffix (`Int.eqb` / `Int.leb` /
//! `Int.ltb` / `Int.geb` / `Int.gtb` / `Int.neqb`), as on the
//! other numeric types. `Int.gcd` is the `Nat.gcd` of the
//! magnitudes, read back as a non-negative `Int`. Bitwise operations
//! follow the infinite two's-complement convention, which the
//! mathematical and Python readings share, so they are not split.
//! `Int.pow`, `Int.shiftLeft`, and `Int.shiftRight` take a `Nat`
//! exponent / shift amount. The Python shift reading, which
//! takes an `Int` amount and raises on a negative count, is
//! `PyInt.shiftLeft` / `PyInt.shiftRight`. There is no power
//! with a negative exponent: Python `**` then returns a
//! `float`, so it does not stay inside `Int`. `Int.ofFloat`
//! truncates a `Float` toward zero as an `Option Int`, with
//! `Option.none` for an infinity or a NaN; the Python reading
//! on `PyInt` raises instead.

use std::sync::{Arc, LazyLock};

use pyo3::prelude::*;

use super::helper::{bool_const, def_spec, nat_op};
use crate::ast::expr::{Expr, Literal};
use crate::ast::ops::bind;
use crate::builders::expr::spec_expr::{
    app, bool_cases_on_to, bool_ty, const_, const_at, float_cases_on_to, float_ty, fvar,
    int_binary_ty, int_cases_on, int_cases_on_to, int_ty, lam, nat_cases_on_to, nat_rec_to,
    nat_succ, nat_ty, pi, sort_type, type_level,
};
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

pub(crate) static INT_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "Int".to_string(),
    ty: sort_type(),
    constructors: vec![
        ("Int.ofNat".to_string(), pi(vec![("n", nat_ty())], int_ty())),
        (
            "Int.negSucc".to_string(),
            pi(vec![("n", nat_ty())], int_ty()),
        ),
    ],
});

fn of_nat(n: Expr) -> Expr {
    app(const_("Int.ofNat"), vec![n])
}

fn neg_succ(n: Expr) -> Expr {
    app(const_("Int.negSucc"), vec![n])
}

fn nat_zero() -> Expr {
    const_("Nat.zero")
}

/// `-(m)` for a natural magnitude `m`, as an `Int`.
fn neg_of_nat(m: Expr) -> Expr {
    nat_cases_on_to(
        int_ty(),
        m,
        of_nat(nat_zero()),
        lam(vec![("k", nat_ty())], neg_succ(fvar("k"))),
    )
}

/// `ofNat n + negSucc m`, where the second summand is `-(m + 1)`.
fn add_of_nat_neg_succ(n: Expr, m: Expr) -> Expr {
    nat_cases_on_to(
        int_ty(),
        nat_op("Nat.sub", nat_succ(m.clone()), n.clone()),
        of_nat(nat_op("Nat.sub", n, nat_succ(m))),
        lam(vec![("k", nat_ty())], neg_succ(fvar("k"))),
    )
}

pub(crate) static INT_ADD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Int.add".to_string(),
    ty: int_binary_ty(),
    value: lam(
        vec![("a", int_ty()), ("b", int_ty())],
        int_cases_on(
            fvar("a"),
            lam(
                vec![("n", nat_ty())],
                int_cases_on(
                    fvar("b"),
                    lam(
                        vec![("m", nat_ty())],
                        of_nat(nat_op("Nat.add", fvar("n"), fvar("m"))),
                    ),
                    lam(
                        vec![("m", nat_ty())],
                        add_of_nat_neg_succ(fvar("n"), fvar("m")),
                    ),
                ),
            ),
            lam(
                vec![("n", nat_ty())],
                int_cases_on(
                    fvar("b"),
                    lam(
                        vec![("m", nat_ty())],
                        add_of_nat_neg_succ(fvar("m"), fvar("n")),
                    ),
                    lam(
                        vec![("m", nat_ty())],
                        neg_succ(nat_succ(nat_op("Nat.add", fvar("n"), fvar("m")))),
                    ),
                ),
            ),
        ),
    ),
    is_opaque: false,
});

pub(crate) static INT_SUB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Int.sub".to_string(),
    ty: int_binary_ty(),
    value: lam(
        vec![("a", int_ty()), ("b", int_ty())],
        app(
            const_("Int.add"),
            vec![
                fvar("a"),
                int_cases_on(
                    fvar("b"),
                    lam(vec![("m", nat_ty())], neg_of_nat(fvar("m"))),
                    lam(vec![("m", nat_ty())], of_nat(nat_succ(fvar("m")))),
                ),
            ],
        ),
    ),
    is_opaque: false,
});

pub(crate) static INT_MUL_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Int.mul".to_string(),
    ty: int_binary_ty(),
    value: lam(
        vec![("a", int_ty()), ("b", int_ty())],
        int_cases_on(
            fvar("a"),
            lam(
                vec![("n", nat_ty())],
                int_cases_on(
                    fvar("b"),
                    lam(
                        vec![("m", nat_ty())],
                        of_nat(nat_op("Nat.mul", fvar("n"), fvar("m"))),
                    ),
                    lam(
                        vec![("m", nat_ty())],
                        neg_of_nat(nat_op("Nat.mul", fvar("n"), nat_succ(fvar("m")))),
                    ),
                ),
            ),
            lam(
                vec![("n", nat_ty())],
                int_cases_on(
                    fvar("b"),
                    lam(
                        vec![("m", nat_ty())],
                        neg_of_nat(nat_op("Nat.mul", nat_succ(fvar("n")), fvar("m"))),
                    ),
                    lam(
                        vec![("m", nat_ty())],
                        of_nat(nat_op("Nat.mul", nat_succ(fvar("n")), nat_succ(fvar("m")))),
                    ),
                ),
            ),
        ),
    ),
    is_opaque: false,
});

/// Floor-division quotient from magnitudes, for a non-zero divisor
/// magnitude. `a_negative` / `b_negative` select the sign adjustment:
/// a mixed-sign quotient rounds away from zero when the magnitude
/// division has a remainder.
fn floor_div(a_mag: Expr, b_mag: Expr, a_negative: bool, b_negative: bool) -> Expr {
    let quotient = nat_op("Nat.div", a_mag.clone(), b_mag.clone());
    if a_negative == b_negative {
        of_nat(quotient)
    } else {
        nat_cases_on_to(
            int_ty(),
            nat_op("Nat.mod", a_mag, b_mag),
            neg_of_nat(quotient.clone()),
            lam(vec![("_", nat_ty())], neg_succ(quotient)),
        )
    }
}

/// Floor-division remainder from magnitudes, for a non-zero divisor
/// magnitude. The remainder takes the divisor's sign.
fn floor_mod(a_mag: Expr, b_mag: Expr, a_negative: bool, b_negative: bool) -> Expr {
    let remainder = nat_op("Nat.mod", a_mag, b_mag.clone());
    if b_negative {
        neg_of_nat(remainder)
    } else if a_negative {
        nat_cases_on_to(
            int_ty(),
            remainder.clone(),
            of_nat(nat_zero()),
            lam(
                vec![("_", nat_ty())],
                of_nat(nat_op("Nat.sub", b_mag, remainder)),
            ),
        )
    } else {
        of_nat(remainder)
    }
}

fn div_mod_body(is_div: bool) -> Expr {
    let combine = |a_mag: Expr, b_mag: Expr, a_negative: bool, b_negative: bool| {
        if is_div {
            floor_div(a_mag, b_mag, a_negative, b_negative)
        } else {
            floor_mod(a_mag, b_mag, a_negative, b_negative)
        }
    };
    lam(
        vec![("a", int_ty()), ("b", int_ty())],
        int_cases_on(
            fvar("a"),
            lam(
                vec![("n", nat_ty())],
                int_cases_on(
                    fvar("b"),
                    lam(
                        vec![("m", nat_ty())],
                        nat_cases_on_to(
                            int_ty(),
                            fvar("m"),
                            of_nat(nat_zero()),
                            lam(
                                vec![("m_pred", nat_ty())],
                                combine(fvar("n"), nat_succ(fvar("m_pred")), false, false),
                            ),
                        ),
                    ),
                    lam(
                        vec![("m", nat_ty())],
                        combine(fvar("n"), nat_succ(fvar("m")), false, true),
                    ),
                ),
            ),
            lam(
                vec![("n", nat_ty())],
                int_cases_on(
                    fvar("b"),
                    lam(
                        vec![("m", nat_ty())],
                        nat_cases_on_to(
                            int_ty(),
                            fvar("m"),
                            of_nat(nat_zero()),
                            lam(
                                vec![("m_pred", nat_ty())],
                                combine(nat_succ(fvar("n")), nat_succ(fvar("m_pred")), true, false),
                            ),
                        ),
                    ),
                    lam(
                        vec![("m", nat_ty())],
                        combine(nat_succ(fvar("n")), nat_succ(fvar("m")), true, true),
                    ),
                ),
            ),
        ),
    )
}

pub(crate) static INT_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Int.div".to_string(),
    ty: int_binary_ty(),
    value: div_mod_body(true),
    is_opaque: false,
});

pub(crate) static INT_MOD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Int.mod".to_string(),
    ty: int_binary_ty(),
    value: div_mod_body(false),
    is_opaque: false,
});

fn int_binary_bool_ty() -> Expr {
    pi(vec![("a", int_ty()), ("b", int_ty())], bool_ty())
}

/// `a ^ n` for a `Nat` exponent, recursing on the exponent.
pub(crate) static INT_POW_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Int.pow",
        pi(vec![("a", int_ty()), ("n", nat_ty())], int_ty()),
        lam(
            vec![("a", int_ty()), ("n", nat_ty())],
            nat_rec_to(
                lam(vec![("_", nat_ty())], int_ty()),
                of_nat(nat_succ(nat_zero())),
                lam(
                    vec![("_", nat_ty()), ("ih", int_ty())],
                    app(const_("Int.mul"), vec![fvar("ih"), fvar("a")]),
                ),
                fvar("n"),
            ),
        ),
    )
});

/// Sign-case comparison: `nat_cmp` compares magnitudes when both
/// operands share a sign (with the order reversed for two
/// negatives when `reverse_negative` is set), and `mixed` is the
/// result when the first operand is non-negative and the second
/// negative.
fn compare_spec(
    name: &str,
    nat_cmp: &str,
    reverse_negative: bool,
    mixed: bool,
    mixed_reverse: bool,
) -> DefinitionSpec {
    let cmp = |a: &str, b: &str| nat_op(nat_cmp, fvar(a), fvar(b));
    def_spec(
        name,
        int_binary_bool_ty(),
        lam(
            vec![("a", int_ty()), ("b", int_ty())],
            int_cases_on_to(
                bool_ty(),
                fvar("a"),
                lam(
                    vec![("n", nat_ty())],
                    int_cases_on_to(
                        bool_ty(),
                        fvar("b"),
                        lam(vec![("m", nat_ty())], cmp("n", "m")),
                        lam(vec![("_", nat_ty())], bool_const(mixed)),
                    ),
                ),
                lam(
                    vec![("n", nat_ty())],
                    int_cases_on_to(
                        bool_ty(),
                        fvar("b"),
                        lam(vec![("_", nat_ty())], bool_const(mixed_reverse)),
                        lam(
                            vec![("m", nat_ty())],
                            if reverse_negative {
                                cmp("m", "n")
                            } else {
                                cmp("n", "m")
                            },
                        ),
                    ),
                ),
            ),
        ),
    )
}

pub(crate) static INT_EQB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| compare_spec("Int.eqb", "Nat.eqb", false, false, false));

pub(crate) static INT_LEB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| compare_spec("Int.leb", "Nat.leb", true, false, true));

pub(crate) static INT_LTB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| compare_spec("Int.ltb", "Nat.ltb", true, false, true));

/// `a >= b` as a `Bool`: `Int.leb` with the operands swapped.
pub(crate) static INT_GEB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Int.geb",
        int_binary_bool_ty(),
        lam(
            vec![("a", int_ty()), ("b", int_ty())],
            app(const_("Int.leb"), vec![fvar("b"), fvar("a")]),
        ),
    )
});

/// `a > b` as a `Bool`: `Int.ltb` with the operands swapped.
pub(crate) static INT_GTB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Int.gtb",
        int_binary_bool_ty(),
        lam(
            vec![("a", int_ty()), ("b", int_ty())],
            app(const_("Int.ltb"), vec![fvar("b"), fvar("a")]),
        ),
    )
});

/// `a != b` as a `Bool`: the negation of `Int.eqb`.
pub(crate) static INT_NEQB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Int.neqb",
        int_binary_bool_ty(),
        lam(
            vec![("a", int_ty()), ("b", int_ty())],
            bool_cases_on_to(
                bool_ty(),
                app(const_("Int.eqb"), vec![fvar("a"), fvar("b")]),
                bool_const(false),
                bool_const(true),
            ),
        ),
    )
});

/// Negation by sign cases.
pub(crate) static INT_NEG_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Int.neg",
        pi(vec![("a", int_ty())], int_ty()),
        lam(
            vec![("a", int_ty())],
            int_cases_on(
                fvar("a"),
                lam(vec![("n", nat_ty())], neg_of_nat(fvar("n"))),
                lam(vec![("n", nat_ty())], of_nat(nat_succ(fvar("n")))),
            ),
        ),
    )
});

/// The absolute value, as a non-negative `Int`.
pub(crate) static INT_ABS_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Int.abs",
        pi(vec![("a", int_ty())], int_ty()),
        lam(
            vec![("a", int_ty())],
            int_cases_on(
                fvar("a"),
                lam(vec![("n", nat_ty())], of_nat(fvar("n"))),
                lam(vec![("n", nat_ty())], of_nat(nat_succ(fvar("n")))),
            ),
        ),
    )
});

/// The magnitude of an `Int` as a `Nat`.
fn magnitude(a: Expr) -> Expr {
    int_cases_on_to(
        nat_ty(),
        a,
        lam(vec![("n", nat_ty())], fvar("n")),
        lam(vec![("n", nat_ty())], nat_succ(fvar("n"))),
    )
}

/// The greatest common divisor: the `Nat.gcd` of the magnitudes,
/// read back as a non-negative `Int`, so `Int.gcd 0 0 = 0`.
pub(crate) static INT_GCD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Int.gcd",
        int_binary_ty(),
        lam(
            vec![("a", int_ty()), ("b", int_ty())],
            of_nat(nat_op(
                "Nat.gcd",
                magnitude(fvar("a")),
                magnitude(fvar("b")),
            )),
        ),
    )
});

/// Bitwise operation by sign cases on magnitudes. Writing a
/// negative operand as `-(n + 1)`, its two's-complement bits are
/// the complement of `n`, which gives the four cases below; each
/// case is built from the corresponding `Nat` bitwise operation.
fn bitwise_spec(
    name: &str,
    pos_pos: fn(Expr, Expr) -> Expr,
    pos_neg: fn(Expr, Expr) -> Expr,
    neg_pos: fn(Expr, Expr) -> Expr,
    neg_neg: fn(Expr, Expr) -> Expr,
) -> DefinitionSpec {
    def_spec(
        name,
        int_binary_ty(),
        lam(
            vec![("a", int_ty()), ("b", int_ty())],
            int_cases_on(
                fvar("a"),
                lam(
                    vec![("n", nat_ty())],
                    int_cases_on(
                        fvar("b"),
                        lam(vec![("m", nat_ty())], pos_pos(fvar("n"), fvar("m"))),
                        lam(vec![("m", nat_ty())], pos_neg(fvar("n"), fvar("m"))),
                    ),
                ),
                lam(
                    vec![("n", nat_ty())],
                    int_cases_on(
                        fvar("b"),
                        lam(vec![("m", nat_ty())], neg_pos(fvar("n"), fvar("m"))),
                        lam(vec![("m", nat_ty())], neg_neg(fvar("n"), fvar("m"))),
                    ),
                ),
            ),
        ),
    )
}

pub(crate) static INT_LAND_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    bitwise_spec(
        "Int.land",
        |n, m| of_nat(nat_op("Nat.land", n, m)),
        |n, m| of_nat(nat_op("Nat.sub", n.clone(), nat_op("Nat.land", n, m))),
        |n, m| of_nat(nat_op("Nat.sub", m.clone(), nat_op("Nat.land", m, n))),
        |n, m| neg_succ(nat_op("Nat.lor", n, m)),
    )
});

pub(crate) static INT_LOR_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    bitwise_spec(
        "Int.lor",
        |n, m| of_nat(nat_op("Nat.lor", n, m)),
        |n, m| neg_succ(nat_op("Nat.sub", m.clone(), nat_op("Nat.land", m, n))),
        |n, m| neg_succ(nat_op("Nat.sub", n.clone(), nat_op("Nat.land", n, m))),
        |n, m| neg_succ(nat_op("Nat.land", n, m)),
    )
});

pub(crate) static INT_XOR_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    bitwise_spec(
        "Int.xor",
        |n, m| of_nat(nat_op("Nat.xor", n, m)),
        |n, m| neg_succ(nat_op("Nat.xor", n, m)),
        |n, m| neg_succ(nat_op("Nat.xor", n, m)),
        |n, m| of_nat(nat_op("Nat.xor", n, m)),
    )
});

/// `a * 2 ^ n` for a `Nat` shift amount.
pub(crate) static INT_SHIFT_LEFT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Int.shiftLeft",
        pi(vec![("a", int_ty()), ("n", nat_ty())], int_ty()),
        lam(
            vec![("a", int_ty()), ("n", nat_ty())],
            int_cases_on(
                fvar("a"),
                lam(
                    vec![("m", nat_ty())],
                    of_nat(nat_op("Nat.shiftLeft", fvar("m"), fvar("n"))),
                ),
                lam(
                    vec![("m", nat_ty())],
                    neg_succ(nat_op(
                        "Nat.sub",
                        nat_op("Nat.shiftLeft", nat_succ(fvar("m")), fvar("n")),
                        nat_succ(nat_zero()),
                    )),
                ),
            ),
        ),
    )
});

/// Floor division by `2 ^ n` for a `Nat` shift amount, matching
/// the arithmetic right shift.
pub(crate) static INT_SHIFT_RIGHT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Int.shiftRight",
        pi(vec![("a", int_ty()), ("n", nat_ty())], int_ty()),
        lam(
            vec![("a", int_ty()), ("n", nat_ty())],
            int_cases_on(
                fvar("a"),
                lam(
                    vec![("m", nat_ty())],
                    of_nat(nat_op("Nat.shiftRight", fvar("m"), fvar("n"))),
                ),
                lam(
                    vec![("m", nat_ty())],
                    neg_succ(nat_op("Nat.shiftRight", fvar("m"), fvar("n"))),
                ),
            ),
        ),
    )
});

fn nat_lit(value: u64) -> Expr {
    Expr::lit(Literal::Nat(value.into()))
}

fn let_nat(name: &str, value: Expr, body: Expr) -> Expr {
    Expr::let_(
        name,
        Arc::new(nat_ty()),
        Arc::new(value),
        Arc::new(bind(&body, name)),
    )
}

/// `Option Int`, the result type of `Int.ofFloat`.
fn option_int_ty() -> Expr {
    app(const_at("Option", vec![type_level()]), vec![int_ty()])
}

/// `Int.ofFloat`: truncation toward zero as an `Option Int`,
/// with `Option.none` for an infinity or a NaN. A finite
/// value is its significand (the fraction field, plus the
/// hidden bit `2 ^ 52` for a normal value) shifted by the
/// exponent field minus 1075, dropping any fractional part;
/// the sign then reads the magnitude back through
/// `Int.negSucc`, so a negative value below one in magnitude
/// truncates to `Int.ofNat 0`. The conversion is partial on
/// this canonical side; the Python reading, which raises
/// `OverflowError` for an infinity and `ValueError` for a
/// NaN, is `PyInt.ofFloat`.
pub(crate) static INT_OF_FLOAT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let significand = bool_cases_on_to(
        nat_ty(),
        nat_op("Nat.eqb", fvar("ea"), nat_lit(0)),
        fvar("fa"),
        nat_op("Nat.add", fvar("fa"), nat_lit(1 << 52)),
    );
    let magnitude = bool_cases_on_to(
        nat_ty(),
        nat_op("Nat.leb", nat_lit(1075), fvar("ea")),
        nat_op(
            "Nat.shiftLeft",
            fvar("significand"),
            nat_op("Nat.sub", fvar("ea"), nat_lit(1075)),
        ),
        nat_op(
            "Nat.shiftRight",
            fvar("significand"),
            nat_op("Nat.sub", nat_lit(1075), fvar("ea")),
        ),
    );
    let truncated = bool_cases_on_to(
        int_ty(),
        fvar("sa"),
        neg_of_nat(fvar("magnitude")),
        of_nat(fvar("magnitude")),
    );
    let some = app(
        const_at("Option.some", vec![type_level()]),
        vec![int_ty(), truncated],
    );
    let finite = let_nat(
        "significand",
        significand,
        let_nat("magnitude", magnitude, some),
    );
    let body = bool_cases_on_to(
        option_int_ty(),
        nat_op("Nat.eqb", fvar("ea"), nat_lit(2047)),
        app(const_at("Option.none", vec![type_level()]), vec![int_ty()]),
        finite,
    );
    def_spec(
        "Int.ofFloat",
        pi(vec![("a", float_ty())], option_int_ty()),
        lam(
            vec![("a", float_ty())],
            float_cases_on_to(
                option_int_ty(),
                fvar("a"),
                lam(
                    vec![("sa", bool_ty()), ("ea", nat_ty()), ("fa", nat_ty())],
                    body,
                ),
            ),
        ),
    )
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("INT_SPEC", INT_SPEC.clone())?;
    m.add("INT_ADD_SPEC", INT_ADD_SPEC.clone())?;
    m.add("INT_SUB_SPEC", INT_SUB_SPEC.clone())?;
    m.add("INT_MUL_SPEC", INT_MUL_SPEC.clone())?;
    m.add("INT_MOD_SPEC", INT_MOD_SPEC.clone())?;
    m.add("INT_DIV_SPEC", INT_DIV_SPEC.clone())?;
    m.add("INT_POW_SPEC", INT_POW_SPEC.clone())?;
    m.add("INT_EQB_SPEC", INT_EQB_SPEC.clone())?;
    m.add("INT_LEB_SPEC", INT_LEB_SPEC.clone())?;
    m.add("INT_LTB_SPEC", INT_LTB_SPEC.clone())?;
    m.add("INT_GEB_SPEC", INT_GEB_SPEC.clone())?;
    m.add("INT_GTB_SPEC", INT_GTB_SPEC.clone())?;
    m.add("INT_NEQB_SPEC", INT_NEQB_SPEC.clone())?;
    m.add("INT_NEG_SPEC", INT_NEG_SPEC.clone())?;
    m.add("INT_ABS_SPEC", INT_ABS_SPEC.clone())?;
    m.add("INT_GCD_SPEC", INT_GCD_SPEC.clone())?;
    m.add("INT_LAND_SPEC", INT_LAND_SPEC.clone())?;
    m.add("INT_LOR_SPEC", INT_LOR_SPEC.clone())?;
    m.add("INT_XOR_SPEC", INT_XOR_SPEC.clone())?;
    m.add("INT_SHIFT_LEFT_SPEC", INT_SHIFT_LEFT_SPEC.clone())?;
    m.add("INT_SHIFT_RIGHT_SPEC", INT_SHIFT_RIGHT_SPEC.clone())?;
    m.add("INT_OF_FLOAT_SPEC", INT_OF_FLOAT_SPEC.clone())?;
    Ok(())
}
