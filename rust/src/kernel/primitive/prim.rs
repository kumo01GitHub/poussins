//! Primitive semantics interface: the closed set of accelerated
//! operations and the `is_prim` gate every primitive mechanism shares.
//!
//! Rules for an accelerated operation:
//! - The bundle definition is the specification; the evaluator here is
//!   its implementation and must agree with it on every input,
//!   including edge cases such as division by zero.
//! - It fires only when the environment declaration of the same name
//!   carries `is_prim` (registered through a primitive bundle), the
//!   constant has no universe levels, and the leading arguments are
//!   syntactically primitive values. The name is only a lookup key;
//!   the mark is the soundness basis.
//! - An evaluator returning `None` (for example a result outside the
//!   payload range) falls back to ordinary reduction, so definitional
//!   equality is never changed by acceleration.
//! - Evaluators are deterministic, side-effect free, and terminating.

use crate::ast::expr::{EConst, Expr, PrimitiveValue};
use crate::environment::environment::Environment;

use super::{nat, string};

/// One accelerated operation in the closed primitive set.
pub(crate) struct PrimOp {
    /// Declaration name, used as the lookup key and `is_prim` check.
    pub name: &'static str,
    /// Number of leading primitive arguments the operation consumes.
    pub arity: usize,
    /// Evaluate closed primitive arguments; `None` falls back to
    /// ordinary reduction.
    pub eval: fn(&[PrimitiveValue]) -> Option<PrimitiveValue>,
}

/// Whether `name` is present in `env` as a primitive declaration.
pub(crate) fn is_prim_decl(env: &Environment, name: &str) -> bool {
    env.get(name).is_some_and(|decl| decl.is_prim())
}

/// Whether the root declaration for this primitive payload is primitive
/// in `env`. Primitive typing, peeling, iota, and unification all gate
/// on this; a same-name custom declaration does not qualify.
pub(crate) fn is_prim_value(env: &Environment, value: &PrimitiveValue) -> bool {
    is_prim_decl(env, value.root_name())
}

/// Try to accelerate `head` applied to `args` (in logical order).
///
/// Returns the consumed arity and the resulting primitive value, or
/// `None` when the operation is unknown, not primitive in this
/// environment, under-applied, given non-primitive arguments, or the
/// evaluator declines (overflow). Over-application is allowed: the
/// remaining arguments stay applied to the result, as with ordinary
/// reduction of the definition.
pub(crate) fn try_accelerate(
    env: &Environment,
    head: &EConst,
    args: &[&Expr],
) -> Option<(usize, PrimitiveValue)> {
    if !head.levels.is_empty() {
        return None;
    }
    let op = nat::OPS
        .iter()
        .chain(string::OPS.iter())
        .find(|op| op.name == head.name)?;
    if args.len() < op.arity || !is_prim_decl(env, op.name) {
        return None;
    }
    let mut values = Vec::with_capacity(op.arity);
    for arg in &args[..op.arity] {
        let Expr::Prim(prim) = arg else {
            return None;
        };
        values.push(prim.value.clone());
    }
    (op.eval)(&values).map(|value| (op.arity, value))
}
