//! Type checking for expressions in the poussins kernel.
//!
//! Internal kernel module decoupled from `state::Goal` and Python/PyO3 boundaries:
//! - `check` / `check_arc`: verify that an expression has an expected type up to
//!   definitional equality (`infer(expr) ≡ expected_ty`).
//! - `check_is_type` / `check_is_type_arc`: verify that an expression's inferred type
//!   reduces in WHNF to a `Sort`.
//!

use std::sync::Arc;
use std::cell::Cell;

use crate::ast::expr::Expr;
use crate::environment::environment::Environment;
use crate::error::KernelError;
use crate::kernel::equality::is_def_eq_arc;
use crate::kernel::inference::{infer_arc, InferScope};
use crate::kernel::reduction::whnf_arc_checked;
use crate::state::goal::LocalBinding;

const MAX_CHECK_DEPTH: usize = 512;

thread_local! {
    static CHECK_DEPTH: Cell<usize> = const { Cell::new(0) };
}

struct CheckDepthGuard;

impl CheckDepthGuard {
    fn enter() -> Option<Self> {
        CHECK_DEPTH.with(|depth| {
            let current = depth.get();
            if current >= MAX_CHECK_DEPTH {
                None
            } else {
                depth.set(current + 1);
                Some(Self)
            }
        })
    }
}

impl Drop for CheckDepthGuard {
    fn drop(&mut self) {
        CHECK_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

// ---------------------------------------------------------------------------
// Expression Type Checking
// ---------------------------------------------------------------------------

/// Check whether `expr` has type `expected_ty` (up to definitional equality)
/// under `env` and an ordered slice of local hypotheses `local_context`.
pub(crate) fn check(
    expr: &Expr,
    expected_ty: &Expr,
    env: &Environment,
    local_context: &[LocalBinding],
) -> Result<(), KernelError> {
    check_arc(
        &Arc::new(expr.clone()),
        &Arc::new(expected_ty.clone()),
        env,
        local_context,
    )
}

/// Core `Arc<Expr>` type check: infer `expr`'s type and compare with `expected_ty`.
pub(crate) fn check_arc(
    expr: &Arc<Expr>,
    expected_ty: &Arc<Expr>,
    env: &Environment,
    local_context: &[LocalBinding],
) -> Result<(), KernelError> {
    let _guard = CheckDepthGuard::enter().ok_or_else(|| KernelError::InvalidValue {
        message: format!(
            "Type checking exceeded maximum depth of {MAX_CHECK_DEPTH}"
        ),
        expr: Some((**expr).clone()),
    })?;
    let mut scope = InferScope::new(local_context);
    let actual_ty = infer_arc(expr, env, &mut scope)?;
    if !is_def_eq_arc(
        Arc::clone(&actual_ty),
        Arc::clone(expected_ty),
        env,
        local_context,
    ) {
        return Err(KernelError::TypeMismatch {
            expected: (**expected_ty).clone(),
            actual: (*actual_ty).clone(),
            context_expr: Some((**expr).clone()),
        });
    }
    Ok(())
}

/// Check whether `ty` is a valid type (i.e. its inferred type reduces in WHNF to a `Sort`).
pub(crate) fn check_is_type(
    ty: &Expr,
    env: &Environment,
    local_context: &[LocalBinding],
) -> Result<(), KernelError> {
    check_is_type_arc(&Arc::new(ty.clone()), env, local_context)
}

/// Core `Arc<Expr>` check that `ty : Sort(u)` for some universe level `u`.
pub(crate) fn check_is_type_arc(
    ty: &Arc<Expr>,
    env: &Environment,
    local_context: &[LocalBinding],
) -> Result<(), KernelError> {
    let _guard = CheckDepthGuard::enter().ok_or_else(|| KernelError::InvalidValue {
        message: format!(
            "Type checking exceeded maximum depth of {MAX_CHECK_DEPTH}"
        ),
        expr: Some((**ty).clone()),
    })?;
    let mut scope = InferScope::new(local_context);
    let ty_sort = infer_arc(ty, env, &mut scope)?;
    let reduced = whnf_arc_checked(ty_sort, env)?;
    if !matches!(*reduced, Expr::Sort(_)) {
        return Err(KernelError::NotASort {
            expr: (**ty).clone(),
            inferred_type: (*reduced).clone(),
        });
    }
    Ok(())
}
