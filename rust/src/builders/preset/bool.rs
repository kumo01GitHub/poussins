//! `Bool` bundle specifications.
//!
//! The operations are the mathematical boolean operations on the
//! two constructors. They are ordinary definitions, not
//! primitive: `Bool` itself is not primitive, and computation on
//! constructors is by iota reduction. This is not the Python
//! reading of `and` / `or` / `not`, which short-circuits and
//! returns an operand; here both operands are `Bool` values and
//! the result is a `Bool`.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::builders::expr::spec_expr::{
    bool_cases_on_to, bool_ty, const_, fvar, lam, pi, sort_type,
};
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

pub(crate) static BOOL_SPEC: LazyLock<InductiveSpec> = LazyLock::new(|| InductiveSpec {
    name: "Bool".to_string(),
    ty: sort_type(),
    constructors: vec![
        ("Bool.true".to_string(), bool_ty()),
        ("Bool.false".to_string(), bool_ty()),
    ],
});

fn bool_lit(value: bool) -> Expr {
    const_(if value { "Bool.true" } else { "Bool.false" })
}

fn def_spec(name: &str, ty: Expr, value: Expr) -> DefinitionSpec {
    DefinitionSpec {
        name: name.to_string(),
        ty,
        value,
        is_opaque: false,
    }
}

fn bool_binary_ty() -> Expr {
    pi(vec![("a", bool_ty()), ("b", bool_ty())], bool_ty())
}

/// Conjunction of the two constructors.
pub(crate) static BOOL_AND_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Bool.and",
        bool_binary_ty(),
        lam(
            vec![("a", bool_ty()), ("b", bool_ty())],
            bool_cases_on_to(bool_ty(), fvar("a"), fvar("b"), bool_lit(false)),
        ),
    )
});

/// Disjunction of the two constructors.
pub(crate) static BOOL_OR_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Bool.or",
        bool_binary_ty(),
        lam(
            vec![("a", bool_ty()), ("b", bool_ty())],
            bool_cases_on_to(bool_ty(), fvar("a"), bool_lit(true), fvar("b")),
        ),
    )
});

/// Negation of a constructor.
pub(crate) static BOOL_NOT_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Bool.not",
        pi(vec![("a", bool_ty())], bool_ty()),
        lam(
            vec![("a", bool_ty())],
            bool_cases_on_to(bool_ty(), fvar("a"), bool_lit(false), bool_lit(true)),
        ),
    )
});

/// Exclusive disjunction of the two constructors.
pub(crate) static BOOL_XOR_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| {
    def_spec(
        "Bool.xor",
        bool_binary_ty(),
        lam(
            vec![("a", bool_ty()), ("b", bool_ty())],
            bool_cases_on_to(
                bool_ty(),
                fvar("a"),
                bool_cases_on_to(bool_ty(), fvar("b"), bool_lit(false), bool_lit(true)),
                fvar("b"),
            ),
        ),
    )
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("BOOL_SPEC", BOOL_SPEC.clone())?;
    m.add("BOOL_AND_SPEC", BOOL_AND_SPEC.clone())?;
    m.add("BOOL_OR_SPEC", BOOL_OR_SPEC.clone())?;
    m.add("BOOL_NOT_SPEC", BOOL_NOT_SPEC.clone())?;
    m.add("BOOL_XOR_SPEC", BOOL_XOR_SPEC.clone())?;
    Ok(())
}
