//! Declaration specification construction helpers for the preset
//! bundles.
//!
//! The helpers here are used only inside `preset`, so they live in
//! this module rather than in a wider builders module: adding a
//! declaration to a bundle does not require copying the same
//! construction boilerplate into each bundle file.

use crate::ast::expr::{Expr, Literal};
use crate::builders::expr::spec_expr::{app, bool_ty, const_, const_at, nat_ty, pi, type_level};
use crate::elaborator::spec::DefinitionSpec;

/// Build a non-opaque definition specification.
pub(crate) fn def_spec(name: &str, ty: Expr, value: Expr) -> DefinitionSpec {
    DefinitionSpec {
        name: name.to_string(),
        ty,
        value,
        is_opaque: false,
    }
}

/// A `Bool` constructor value.
pub(crate) fn bool_const(value: bool) -> Expr {
    const_(if value { "Bool.true" } else { "Bool.false" })
}

/// Apply a binary `Nat` operation constant.
pub(crate) fn nat_op(name: &str, a: Expr, b: Expr) -> Expr {
    app(const_(name), vec![a, b])
}

/// `Nat -> Nat -> Bool`.
pub(crate) fn nat_binary_bool_ty() -> Expr {
    pi(vec![("n", nat_ty()), ("m", nat_ty())], bool_ty())
}

/// `Result.ok` at `Result ty PyException`.
pub(crate) fn result_ok(ty: Expr, value: Expr) -> Expr {
    app(
        const_at("Result.ok", vec![type_level(), type_level()]),
        vec![ty, const_("PyException"), value],
    )
}

/// `Result.error` carrying a `PyException.zeroDivisionError` with
/// the given message, at `Result ty PyException`.
pub(crate) fn result_zero_division_error(ty: Expr, message: &str) -> Expr {
    app(
        const_at("Result.error", vec![type_level(), type_level()]),
        vec![
            ty,
            const_("PyException"),
            app(
                const_("PyException.zeroDivisionError"),
                vec![Expr::lit(Literal::String(
                    message.chars().map(|c| c as u32).collect(),
                ))],
            ),
        ],
    )
}
