//! `Nat` bundle specifications.
//!
//! The definitions are the specification for the accelerated
//! operations in `kernel::primitive::nat`; in particular the
//! definitions give `Nat.mod n 0 = 0` and `Nat.div n 0 = n`.
//! Boolean comparisons carry a `b` suffix (`Nat.eqb` / `Nat.leb` /
//! `Nat.ltb` / `Nat.geb` / `Nat.gtb` / `Nat.neqb`) to distinguish
//! them from `Prop`-valued relations such
//! as `Nat.le`; the same naming is used on the other numeric types.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

use crate::builders::expr::spec_expr::{
    app, bool_cases_on_to, bool_ty, const_, const_at, fvar, lam, nat_binary_ty, nat_cases_on,
    nat_cases_on_to, nat_rec, nat_rec_to, nat_succ, nat_ty, pi, sort_prop, sort_type, type_level,
};

pub(crate) static NAT_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "Nat".to_string(),
    ty: sort_type(),
    constructors: vec![
        ("Nat.zero".to_string(), nat_ty()),
        ("Nat.succ".to_string(), pi(vec![("n", nat_ty())], nat_ty())),
    ],
});

pub(crate) static NAT_ADD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.add".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            fvar("m"),
            lam(
                vec![("n", nat_ty()), ("ih", nat_ty())],
                nat_succ(fvar("ih")),
            ),
            fvar("n"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_SUB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.sub".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            fvar("n"),
            lam(
                vec![("m", nat_ty()), ("ih", nat_ty())],
                nat_rec(
                    const_("Nat.zero"),
                    lam(vec![("k", nat_ty()), ("_", nat_ty())], fvar("k")),
                    fvar("ih"),
                ),
            ),
            fvar("m"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_MUL_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.mul".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            const_("Nat.zero"),
            lam(
                vec![("n", nat_ty()), ("ih", nat_ty())],
                app(const_("Nat.add"), vec![fvar("ih"), fvar("m")]),
            ),
            fvar("n"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_MOD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.mod".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            const_("Nat.zero"),
            lam(
                vec![("n_ih", nat_ty()), ("ih", nat_ty())],
                nat_cases_on(
                    app(const_("Nat.sub"), vec![fvar("m"), nat_succ(fvar("ih"))]),
                    const_("Nat.zero"),
                    lam(vec![("k", nat_ty())], nat_succ(fvar("ih"))),
                ),
            ),
            fvar("n"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.div".to_string(),
    ty: nat_binary_ty(),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        nat_rec(
            const_("Nat.zero"),
            lam(
                vec![("n_ih", nat_ty()), ("ih", nat_ty())],
                nat_cases_on(
                    app(
                        const_("Nat.sub"),
                        vec![
                            fvar("m"),
                            nat_succ(app(const_("Nat.mod"), vec![fvar("n_ih"), fvar("m")])),
                        ],
                    ),
                    nat_succ(fvar("ih")),
                    lam(vec![("k", nat_ty())], fvar("ih")),
                ),
            ),
            fvar("n"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static NAT_LE_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "Nat.le".to_string(),
    ty: pi(vec![("n", nat_ty()), ("m", nat_ty())], sort_prop()),
    value: lam(
        vec![("n", nat_ty()), ("m", nat_ty())],
        app(
            const_at("Exists", vec![type_level()]),
            vec![
                nat_ty(),
                lam(
                    vec![("k", nat_ty())],
                    app(
                        const_at("Eq", vec![type_level()]),
                        vec![
                            nat_ty(),
                            app(const_("Nat.add"), vec![fvar("n"), fvar("k")]),
                            fvar("m"),
                        ],
                    ),
                ),
            ],
        ),
    ),
    is_opaque: false,
});

fn bool_lit(value: bool) -> crate::ast::expr::Expr {
    const_(if value { "Bool.true" } else { "Bool.false" })
}

fn nat_op(
    name: &str,
    a: crate::ast::expr::Expr,
    b: crate::ast::expr::Expr,
) -> crate::ast::expr::Expr {
    app(const_(name), vec![a, b])
}

fn nat_binary_bool_ty() -> crate::ast::expr::Expr {
    pi(vec![("n", nat_ty()), ("m", nat_ty())], bool_ty())
}

fn def_spec(
    name: &str,
    ty: crate::ast::expr::Expr,
    value: crate::ast::expr::Expr,
) -> DefinitionSpec {
    DefinitionSpec {
        name: name.to_string(),
        ty,
        value,
        is_opaque: false,
    }
}

/// `n ^ m`, recursing on the exponent.
pub(crate) static NAT_POW_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.pow",
        nat_binary_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_rec_to(
                lam(vec![("_", nat_ty())], nat_ty()),
                nat_succ(const_("Nat.zero")),
                lam(
                    vec![("_", nat_ty()), ("ih", nat_ty())],
                    nat_op("Nat.mul", fvar("ih"), fvar("n")),
                ),
                fvar("m"),
            ),
        ),
    )
});

/// `n <= m` as a `Bool`, through `Nat.sub`: the truncated
/// difference is zero exactly when `n <= m`.
pub(crate) static NAT_LEB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.leb",
        nat_binary_bool_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_cases_on_to(
                bool_ty(),
                nat_op("Nat.sub", fvar("n"), fvar("m")),
                bool_lit(true),
                lam(vec![("_", nat_ty())], bool_lit(false)),
            ),
        ),
    )
});

/// Equality as a `Bool`.
pub(crate) static NAT_EQB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.eqb",
        nat_binary_bool_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            bool_cases_on_to(
                bool_ty(),
                nat_op("Nat.leb", fvar("n"), fvar("m")),
                nat_op("Nat.leb", fvar("m"), fvar("n")),
                bool_lit(false),
            ),
        ),
    )
});

/// `n < m` as a `Bool`.
pub(crate) static NAT_LTB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.ltb",
        nat_binary_bool_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_op("Nat.leb", nat_succ(fvar("n")), fvar("m")),
        ),
    )
});

/// `n >= m` as a `Bool`: `Nat.leb` with the operands swapped.
pub(crate) static NAT_GEB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.geb",
        nat_binary_bool_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_op("Nat.leb", fvar("m"), fvar("n")),
        ),
    )
});

/// `n > m` as a `Bool`: `Nat.ltb` with the operands swapped.
pub(crate) static NAT_GTB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.gtb",
        nat_binary_bool_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_op("Nat.ltb", fvar("m"), fvar("n")),
        ),
    )
});

/// `n != m` as a `Bool`: the negation of `Nat.eqb`.
pub(crate) static NAT_NEQB_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.neqb",
        nat_binary_bool_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            bool_cases_on_to(
                bool_ty(),
                nat_op("Nat.eqb", fvar("n"), fvar("m")),
                bool_lit(false),
                bool_lit(true),
            ),
        ),
    )
});

/// The predecessor, with `Nat.pred 0 = 0`.
pub(crate) static NAT_PRED_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.pred",
        pi(vec![("n", nat_ty())], nat_ty()),
        lam(
            vec![("n", nat_ty())],
            nat_cases_on_to(
                nat_ty(),
                fvar("n"),
                const_("Nat.zero"),
                lam(vec![("k", nat_ty())], fvar("k")),
            ),
        ),
    )
});

/// The greatest common divisor by Euclid's algorithm, recursing
/// on a fuel bound of `n + m + 1`: each step replaces `(n, m)`
/// with `(m, n % m)`, whose sum is smaller once the first
/// operand is non-zero, and the first step from `(0, m)` reaches
/// `(m, 0)`, so the fuel always suffices and `Nat.gcd 0 0 = 0`.
pub(crate) static NAT_GCD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let pair_ty = || pi(vec![("n", nat_ty()), ("m", nat_ty())], nat_ty());
    def_spec(
        "Nat.gcd",
        nat_binary_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            app(
                nat_rec_to(
                    lam(vec![("_", nat_ty())], pair_ty()),
                    lam(vec![("n", nat_ty()), ("_m", nat_ty())], fvar("n")),
                    lam(
                        vec![
                            ("_fuel", nat_ty()),
                            ("ih", pair_ty()),
                            ("n", nat_ty()),
                            ("m", nat_ty()),
                        ],
                        nat_cases_on_to(
                            nat_ty(),
                            fvar("m"),
                            fvar("n"),
                            lam(
                                vec![("_k", nat_ty())],
                                app(
                                    fvar("ih"),
                                    vec![fvar("m"), nat_op("Nat.mod", fvar("n"), fvar("m"))],
                                ),
                            ),
                        ),
                    ),
                    nat_succ(nat_op("Nat.add", fvar("n"), fvar("m"))),
                ),
                vec![fvar("n"), fvar("m")],
            ),
        ),
    )
});

/// Bitwise operations, recursing on a fuel bound of `n` (at
/// least the bit length of `n`, and zero only when `n` is zero)
/// and halving both
/// operands at each step. `bit` combines the two lowest bits
/// (each `0` or `1`) into the lowest result bit. When the fuel
/// runs out both operands are zero; `zero_is_identity` selects
/// returning the remaining second operand instead, which is the
/// same value then and keeps the recursion short when the first
/// operand is zero.
fn bitwise_spec(
    name: &str,
    zero_is_identity: bool,
    bit: fn(crate::ast::expr::Expr, crate::ast::expr::Expr) -> crate::ast::expr::Expr,
) -> DefinitionSpec {
    let two = || nat_succ(nat_succ(const_("Nat.zero")));
    let pair_ty = || pi(vec![("_", nat_ty()), ("_", nat_ty())], nat_ty());
    def_spec(
        name,
        nat_binary_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            app(
                nat_rec_to(
                    lam(vec![("_", nat_ty())], pair_ty()),
                    if zero_is_identity {
                        lam(vec![("_", nat_ty()), ("m", nat_ty())], fvar("m"))
                    } else {
                        lam(vec![("_", nat_ty()), ("_", nat_ty())], const_("Nat.zero"))
                    },
                    lam(
                        vec![
                            ("_", nat_ty()),
                            ("ih", pair_ty()),
                            ("n", nat_ty()),
                            ("m", nat_ty()),
                        ],
                        nat_op(
                            "Nat.add",
                            bit(
                                nat_op("Nat.mod", fvar("n"), two()),
                                nat_op("Nat.mod", fvar("m"), two()),
                            ),
                            nat_op(
                                "Nat.mul",
                                two(),
                                app(
                                    fvar("ih"),
                                    vec![
                                        nat_op("Nat.div", fvar("n"), two()),
                                        nat_op("Nat.div", fvar("m"), two()),
                                    ],
                                ),
                            ),
                        ),
                    ),
                    fvar("n"),
                ),
                vec![fvar("n"), fvar("m")],
            ),
        ),
    )
}

pub(crate) static NAT_LAND_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| bitwise_spec("Nat.land", false, |a, b| nat_op("Nat.mul", a, b)));

pub(crate) static NAT_LOR_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    bitwise_spec("Nat.lor", true, |a, b| {
        nat_op(
            "Nat.sub",
            nat_op("Nat.add", a.clone(), b.clone()),
            nat_op("Nat.mul", a, b),
        )
    })
});

pub(crate) static NAT_XOR_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    bitwise_spec("Nat.xor", true, |a, b| {
        nat_op(
            "Nat.sub",
            nat_op("Nat.add", a.clone(), b.clone()),
            nat_op(
                "Nat.mul",
                nat_succ(nat_succ(const_("Nat.zero"))),
                nat_op("Nat.mul", a, b),
            ),
        )
    })
});

/// `n * 2 ^ m`.
pub(crate) static NAT_SHIFT_LEFT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.shiftLeft",
        nat_binary_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_op(
                "Nat.mul",
                fvar("n"),
                nat_op("Nat.pow", nat_succ(nat_succ(const_("Nat.zero"))), fvar("m")),
            ),
        ),
    )
});

/// `n / 2 ^ m` (floor division, as `Nat.div`).
pub(crate) static NAT_SHIFT_RIGHT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Nat.shiftRight",
        nat_binary_ty(),
        lam(
            vec![("n", nat_ty()), ("m", nat_ty())],
            nat_op(
                "Nat.div",
                fvar("n"),
                nat_op("Nat.pow", nat_succ(nat_succ(const_("Nat.zero"))), fvar("m")),
            ),
        ),
    )
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("NAT_SPEC", NAT_SPEC.clone())?;
    m.add("NAT_ADD_SPEC", NAT_ADD_SPEC.clone())?;
    m.add("NAT_SUB_SPEC", NAT_SUB_SPEC.clone())?;
    m.add("NAT_MUL_SPEC", NAT_MUL_SPEC.clone())?;
    m.add("NAT_MOD_SPEC", NAT_MOD_SPEC.clone())?;
    m.add("NAT_DIV_SPEC", NAT_DIV_SPEC.clone())?;
    m.add("NAT_LE_SPEC", NAT_LE_SPEC.clone())?;
    m.add("NAT_POW_SPEC", NAT_POW_SPEC.clone())?;
    m.add("NAT_EQB_SPEC", NAT_EQB_SPEC.clone())?;
    m.add("NAT_LEB_SPEC", NAT_LEB_SPEC.clone())?;
    m.add("NAT_LTB_SPEC", NAT_LTB_SPEC.clone())?;
    m.add("NAT_GEB_SPEC", NAT_GEB_SPEC.clone())?;
    m.add("NAT_GTB_SPEC", NAT_GTB_SPEC.clone())?;
    m.add("NAT_NEQB_SPEC", NAT_NEQB_SPEC.clone())?;
    m.add("NAT_PRED_SPEC", NAT_PRED_SPEC.clone())?;
    m.add("NAT_GCD_SPEC", NAT_GCD_SPEC.clone())?;
    m.add("NAT_LAND_SPEC", NAT_LAND_SPEC.clone())?;
    m.add("NAT_LOR_SPEC", NAT_LOR_SPEC.clone())?;
    m.add("NAT_XOR_SPEC", NAT_XOR_SPEC.clone())?;
    m.add("NAT_SHIFT_LEFT_SPEC", NAT_SHIFT_LEFT_SPEC.clone())?;
    m.add("NAT_SHIFT_RIGHT_SPEC", NAT_SHIFT_RIGHT_SPEC.clone())?;
    Ok(())
}
