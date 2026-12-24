//! Primitive semantics interface: the closed set of accelerated
//! operations and the `is_prim` gate every primitive mechanism shares.
//!
//! Rules for an accelerated operation:
//! - The bundle definition is the specification; the evaluator here is
//!   its implementation and must agree with it on every input,
//!   including edge cases such as division by zero.
//! - Reduction dispatches only when the environment declaration of
//!   the same name carries `is_prim` (registered through a primitive
//!   bundle), the constant has no universe levels, and the leading
//!   arguments reduce to literals. The name passed to the
//!   dispatcher is only a lookup key; the mark is the soundness basis.
//! - An evaluator returning `None` (for example a result outside the
//!   payload range) falls back to ordinary reduction, so definitional
//!   equality is never changed by acceleration.
//! - Evaluators are deterministic, side-effect free, and terminating.

use std::sync::Arc;

use crate::ast::expr::{Expr, Literal};
use crate::environment::environment::Environment;

use super::{int, nat, string};

/// One accelerated operation in the closed primitive set.
pub(crate) struct PrimOp {
    /// Declaration name, used only as the dispatcher lookup key.
    pub name: &'static str,
    /// Evaluate closed literal arguments. The evaluator matches
    /// the argument count and kinds itself; `None` falls back to
    /// ordinary reduction. The result is an expression rather than
    /// a literal so operations returning a constructor form (for
    /// example a `Result`) can accelerate too.
    pub eval: fn(&[Literal]) -> Option<Arc<Expr>>,
}

/// Whether `name` is present in `env` as a primitive declaration.
pub(crate) fn is_prim_decl(env: &Environment, name: &str) -> bool {
    env.get(name).is_some_and(|decl| decl.is_prim())
}

/// Whether the root declaration for this literal is primitive
/// in `env`. Literal typing, peeling, iota, and unification all gate
/// on this; a same-name custom declaration does not qualify.
pub(crate) fn is_prim(env: &Environment, value: &Literal) -> bool {
    is_prim_decl(env, value.root_name())
}

/// Dispatch a primitive operation by declaration name.
///
/// Reduction has already checked that the declaration carries
/// `is_prim`, that the constant has no universe levels, and extracted
/// the values of the leading arguments that reduce to literals.
/// This dispatcher only selects
/// the evaluator by name. It returns `None` when the operation is
/// unknown or the evaluator declines, including an argument count or
/// kind mismatch; reduction then falls back to ordinary reduction.
pub(crate) fn dispatch(name: &str, values: &[Literal]) -> Option<Arc<Expr>> {
    let op = nat::OPS
        .iter()
        .chain(int::OPS.iter())
        .chain(string::OPS.iter())
        .find(|op| op.name == name)?;
    (op.eval)(values)
}
