//! `String` primitive operations and constructor-form synthesis.
//!
//! `String` is the definition `List UnicodeCodePoint`; its primitive
//! payload is the sequence of code points. The evaluators mirror the
//! bundle definitions of `String.append` and `String.length`.

use std::sync::Arc;

use crate::ast::expr::{Expr, Literal, UNICODE_CODE_POINT_MAX};
use crate::ast::univ_level::UnivLevel;
use crate::environment::environment::Environment;
use crate::kernel::equality::is_def_eq_arc_ref;
use crate::kernel::reduction::whnf_arc;
use crate::state::goal::LocalDecl;

use super::prim::PrimOp;

fn append(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::String(a), Literal::String(b)] => {
            let mut code_points = Vec::with_capacity(a.len() + b.len());
            code_points.extend_from_slice(a);
            code_points.extend_from_slice(b);
            Some(Arc::new(Expr::lit(Literal::String(code_points))))
        }
        _ => None,
    }
}

fn length(values: &[Literal]) -> Option<Arc<Expr>> {
    match values {
        [Literal::String(code_points)] => u64::try_from(code_points.len())
            .ok()
            .map(|value| Arc::new(Expr::lit(Literal::Nat((value).into())))),
        _ => None,
    }
}

pub(crate) const OPS: &[PrimOp] = &[
    PrimOp {
        name: "String.append",
        eval: append,
    },
    PrimOp {
        name: "String.length",
        eval: length,
    },
];

/// One-step constructor form of a `String` literal:
/// `List.nil` for the empty string, otherwise `List.cons` with a
/// `UnicodeCodePoint.mk` head and the remaining literal as
/// tail. The bound proof is `Exists.intro (max - code) (Eq.refl max)`,
/// which type-checks against `Nat.le code max` by the `Nat.add`
/// acceleration. Callers gate this on `String` (and `Nat`) being
/// primitive in the environment, which the primitive bundle guarantees
/// for the accompanying declarations used here.
pub(crate) fn string_literal_constructor(code_points: &[u32]) -> Arc<Expr> {
    let type_level = || vec![UnivLevel::succ(Arc::new(UnivLevel::zero()))];
    let code_point_ty = Arc::new(Expr::const_("UnicodeCodePoint", vec![]));
    let Some((&code, rest)) = code_points.split_first() else {
        return Arc::new(Expr::app(
            Arc::new(Expr::const_("List.nil", type_level())),
            code_point_ty,
        ));
    };
    let max = u64::from(UNICODE_CODE_POINT_MAX);
    let code_nat = Arc::new(Expr::lit(Literal::Nat((u64::from(code)).into())));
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
            Arc::new(Expr::lit(Literal::Nat((max).into()))),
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
            Arc::new(Expr::lit(Literal::Nat((max - u64::from(code)).into()))),
        )),
        Arc::new(Expr::app(
            Arc::new(Expr::app(
                Arc::new(Expr::const_("Eq.refl", type_level())),
                Arc::new(Expr::const_("Nat", vec![])),
            )),
            Arc::new(Expr::lit(Literal::Nat((max).into()))),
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
        Arc::new(Expr::lit(Literal::String(rest.to_vec()))),
    ))
}

/// Check a `String` literal against `List UnicodeCodePoint`
/// constructor form, peeling one `List.cons` at a time. The head
/// must reduce to `UnicodeCodePoint.mk <code> <proof>` with
/// `<code>` definitionally equal to the primitive code point; the
/// proof component is a `Prop` and is not compared. The loop is
/// bounded by the string length, so a term that unfolds to
/// `List.cons` forever cannot make this diverge. The caller has
/// checked that `String` is primitive in this environment; the
/// primitive bundle then also supplies the accompanying `List` /
/// `UnicodeCodePoint` declarations.
pub(super) fn is_literal_equivalent(
    code_points: &[u32],
    expr: &Expr,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    fn is_const(expr: &Expr, name: &str) -> bool {
        matches!(expr, Expr::Const(c) if c.name == name)
    }

    fn unwind(expr: &Arc<Expr>) -> (Arc<Expr>, Vec<Arc<Expr>>) {
        let mut args = Vec::new();
        let mut head = Arc::clone(expr);
        while let Expr::App(app) = &*head {
            args.push(Arc::clone(&app.arg));
            head = Arc::clone(&app.f);
        }
        args.reverse();
        (head, args)
    }

    let code_point_ty = Arc::new(Expr::const_("UnicodeCodePoint", vec![]));
    let mut remaining: &[u32] = code_points;
    let mut current = Arc::new(expr.clone());
    loop {
        let Ok(current_whnf) = whnf_arc(current, env, local_context, &[]) else {
            return false;
        };
        let (head, args) = unwind(&current_whnf);
        if remaining.is_empty() {
            return is_const(&head, "List.nil")
                && args.len() == 1
                && is_def_eq_arc_ref(&args[0], &code_point_ty, env, local_context);
        }
        if !is_const(&head, "List.cons") || args.len() != 3 {
            return false;
        }
        if !is_def_eq_arc_ref(&args[0], &code_point_ty, env, local_context) {
            return false;
        }
        let Ok(head_whnf) = whnf_arc(Arc::clone(&args[1]), env, local_context, &[]) else {
            return false;
        };
        let (mk_head, mk_args) = unwind(&head_whnf);
        if !is_const(&mk_head, "UnicodeCodePoint.mk") || mk_args.len() != 2 {
            return false;
        }
        let code_lit = Arc::new(Expr::lit(Literal::Nat((u64::from(remaining[0])).into())));
        if !is_def_eq_arc_ref(&mk_args[0], &code_lit, env, local_context) {
            return false;
        }
        remaining = &remaining[1..];
        current = Arc::clone(&args[2]);
    }
}
