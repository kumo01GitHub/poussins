//! `String` primitive operations and constructor-form synthesis.
//!
//! `String` is the definition `List UnicodeCodePoint`; its primitive
//! payload is the sequence of code points. The evaluators mirror the
//! bundle definitions of `String.append` and `String.length`.

use std::sync::Arc;

use crate::ast::expr::{Expr, PrimitiveValue, UNICODE_CODE_POINT_MAX};
use crate::ast::univ_level::UnivLevel;

use super::prim::PrimOp;

fn append(values: &[PrimitiveValue]) -> Option<PrimitiveValue> {
    match values {
        [PrimitiveValue::String(a), PrimitiveValue::String(b)] => {
            let mut code_points = Vec::with_capacity(a.len() + b.len());
            code_points.extend_from_slice(a);
            code_points.extend_from_slice(b);
            Some(PrimitiveValue::String(code_points))
        }
        _ => None,
    }
}

fn length(values: &[PrimitiveValue]) -> Option<PrimitiveValue> {
    match values {
        [PrimitiveValue::String(code_points)] => u64::try_from(code_points.len())
            .ok()
            .map(PrimitiveValue::Nat),
        _ => None,
    }
}

pub(crate) const OPS: &[PrimOp] = &[
    PrimOp {
        name: "String.append",
        arity: 2,
        eval: append,
    },
    PrimOp {
        name: "String.length",
        arity: 1,
        eval: length,
    },
];

/// One-step constructor form of a `String` primitive value:
/// `List.nil` for the empty string, otherwise `List.cons` with a
/// `UnicodeCodePoint.mk` head and the remaining primitive value as
/// tail. The bound proof is `Exists.intro (max - code) (Eq.refl max)`,
/// which type-checks against `Nat.le code max` by the `Nat.add`
/// acceleration. Callers gate this on `String` (and `Nat`) being
/// primitive in the environment, which the primitive bundle guarantees
/// for the accompanying declarations used here.
pub(crate) fn string_prim_constructor(code_points: &[u32]) -> Arc<Expr> {
    let type_level = || vec![UnivLevel::succ(Arc::new(UnivLevel::zero()))];
    let code_point_ty = Arc::new(Expr::const_("UnicodeCodePoint", vec![]));
    let Some((&code, rest)) = code_points.split_first() else {
        return Arc::new(Expr::app(
            Arc::new(Expr::const_("List.nil", type_level())),
            code_point_ty,
        ));
    };
    let max = u64::from(UNICODE_CODE_POINT_MAX);
    let code_nat = Arc::new(Expr::prim(PrimitiveValue::Nat(u64::from(code))));
    let predicate = Arc::new(Expr::lam(
        "k",
        Arc::new(Expr::const_("Nat", vec![])),
        Arc::new(Expr::app(
            Arc::new(Expr::app(
                Arc::new(Expr::app(
                    Arc::new(Expr::const_("Eq", type_level())),
                    Arc::new(Expr::const_("Nat", vec![])),
                )),
                Arc::new(Expr::app(
                    Arc::new(Expr::app(
                        Arc::new(Expr::const_("Nat.add", vec![])),
                        Arc::clone(&code_nat),
                    )),
                    Arc::new(Expr::bvar(0)),
                )),
            )),
            Arc::new(Expr::prim(PrimitiveValue::Nat(max))),
        )),
    ));
    let proof = Arc::new(Expr::app(
        Arc::new(Expr::app(
            Arc::new(Expr::app(
                Arc::new(Expr::app(
                    Arc::new(Expr::const_("Exists.intro", type_level())),
                    Arc::new(Expr::const_("Nat", vec![])),
                )),
                predicate,
            )),
            Arc::new(Expr::prim(PrimitiveValue::Nat(max - u64::from(code)))),
        )),
        Arc::new(Expr::app(
            Arc::new(Expr::app(
                Arc::new(Expr::const_("Eq.refl", type_level())),
                Arc::new(Expr::const_("Nat", vec![])),
            )),
            Arc::new(Expr::prim(PrimitiveValue::Nat(max))),
        )),
    ));
    let head = Arc::new(Expr::app(
        Arc::new(Expr::app(
            Arc::new(Expr::const_("UnicodeCodePoint.mk", vec![])),
            code_nat,
        )),
        proof,
    ));
    Arc::new(Expr::app(
        Arc::new(Expr::app(
            Arc::new(Expr::app(
                Arc::new(Expr::const_("List.cons", type_level())),
                code_point_ty,
            )),
            head,
        )),
        Arc::new(Expr::prim(PrimitiveValue::String(rest.to_vec()))),
    ))
}
