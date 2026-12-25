//! `Int` bundle specifications.
//!
//! `Int.ofNat n` is the non-negative integer `n` and
//! `Int.negSucc n` is `-(n + 1)`. The definitions are the
//! specification for the accelerated operations in
//! `kernel::primitive::int`.
//!
//! The mathematical `Int.div` / `Int.mod` use floor division, with
//! `Int.div a 0 = 0` and `Int.mod a 0 = 0`. The Python-semantics
//! operations `Int.pyDiv` / `Int.pyMod` use the same floor
//! convention for a non-zero denominator, but return
//! `Result.error (PyException.zeroDivisionError message)` for a zero
//! denominator instead of a junk value.

use std::sync::LazyLock;

use crate::ast::expr::{Expr, Literal};
use crate::builders::expr::spec_expr::{
    app, const_, const_at, fvar, int_binary_ty, int_cases_on, int_cases_on_to, int_ty, lam,
    nat_cases_on_to, nat_succ, nat_ty, pi, sort_type, type_level,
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

fn nat_op(name: &str, a: Expr, b: Expr) -> Expr {
    app(const_(name), vec![a, b])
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

fn result_int_exception_ty() -> Expr {
    app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![int_ty(), const_("PyException")],
    )
}

fn result_ok(value: Expr) -> Expr {
    app(
        const_at("Result.ok", vec![type_level(), type_level()]),
        vec![int_ty(), const_("PyException"), value],
    )
}

fn result_zero_division_error(message: &str) -> Expr {
    app(
        const_at("Result.error", vec![type_level(), type_level()]),
        vec![
            int_ty(),
            const_("PyException"),
            app(
                const_("PyException.zeroDivisionError"),
                vec![Expr::lit(Literal::String(
                    message.chars().map(|ch| ch as u32).collect(),
                ))],
            ),
        ],
    )
}

fn py_div_mod_body(math_op: &str, message: &str) -> Expr {
    let ok = || result_ok(app(const_(math_op), vec![fvar("a"), fvar("b")]));
    lam(
        vec![("a", int_ty()), ("b", int_ty())],
        int_cases_on_to(
            result_int_exception_ty(),
            fvar("b"),
            lam(
                vec![("m", nat_ty())],
                nat_cases_on_to(
                    result_int_exception_ty(),
                    fvar("m"),
                    result_zero_division_error(message),
                    lam(vec![("_", nat_ty())], ok()),
                ),
            ),
            lam(vec![("_", nat_ty())], ok()),
        ),
    )
}

pub(crate) static INT_PY_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Int.pyDiv".to_string(),
    ty: pi(
        vec![("a", int_ty()), ("b", int_ty())],
        result_int_exception_ty(),
    ),
    value: py_div_mod_body("Int.div", "integer division or modulo by zero"),
    is_opaque: false,
});

pub(crate) static INT_PY_MOD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Int.pyMod".to_string(),
    ty: pi(
        vec![("a", int_ty()), ("b", int_ty())],
        result_int_exception_ty(),
    ),
    value: py_div_mod_body("Int.mod", "integer modulo by zero"),
    is_opaque: false,
});
