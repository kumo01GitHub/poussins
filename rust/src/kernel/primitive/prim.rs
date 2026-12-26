//! Primitive semantics interface: the closed set of accelerated
//! operations, the `is_prim` gate every primitive mechanism shares,
//! and the literal-equivalence entry points definitional equality
//! calls without knowing literal kinds.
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
//! - An evaluator returning `None` (for example a `pow` or
//!   left-shift result above the acceleration bit-length cap)
//!   falls back to ordinary reduction, so definitional equality
//!   is never changed by acceleration.
//! - Evaluators are deterministic, side-effect free, and terminating.

use std::sync::Arc;

use crate::ast::bigint::BACKEND_NAME;
use crate::ast::expr::{Expr, Literal};
use crate::diagnostics::logging::emit_event;
use crate::environment::environment::Environment;
use crate::state::goal::LocalDecl;

use super::{float, int, nat, string};

/// Bit-length cap on the result of an accelerated `pow` /
/// left-shift evaluation. The payload is arbitrary precision, so
/// these operations could otherwise materialize an unbounded
/// result from small inputs; above the cap the evaluator
/// declines and ordinary reduction through the definition takes
/// over, as it did when the result exceeded the old fixed-width
/// payload. The value is a placeholder pending a decision on
/// whether and where such a cap belongs.
pub(crate) const RESULT_BIT_CAP: u64 = 1 << 20;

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
        .chain(float::OPS.iter())
        .chain(string::OPS.iter())
        .find(|op| op.name == name)?;
    let result = (op.eval)(values);
    emit_event(
        "DEBUG",
        "prim.accelerate",
        &[
            ("op", name.to_string()),
            ("backend", BACKEND_NAME.to_string()),
            (
                "outcome",
                if result.is_some() {
                    "accelerated".to_string()
                } else {
                    "declined".to_string()
                },
            ),
        ],
    );
    result
}

/// Whether two literals are definitionally equal: the root
/// declaration must be primitive in `env`, and the payloads equal.
/// Payload equality is bit equality for a float payload: NaN
/// payloads and the sign of zero are distinguished here, while the
/// comparison operations give them Python semantics.
pub(crate) fn is_def_eq_literal(env: &Environment, l1: &Literal, l2: &Literal) -> bool {
    is_prim(env, l1) && l1 == l2
}

/// Whether a literal is definitionally equal to `expr` in its
/// constructor form. The `is_prim` gate is checked once here; the
/// per-kind peeling in `nat` / `int` / `string` receives only its
/// own payload. Adding a literal kind means one arm here and one
/// peeling function in that kind's module.
pub(crate) fn is_literal_equivalent(
    env: &Environment,
    lit: &Literal,
    expr: &Expr,
    local_context: &[LocalDecl],
) -> bool {
    if !is_prim(env, lit) {
        return false;
    }
    match lit {
        Literal::Nat(n) => nat::is_literal_equivalent(n, expr, env, local_context),
        Literal::Int(value) => int::is_literal_equivalent(value, expr, env, local_context),
        Literal::Float(bits) => float::is_literal_equivalent(*bits, expr, env, local_context),
        Literal::String(code_points) => {
            string::is_literal_equivalent(code_points, expr, env, local_context)
        }
    }
}

/// One-step constructor form of a literal, for iota reduction on a
/// literal major premise. `None` when the literal's root
/// declaration is not primitive in `env`.
pub(crate) fn literal_constructor(env: &Environment, lit: &Literal) -> Option<Arc<Expr>> {
    if !is_prim(env, lit) {
        return None;
    }
    Some(match lit {
        Literal::Nat(n) => nat::nat_literal_constructor(n),
        Literal::Int(value) => int::int_literal_constructor(value),
        Literal::Float(bits) => float::float_literal_constructor(*bits),
        Literal::String(code_points) => string::string_literal_constructor(code_points),
    })
}

/// Fold a primitive constructor application to a literal:
/// `Nat.succ` of a literal is the next literal, `Int.ofNat n` is
/// literal `n`, and so on. Returns the folded literal and how many
/// spine arguments it consumes. `args_whnf` reduces the first
/// `count` arguments in logical order and is called only when
/// `name` is a fold target that needs its arguments, so non-target
/// heads never touch their arguments. `None` leaves the
/// constructor form untouched (not a target, missing argument,
/// argument not a literal, or result outside the payload range).
pub(crate) fn fold_constructor<E>(
    env: &Environment,
    name: &str,
    args_whnf: impl FnOnce(usize) -> Result<Vec<Option<Arc<Expr>>>, E>,
) -> Result<Option<(Arc<Expr>, usize)>, E> {
    if nat::is_fold_target(env, name) {
        nat::fold_constructor(name, args_whnf)
    } else if int::is_fold_target(env, name) {
        int::fold_constructor(name, args_whnf)
    } else if float::is_fold_target(env, name) {
        float::fold_constructor(name, args_whnf)
    } else {
        Ok(None)
    }
}
