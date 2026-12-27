//! `String` bundle specifications.
//!
//! `String` is the definition `List UnicodeCodePoint`, matching the
//! values of Python `str`: lone surrogates are ordinary code points,
//! and encodability (for example to UTF-8) is a predicate on strings
//! rather than a separate type. `UnicodeCodePoint` stays an ordinary
//! inductive generated through the elaborator, constructors included;
//! only `String` and its accelerated operations are primitive.

use std::sync::LazyLock;

use pyo3::prelude::*;

use crate::ast::expr::{Expr, Literal, UNICODE_CODE_POINT_MAX};
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

use crate::builders::expr::spec_expr::{
    app, code_point_ty, const_, const_at, fvar, lam, list_code_point_ty, list_rec, nat_ty, pi,
    sort_type, string_ty, type_level,
};

pub(crate) static UNICODE_CODE_POINT_SPEC: LazyLock<InductiveSpec> =
    LazyLock::new(|| InductiveSpec {
        name: "UnicodeCodePoint".to_string(),
        ty: sort_type(),
        constructors: vec![(
            "UnicodeCodePoint.mk".to_string(),
            pi(
                vec![
                    ("value", nat_ty()),
                    (
                        "le_max",
                        app(
                            const_("Nat.le"),
                            vec![
                                fvar("value"),
                                Expr::lit(Literal::Nat((u64::from(UNICODE_CODE_POINT_MAX)).into())),
                            ],
                        ),
                    ),
                ],
                code_point_ty(),
            ),
        )],
    });

pub(crate) static STRING_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "String".to_string(),
    ty: sort_type(),
    value: list_code_point_ty(),
    is_opaque: false,
});

pub(crate) static STRING_APPEND_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "String.append".to_string(),
    ty: pi(vec![("s", string_ty()), ("t", string_ty())], string_ty()),
    value: lam(
        vec![("s", string_ty()), ("t", string_ty())],
        list_rec(
            string_ty(),
            fvar("t"),
            lam(
                vec![
                    ("head", code_point_ty()),
                    ("tail", list_code_point_ty()),
                    ("ih", string_ty()),
                ],
                app(
                    const_at("List.cons", vec![type_level()]),
                    vec![code_point_ty(), fvar("head"), fvar("ih")],
                ),
            ),
            fvar("s"),
        ),
    ),
    is_opaque: false,
});

pub(crate) static STRING_LENGTH_SPEC: LazyLock<DefinitionSpec> = LazyLock::new(|| DefinitionSpec {
    name: "String.length".to_string(),
    ty: pi(vec![("s", string_ty())], nat_ty()),
    value: lam(
        vec![("s", string_ty())],
        list_rec(
            nat_ty(),
            const_("Nat.zero"),
            lam(
                vec![
                    ("head", code_point_ty()),
                    ("tail", list_code_point_ty()),
                    ("ih", nat_ty()),
                ],
                app(const_("Nat.succ"), vec![fvar("ih")]),
            ),
            fvar("s"),
        ),
    ),
    is_opaque: false,
});

/// Register this module's specifications with Python. The
/// specifications are public and re-exported from the Python
/// library; a specification carries no primitive information.
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("UNICODE_CODE_POINT_SPEC", UNICODE_CODE_POINT_SPEC.clone())?;
    m.add("STRING_SPEC", STRING_SPEC.clone())?;
    m.add("STRING_APPEND_SPEC", STRING_APPEND_SPEC.clone())?;
    m.add("STRING_LENGTH_SPEC", STRING_LENGTH_SPEC.clone())?;
    Ok(())
}
