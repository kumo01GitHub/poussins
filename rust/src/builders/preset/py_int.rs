//! `PyInt` bundle specifications: the software wrapper over `Int`.
//!
//! The architecture is that software wraps mathematics: `PyInt`
//! is its own inductive declaration, `PyInt.mk (value : Int)`,
//! wrapping the mathematical `Int`, rather than the same
//! declaration read two ways. Splitting only the operations
//! would tangle the dependency reading needed for software
//! correspondence, so the declaration itself is split. `PyInt`
//! is not primitive; acceleration still fires underneath, since
//! unfolding a `PyInt` operation and peeling `PyInt.mk` reaches
//! the primitive `Int` operations on literals.
//!
//! Every operation is defined by peeling both operands, calling
//! the `Int` operation, and wrapping the result back. Where the
//! Python reading differs -- division, modulo, and shifts --
//! the wrapper definition itself carries the deviation: it
//! checks the denominator or shift count and returns
//! `Result PyInt PyException` (`PyInt.divmod` returns the
//! pair as `Result (Prod PyInt PyInt) PyException`), composing
//! the mathematical
//! `Int` operation underneath. There are no Python-semantics
//! operations on `Int`; primitive operations live only on the
//! canonical side.
//! `PyInt.pow` is the one operation crossing to `PyFloat`:
//! Python `**` takes a `PyInt` exponent, a non-negative
//! exponent stays an exact `PyInt`, and a negative exponent
//! returns a `float`, so the result is
//! `Result (Sum PyInt PyFloat) PyException`, with the
//! zero base at a negative exponent the
//! `PyException.zeroDivisionError` result. The negative side
//! is the exact rational `1 / |a| ^ |b|` rounded to binary64
//! nearest even, composed from the canonical `Nat.pow`,
//! `Float.reciprocalNat`, and `Float.neg` for the sign; no
//! general `Float` power is used. Because the definition
//! needs `Sum`, `PyFloat`, and the `Float` declarations, it
//! accompanies the Float bundle rather than the Int bundle:
//! the bundle dependency order runs Int, then String, then
//! Float, and the Float bundle is where those dependencies
//! are complete (it builds on the String bundle, which
//! brings `PyInt` in).
//! The bridges to the mathematical side are `PyInt.toInt` and
//! `PyInt.ofInt`. `PyInt.ofFloat` is Python `int(float)`: it
//! composes the canonical `Int.ofFloat`, turning an infinity
//! into the `overflowError` result and a NaN into the
//! `valueError` result Python raises.

use pyo3::prelude::*;

use std::sync::LazyLock;

use super::helper::{bool_const, def_spec, nat_op, result_ok};
use crate::ast::expr::{Expr, Literal};
use crate::builders::expr::spec_expr::{
    app, bool_cases_on_to, bool_ty, const_, const_at, float_ty, fvar, int_cases_on_to, int_ty, lam,
    nat_succ, nat_ty, pi, sort_type, type_level,
};
use crate::elaborator::declaration::cases_on_name;
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

fn py_int_ty() -> Expr {
    const_("PyInt")
}

fn result_py_int_exception_ty() -> Expr {
    app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![py_int_ty(), const_("PyException")],
    )
}

fn prod_py_int_ty() -> Expr {
    app(
        const_at("Prod", vec![type_level(), type_level()]),
        vec![py_int_ty(), py_int_ty()],
    )
}

fn result_prod_py_int_exception_ty() -> Expr {
    app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![prod_py_int_ty(), const_("PyException")],
    )
}

fn py_float_ty() -> Expr {
    const_("PyFloat")
}

fn sum_py_int_py_float_ty() -> Expr {
    app(
        const_at("Sum", vec![type_level(), type_level()]),
        vec![py_int_ty(), py_float_ty()],
    )
}

fn result_sum_py_int_py_float_exception_ty() -> Expr {
    app(
        const_at("Result", vec![type_level(), type_level()]),
        vec![sum_py_int_py_float_ty(), const_("PyException")],
    )
}

fn sum_inl(value: Expr) -> Expr {
    app(
        const_at("Sum.inl", vec![type_level(), type_level()]),
        vec![py_int_ty(), py_float_ty(), value],
    )
}

fn sum_inr(value: Expr) -> Expr {
    app(
        const_at("Sum.inr", vec![type_level(), type_level()]),
        vec![py_int_ty(), py_float_ty(), value],
    )
}

fn nat_lit(value: u64) -> Expr {
    Expr::lit(Literal::Nat(value.into()))
}

pub(crate) static PY_INT_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "PyInt".to_string(),
    ty: sort_type(),
    constructors: vec![(
        "PyInt.mk".to_string(),
        pi(vec![("value", int_ty())], py_int_ty()),
    )],
});

/// Peel a `PyInt` with `PyInt.casesOn`, binding the wrapped `Int`
/// as `binder` in `body`.
fn peel(result: Expr, major: Expr, binder: &str, body: Expr) -> Expr {
    app(
        const_at(&cases_on_name("PyInt"), vec![type_level()]),
        vec![
            lam(vec![("_", py_int_ty())], result),
            major,
            lam(vec![(binder, int_ty())], body),
        ],
    )
}

fn wrap(value: Expr) -> Expr {
    app(const_("PyInt.mk"), vec![value])
}

fn int_op(name: &str, a: Expr, b: Expr) -> Expr {
    app(const_(name), vec![a, b])
}

/// `fun a b => PyInt.mk (Int.<op> a.value b.value)`.
fn binary_wrap(int_op_name: &str) -> Expr {
    lam(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        peel(
            py_int_ty(),
            fvar("a"),
            "x",
            peel(
                py_int_ty(),
                fvar("b"),
                "y",
                wrap(int_op(int_op_name, fvar("x"), fvar("y"))),
            ),
        ),
    )
}

/// `fun a b => Int.<op> a.value b.value` for `Bool`-returning
/// comparisons.
fn binary_bool(int_op_name: &str) -> Expr {
    lam(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        peel(
            bool_ty(),
            fvar("a"),
            "x",
            peel(
                bool_ty(),
                fvar("b"),
                "y",
                int_op(int_op_name, fvar("x"), fvar("y")),
            ),
        ),
    )
}

/// `Result.error` carrying the named `PyException` constructor
/// with the given message, at `Result ok_ty PyException`.
fn result_error(ok_ty: Expr, constructor: &str, message: &str) -> Expr {
    app(
        const_at("Result.error", vec![type_level(), type_level()]),
        vec![
            ok_ty,
            const_("PyException"),
            app(
                const_(constructor),
                vec![Expr::lit(Literal::String(
                    message.chars().map(|c| c as u32).collect(),
                ))],
            ),
        ],
    )
}

/// `fun a b => if Int.eqb b.value 0 then error else
/// ok (PyInt.mk (Int.<op> a.value b.value))`, returning
/// `Result PyInt PyException`. The zero-denominator check is
/// the Python deviation; the mathematical operation underneath
/// is primitive, so acceleration fires through the unfolding.
fn binary_checked(int_op_name: &str, message: &str) -> Expr {
    let zero = app(const_("Int.ofNat"), vec![const_("Nat.zero")]);
    lam(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        peel(
            result_py_int_exception_ty(),
            fvar("a"),
            "x",
            peel(
                result_py_int_exception_ty(),
                fvar("b"),
                "y",
                bool_cases_on_to(
                    result_py_int_exception_ty(),
                    int_op("Int.eqb", fvar("y"), zero),
                    result_error(py_int_ty(), "PyException.zeroDivisionError", message),
                    result_ok(py_int_ty(), wrap(int_op(int_op_name, fvar("x"), fvar("y")))),
                ),
            ),
        ),
    )
}

/// `fun a b => if Int.eqb b.value 0 then error else
/// ok (Prod.mk (PyInt.mk (Int.div a.value b.value))
/// (PyInt.mk (Int.mod a.value b.value)))`, returning
/// `Result (Prod PyInt PyInt) PyException`: Python `divmod`.
/// The pair is built from the same mathematical operations
/// `PyInt.div` / `PyInt.mod` compose, so acceleration fires
/// through the unfolding on both components.
fn binary_divmod() -> Expr {
    let zero = app(const_("Int.ofNat"), vec![const_("Nat.zero")]);
    let pair = app(
        const_at("Prod.mk", vec![type_level(), type_level()]),
        vec![
            py_int_ty(),
            py_int_ty(),
            wrap(int_op("Int.div", fvar("x"), fvar("y"))),
            wrap(int_op("Int.mod", fvar("x"), fvar("y"))),
        ],
    );
    lam(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        peel(
            result_prod_py_int_exception_ty(),
            fvar("a"),
            "x",
            peel(
                result_prod_py_int_exception_ty(),
                fvar("b"),
                "y",
                bool_cases_on_to(
                    result_prod_py_int_exception_ty(),
                    int_op("Int.eqb", fvar("y"), zero),
                    result_error(
                        prod_py_int_ty(),
                        "PyException.zeroDivisionError",
                        "integer division or modulo by zero",
                    ),
                    result_ok(prod_py_int_ty(), pair),
                ),
            ),
        ),
    )
}

/// `fun a b => match b.value with | Int.ofNat n =>
/// ok (PyInt.mk (Int.<op> a.value n)) | Int.negSucc _ =>
/// error`, returning `Result PyInt PyException`. Python takes
/// an `Int` shift amount and raises `ValueError` for a
/// negative count; the mathematical shift takes a `Nat`.
fn binary_shift(int_op_name: &str) -> Expr {
    lam(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        peel(
            result_py_int_exception_ty(),
            fvar("a"),
            "x",
            peel(
                result_py_int_exception_ty(),
                fvar("b"),
                "y",
                int_cases_on_to(
                    result_py_int_exception_ty(),
                    fvar("y"),
                    lam(
                        vec![("n", nat_ty())],
                        result_ok(py_int_ty(), wrap(int_op(int_op_name, fvar("x"), fvar("n")))),
                    ),
                    lam(
                        vec![("_", nat_ty())],
                        result_error(
                            py_int_ty(),
                            "PyException.valueError",
                            "negative shift count",
                        ),
                    ),
                ),
            ),
        ),
    )
}

fn binary_ty() -> Expr {
    pi(vec![("a", py_int_ty()), ("b", py_int_ty())], py_int_ty())
}

fn comparison_ty() -> Expr {
    pi(vec![("a", py_int_ty()), ("b", py_int_ty())], bool_ty())
}

fn result_ty() -> Expr {
    pi(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        result_py_int_exception_ty(),
    )
}

/// The bridge to the mathematical side: peel the wrapper.
pub(crate) static PY_INT_TO_INT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.toInt",
        pi(vec![("a", py_int_ty())], int_ty()),
        lam(
            vec![("a", py_int_ty())],
            peel(int_ty(), fvar("a"), "value", fvar("value")),
        ),
    )
});

/// The bridge from the mathematical side: wrap the value.
pub(crate) static PY_INT_OF_INT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.ofInt",
        pi(vec![("value", int_ty())], py_int_ty()),
        lam(vec![("value", int_ty())], wrap(fvar("value"))),
    )
});

pub(crate) static PY_INT_ADD_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.add", binary_ty(), binary_wrap("Int.add")));

pub(crate) static PY_INT_SUB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.sub", binary_ty(), binary_wrap("Int.sub")));

pub(crate) static PY_INT_MUL_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.mul", binary_ty(), binary_wrap("Int.mul")));

pub(crate) static PY_INT_EQB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.eqb", comparison_ty(), binary_bool("Int.eqb")));

pub(crate) static PY_INT_LEB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.leb", comparison_ty(), binary_bool("Int.leb")));

pub(crate) static PY_INT_LTB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.ltb", comparison_ty(), binary_bool("Int.ltb")));

pub(crate) static PY_INT_GEB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.geb", comparison_ty(), binary_bool("Int.geb")));

pub(crate) static PY_INT_GTB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.gtb", comparison_ty(), binary_bool("Int.gtb")));

pub(crate) static PY_INT_NEQB_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.neqb", comparison_ty(), binary_bool("Int.neqb")));

pub(crate) static PY_INT_GCD_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.gcd", binary_ty(), binary_wrap("Int.gcd")));

pub(crate) static PY_INT_LAND_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.land", binary_ty(), binary_wrap("Int.land")));

pub(crate) static PY_INT_LOR_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.lor", binary_ty(), binary_wrap("Int.lor")));

pub(crate) static PY_INT_XOR_SPEC: LazyLock<DefinitionSpec> =
    LazyLock::new(|| def_spec("PyInt.xor", binary_ty(), binary_wrap("Int.xor")));

/// The `Float` value of the exact rational
/// `1 / mag ^ k` with the given sign, rounded to binary64
/// nearest even (subnormal results and underflow to a signed
/// zero included), for `mag >= 1` and `k >= 1`. The rounding
/// is the canonical `Float.reciprocalNat` over `Nat.pow`,
/// with `Float.neg` carrying the sign; both accelerate
/// underneath on literals. When `mag >= 2` and `k >= 1075`
/// the exact value is at most `2 ^ -1075`, half the smallest
/// subnormal, so it rounds to a signed zero (the halfway
/// case `2 ^ -1075` itself rounds to the even zero); stating
/// that case directly keeps a huge exponent from
/// materializing `mag ^ k` only to underflow.
fn reciprocal_pow_float(sign: Expr, mag: Expr, k: Expr) -> Expr {
    let underflows = app(
        const_("Bool.and"),
        vec![
            nat_op("Nat.leb", nat_lit(1075), k.clone()),
            nat_op("Nat.leb", nat_lit(2), mag.clone()),
        ],
    );
    let signed_zero = app(
        const_("Float.mk"),
        vec![sign.clone(), const_("Nat.zero"), const_("Nat.zero")],
    );
    let reciprocal = app(
        const_("Float.reciprocalNat"),
        vec![nat_op("Nat.pow", mag, k)],
    );
    let signed = bool_cases_on_to(
        float_ty(),
        sign,
        app(const_("Float.neg"), vec![reciprocal.clone()]),
        reciprocal,
    );
    bool_cases_on_to(float_ty(), underflows, signed_zero, signed)
}

/// `fun a b => match b.value with | Int.ofNat n =>
/// ok (Sum.inl (PyInt.mk (Int.pow a.value n)))
/// | Int.negSucc m => match a.value with
///   | Int.ofNat 0 => error
///   | Int.ofNat mag => ok (Sum.inr (PyFloat.mk (1 / mag ^ (m + 1))))
///   | Int.negSucc magPred =>
///     ok (Sum.inr (PyFloat.mk (-(1 / (magPred + 1) ^ (m + 1))
///       when m + 1 is odd)))`, returning
/// `Result (Sum PyInt PyFloat) PyException`: Python `**`.
/// The non-negative side is the exact mathematical power; the
/// negative side is the exact reciprocal power rounded to
/// binary64, as `reciprocal_pow_float` states.
fn pow_value() -> Expr {
    let result_ty = result_sum_py_int_py_float_exception_ty();
    let k = || nat_succ(fvar("m"));
    let negative = int_cases_on_to(
        result_ty.clone(),
        fvar("x"),
        lam(
            vec![("mag", nat_ty())],
            bool_cases_on_to(
                result_ty.clone(),
                nat_op("Nat.eqb", fvar("mag"), const_("Nat.zero")),
                result_error(
                    sum_py_int_py_float_ty(),
                    "PyException.zeroDivisionError",
                    "0.0 cannot be raised to a negative power",
                ),
                result_ok(
                    sum_py_int_py_float_ty(),
                    sum_inr(app(
                        const_("PyFloat.mk"),
                        vec![reciprocal_pow_float(bool_const(false), fvar("mag"), k())],
                    )),
                ),
            ),
        ),
        lam(
            vec![("magPred", nat_ty())],
            result_ok(
                sum_py_int_py_float_ty(),
                sum_inr(app(
                    const_("PyFloat.mk"),
                    vec![reciprocal_pow_float(
                        nat_op("Nat.eqb", nat_op("Nat.mod", k(), nat_lit(2)), nat_lit(1)),
                        nat_succ(fvar("magPred")),
                        k(),
                    )],
                )),
            ),
        ),
    );
    lam(
        vec![("a", py_int_ty()), ("b", py_int_ty())],
        peel(
            result_ty.clone(),
            fvar("a"),
            "x",
            peel(
                result_ty.clone(),
                fvar("b"),
                "y",
                int_cases_on_to(
                    result_ty.clone(),
                    fvar("y"),
                    lam(
                        vec![("n", nat_ty())],
                        result_ok(
                            sum_py_int_py_float_ty(),
                            sum_inl(wrap(int_op("Int.pow", fvar("x"), fvar("n")))),
                        ),
                    ),
                    lam(vec![("m", nat_ty())], negative),
                ),
            ),
        ),
    )
}

pub(crate) static PY_INT_POW_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.pow",
        pi(
            vec![("a", py_int_ty()), ("b", py_int_ty())],
            result_sum_py_int_py_float_exception_ty(),
        ),
        pow_value(),
    )
});

pub(crate) static PY_INT_NEG_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.neg",
        pi(vec![("a", py_int_ty())], py_int_ty()),
        lam(
            vec![("a", py_int_ty())],
            peel(
                py_int_ty(),
                fvar("a"),
                "value",
                wrap(app(const_("Int.neg"), vec![fvar("value")])),
            ),
        ),
    )
});

pub(crate) static PY_INT_ABS_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.abs",
        pi(vec![("a", py_int_ty())], py_int_ty()),
        lam(
            vec![("a", py_int_ty())],
            peel(
                py_int_ty(),
                fvar("a"),
                "value",
                wrap(app(const_("Int.abs"), vec![fvar("value")])),
            ),
        ),
    )
});

pub(crate) static PY_INT_DIV_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.div",
        result_ty(),
        binary_checked("Int.div", "integer division or modulo by zero"),
    )
});

pub(crate) static PY_INT_MOD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.mod",
        result_ty(),
        binary_checked("Int.mod", "integer modulo by zero"),
    )
});

pub(crate) static PY_INT_DIVMOD_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.divmod",
        pi(
            vec![("a", py_int_ty()), ("b", py_int_ty())],
            result_prod_py_int_exception_ty(),
        ),
        binary_divmod(),
    )
});

pub(crate) static PY_INT_SHIFT_LEFT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.shiftLeft",
        result_ty(),
        binary_shift("Int.shiftLeft"),
    )
});

pub(crate) static PY_INT_SHIFT_RIGHT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "PyInt.shiftRight",
        result_ty(),
        binary_shift("Int.shiftRight"),
    )
});

/// Peel a `PyFloat` with `PyFloat.casesOn`, binding the
/// wrapped `Float` as `binder` in `body`.
fn peel_py_float(result: Expr, major: Expr, binder: &str, body: Expr) -> Expr {
    app(
        const_at(&cases_on_name("PyFloat"), vec![type_level()]),
        vec![
            lam(vec![("_", py_float_ty())], result),
            major,
            lam(vec![(binder, float_ty())], body),
        ],
    )
}

/// Python `int(float)`: truncation toward zero through the
/// canonical `Int.ofFloat`. Its `Option.none` covers both an
/// infinity and a NaN, which Python raises as different
/// exceptions, so the NaN case is checked first with
/// `Float.neqb` (true exactly for a NaN operand); a remaining
/// `Option.none` is an infinity and becomes the
/// `overflowError` result. An ordinary definition composing
/// the canonical conversion; acceleration fires through the
/// unfolding on `Int.ofFloat` underneath.
pub(crate) static PY_INT_OF_FLOAT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    let result_ty = result_py_int_exception_ty();
    let option_int_ty = app(const_at("Option", vec![type_level()]), vec![int_ty()]);
    let converted = app(
        const_at(&cases_on_name("Option"), vec![type_level(), type_level()]),
        vec![
            int_ty(),
            lam(vec![("_", option_int_ty)], result_ty.clone()),
            app(const_("Int.ofFloat"), vec![fvar("value")]),
            result_error(
                py_int_ty(),
                "PyException.overflowError",
                "cannot convert float infinity to integer",
            ),
            lam(
                vec![("truncated", int_ty())],
                result_ok(py_int_ty(), wrap(fvar("truncated"))),
            ),
        ],
    );
    let checked = bool_cases_on_to(
        result_ty.clone(),
        app(const_("Float.neqb"), vec![fvar("value"), fvar("value")]),
        result_error(
            py_int_ty(),
            "PyException.valueError",
            "cannot convert float NaN to integer",
        ),
        converted,
    );
    def_spec(
        "PyInt.ofFloat",
        pi(vec![("a", py_float_ty())], result_ty.clone()),
        lam(
            vec![("a", py_float_ty())],
            peel_py_float(result_ty, fvar("a"), "value", checked),
        ),
    )
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("PY_INT_SPEC", PY_INT_SPEC.clone())?;
    m.add("PY_INT_TO_INT_SPEC", PY_INT_TO_INT_SPEC.clone())?;
    m.add("PY_INT_OF_INT_SPEC", PY_INT_OF_INT_SPEC.clone())?;
    m.add("PY_INT_ADD_SPEC", PY_INT_ADD_SPEC.clone())?;
    m.add("PY_INT_SUB_SPEC", PY_INT_SUB_SPEC.clone())?;
    m.add("PY_INT_MUL_SPEC", PY_INT_MUL_SPEC.clone())?;
    m.add("PY_INT_EQB_SPEC", PY_INT_EQB_SPEC.clone())?;
    m.add("PY_INT_LEB_SPEC", PY_INT_LEB_SPEC.clone())?;
    m.add("PY_INT_LTB_SPEC", PY_INT_LTB_SPEC.clone())?;
    m.add("PY_INT_GEB_SPEC", PY_INT_GEB_SPEC.clone())?;
    m.add("PY_INT_GTB_SPEC", PY_INT_GTB_SPEC.clone())?;
    m.add("PY_INT_NEQB_SPEC", PY_INT_NEQB_SPEC.clone())?;
    m.add("PY_INT_GCD_SPEC", PY_INT_GCD_SPEC.clone())?;
    m.add("PY_INT_LAND_SPEC", PY_INT_LAND_SPEC.clone())?;
    m.add("PY_INT_LOR_SPEC", PY_INT_LOR_SPEC.clone())?;
    m.add("PY_INT_XOR_SPEC", PY_INT_XOR_SPEC.clone())?;
    m.add("PY_INT_POW_SPEC", PY_INT_POW_SPEC.clone())?;
    m.add("PY_INT_NEG_SPEC", PY_INT_NEG_SPEC.clone())?;
    m.add("PY_INT_ABS_SPEC", PY_INT_ABS_SPEC.clone())?;
    m.add("PY_INT_DIV_SPEC", PY_INT_DIV_SPEC.clone())?;
    m.add("PY_INT_MOD_SPEC", PY_INT_MOD_SPEC.clone())?;
    m.add("PY_INT_DIVMOD_SPEC", PY_INT_DIVMOD_SPEC.clone())?;
    m.add("PY_INT_SHIFT_LEFT_SPEC", PY_INT_SHIFT_LEFT_SPEC.clone())?;
    m.add("PY_INT_SHIFT_RIGHT_SPEC", PY_INT_SHIFT_RIGHT_SPEC.clone())?;
    m.add("PY_INT_OF_FLOAT_SPEC", PY_INT_OF_FLOAT_SPEC.clone())?;
    Ok(())
}
