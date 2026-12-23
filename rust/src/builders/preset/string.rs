//! `String` bundle specifications.
//!
//! `String` is the definition `List UnicodeCodePoint`, matching the
//! values of Python `str`: lone surrogates are ordinary code points,
//! and encodability (for example to UTF-8) is a predicate on strings
//! rather than a separate type. `UnicodeCodePoint` stays an ordinary
//! inductive generated through the elaborator, constructors included;
//! only `String` and its accelerated operations are primitive.

use crate::ast::expr::{Expr, PrimitiveValue, UNICODE_CODE_POINT_MAX};
use crate::elaborator::declaration::rec_name;
use crate::elaborator::spec::{DefinitionSpec, InductiveSpec};

use super::common::nat_ty;
use super::{app, const_, const_at, fvar, lam, pi, sort_type, type_level};

fn code_point_ty() -> Expr {
    const_("UnicodeCodePoint")
}

fn string_ty() -> Expr {
    const_("String")
}

fn list_code_point_ty() -> Expr {
    app(const_at("List", vec![type_level()]), vec![code_point_ty()])
}

pub(crate) fn unicode_code_point_spec() -> InductiveSpec {
    InductiveSpec {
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
                                Expr::prim(PrimitiveValue::Nat(u64::from(UNICODE_CODE_POINT_MAX))),
                            ],
                        ),
                    ),
                ],
                code_point_ty(),
            ),
        )],
    }
}

pub(crate) fn string_spec() -> DefinitionSpec {
    DefinitionSpec {
        name: "String".to_string(),
        ty: sort_type(),
        value: list_code_point_ty(),
        is_opaque: false,
    }
}

fn list_rec(motive_result: Expr, nil_case: Expr, cons_case: Expr, major: Expr) -> Expr {
    app(
        const_at(&rec_name("List"), vec![type_level(), type_level()]),
        vec![
            code_point_ty(),
            lam(vec![("_", list_code_point_ty())], motive_result),
            nil_case,
            cons_case,
            major,
        ],
    )
}

pub(crate) fn string_append_spec() -> DefinitionSpec {
    DefinitionSpec {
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
    }
}

pub(crate) fn string_length_spec() -> DefinitionSpec {
    DefinitionSpec {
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
    }
}
