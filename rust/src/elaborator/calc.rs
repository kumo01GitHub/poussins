//! Metavariable-aware calculation facade for the poussins elaborator.
//!
//! Bridges `state::Snapshot` (goal/metavariable declarations and assignments) and `kernel`
//! (pure reduction, type inference, and definitional equality):
//! - `instantiate_mvars`: transitively unfold solved expression metavariables
//!   with cycle protection and `Arc` sharing.
//! - `whnf`: instantiate metavariables and reduce to Weak Head Normal Form under the
//!   current active goal's local context.
//! - `is_def_eq`: check definitional equality after metavariable instantiation under
//!   the current active goal's local context.
//! - `infer`: infer the type of expressions containing metavariables by unfolding
//!   assigned goals and resolving open goal statements from `Snapshot::goals`.

use std::collections::HashSet;
use std::sync::{Arc, RwLock};

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

use crate::ast::expr::{Expr, Literal};
use crate::elaborator::manager::ProofManager;
use crate::environment::environment::Environment;
use crate::error::KernelError;
use crate::kernel::equality::is_def_eq_arc;
use crate::kernel::inference::{InferScope, infer_arc_with_mvar};
use crate::kernel::reduction::whnf_arc_with_context_checked as kernel_whnf_arc_with_context_checked;
use crate::state::goal::{Goal, LocalDecl};
use crate::state::snapshot::Snapshot;

// ---------------------------------------------------------------------------
// Transitive Metavariable Instantiation
// ---------------------------------------------------------------------------

/// Transitively instantiate all solved expression metavariables in `expr`.
///
/// Reuses existing `Arc` nodes whenever subtrees contain no solved metavariables.
pub fn instantiate_mvars(expr: &Expr, snapshot: &Snapshot) -> Result<Expr, KernelError> {
    let arc_res = instantiate_mvars_arc(&Arc::new(expr.clone()), snapshot)?;
    Ok(Arc::try_unwrap(arc_res).unwrap_or_else(|a| (*a).clone()))
}

/// `Arc<Expr>` version of `instantiate_mvars` preserving pointer identity when unchanged.
pub(crate) fn instantiate_mvars_arc(
    expr: &Arc<Expr>,
    snapshot: &Snapshot,
) -> Result<Arc<Expr>, KernelError> {
    let mut visited = HashSet::new();
    instantiate_mvars_inner(expr, snapshot, &mut visited)
}

fn instantiate_mvars_inner(
    expr: &Arc<Expr>,
    snapshot: &Snapshot,
    visited: &mut HashSet<String>,
) -> Result<Arc<Expr>, KernelError> {
    match &**expr {
        Expr::BVar(_) | Expr::FVar(_) | Expr::Sort(_) | Expr::Const(_) => Ok(Arc::clone(expr)),
        Expr::MVar(m) => {
            if let Some(assigned) = snapshot
                .goals
                .get(&m.id)
                .and_then(|goal| goal.assignment.as_ref())
            {
                if !visited.insert(m.id.clone()) {
                    return Err(KernelError::InvalidValue {
                        message: format!(
                            "Cyclic metavariable assignment detected for '?{}'",
                            m.id
                        ),
                        expr: Some((**expr).clone()),
                    });
                }
                let res = instantiate_mvars_inner(&Arc::new(assigned.clone()), snapshot, visited);
                visited.remove(&m.id);
                res
            } else {
                Ok(Arc::clone(expr))
            }
        }
        Expr::App(app) => {
            let f = instantiate_mvars_inner(&app.f, snapshot, visited)?;
            let arg = instantiate_mvars_inner(&app.arg, snapshot, visited)?;
            if Arc::ptr_eq(&app.f, &f) && Arc::ptr_eq(&app.arg, &arg) {
                Ok(Arc::clone(expr))
            } else {
                Ok(Arc::new(Expr::app(f, arg)))
            }
        }
        Expr::Lam(lam) => {
            let t = instantiate_mvars_inner(&lam.t, snapshot, visited)?;
            let body = instantiate_mvars_inner(&lam.body, snapshot, visited)?;
            if Arc::ptr_eq(&lam.t, &t) && Arc::ptr_eq(&lam.body, &body) {
                Ok(Arc::clone(expr))
            } else {
                Ok(Arc::new(Expr::lam(lam.var.clone(), t, body)))
            }
        }
        Expr::Pi(pi) => {
            let t = instantiate_mvars_inner(&pi.t, snapshot, visited)?;
            let body = instantiate_mvars_inner(&pi.body, snapshot, visited)?;
            if Arc::ptr_eq(&pi.t, &t) && Arc::ptr_eq(&pi.body, &body) {
                Ok(Arc::clone(expr))
            } else {
                Ok(Arc::new(Expr::pi(pi.var.clone(), t, body)))
            }
        }
        Expr::Let(let_expr) => {
            let t = instantiate_mvars_inner(&let_expr.t, snapshot, visited)?;
            let value = instantiate_mvars_inner(&let_expr.value, snapshot, visited)?;
            let body = instantiate_mvars_inner(&let_expr.body, snapshot, visited)?;
            if Arc::ptr_eq(&let_expr.t, &t)
                && Arc::ptr_eq(&let_expr.value, &value)
                && Arc::ptr_eq(&let_expr.body, &body)
            {
                Ok(Arc::clone(expr))
            } else {
                Ok(Arc::new(Expr::let_(
                    let_expr.var.clone(),
                    t,
                    value,
                    body,
                )))
            }
        }
        Expr::Lit(lit) => match &lit.lit {
            Literal::Nat(_) | Literal::String(_) => Ok(Arc::clone(expr)),
        },
    }
}

// ---------------------------------------------------------------------------
// Metavariable-Aware WHNF & Definitional Equality
// ---------------------------------------------------------------------------

#[inline]
fn current_goal_local_context(snapshot: &Snapshot) -> &[LocalDecl] {
    snapshot
        .current_goal()
        .map_or(&[], |curr| curr.local_context.as_slice())
}

/// Reduce `expr` to Weak Head Normal Form after instantiating solved metavariables,
/// using the active goal's local context (if any).
pub fn whnf(expr: &Expr, env: &Environment, snapshot: &Snapshot) -> Result<Expr, KernelError> {
    let arc_res = whnf_arc(&Arc::new(expr.clone()), env, snapshot)?;
    Ok(Arc::try_unwrap(arc_res).unwrap_or_else(|a| (*a).clone()))
}

/// `Arc<Expr>` version of `whnf`.
pub(crate) fn whnf_arc(
    expr: &Arc<Expr>,
    env: &Environment,
    snapshot: &Snapshot,
) -> Result<Arc<Expr>, KernelError> {
    let inst = instantiate_mvars_arc(expr, snapshot)?;
    let local_context = current_goal_local_context(snapshot);
    kernel_whnf_arc_with_context_checked(inst, env, local_context, &[])
}

/// Check definitional equality of `t` and `s` after instantiating solved metavariables,
/// using the active goal's local context (if any).
pub fn is_def_eq(
    t: &Expr,
    s: &Expr,
    env: &Environment,
    snapshot: &Snapshot,
) -> Result<bool, KernelError> {
    let t_inst = instantiate_mvars_arc(&Arc::new(t.clone()), snapshot)?;
    let s_inst = instantiate_mvars_arc(&Arc::new(s.clone()), snapshot)?;
    let local_context = current_goal_local_context(snapshot);
    Ok(is_def_eq_arc(t_inst, s_inst, env, local_context))
}

// ---------------------------------------------------------------------------
// Metavariable-Aware Type Inference
// ---------------------------------------------------------------------------

/// Infer the type of `expr` under `env`, `local_context`, and `snapshot`.
///
/// Instantiates solved goals first, then delegates AST traversal to
/// `kernel::inference::infer_arc_with_mvar`, resolving unassigned `?id` nodes
/// from `snapshot.goals.get(id).statement`.
pub fn infer(
    expr: &Expr,
    env: &Environment,
    local_context: &[LocalDecl],
    snapshot: &Snapshot,
) -> Result<Expr, KernelError> {
    let inst = instantiate_mvars_arc(&Arc::new(expr.clone()), snapshot)?;
    let mut scope = InferScope::new(local_context);
    let mut resolve_goal = |mvar_id: &str| -> Result<Arc<Expr>, KernelError> {
        let goal = snapshot
            .goals
            .get(mvar_id)
            .ok_or_else(|| KernelError::InvalidValue {
                message: format!("Unknown goal/metavariable '?{mvar_id}'"),
                expr: Some(Expr::mvar(mvar_id.to_string())),
            })?;
        instantiate_mvars_arc(&Arc::new(goal.statement.clone()), snapshot)
    };
    let ty = infer_arc_with_mvar(&inst, env, &mut scope, &mut resolve_goal)?;
    let ty_inst = instantiate_mvars_arc(&ty, snapshot)?;
    Ok(Arc::try_unwrap(ty_inst).unwrap_or_else(|a| (*a).clone()))
}

// ---------------------------------------------------------------------------
// Definitional-Equality-Aware Subterm Rewriting (`rewrite_def_eq`)
// ---------------------------------------------------------------------------

static REWRITE_DEF_EQ_FVAR_ID: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

#[inline]
fn fresh_rewrite_fvar() -> Expr {
    let id = REWRITE_DEF_EQ_FVAR_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Expr::fvar(format!("#rw.{id}"))
}

#[inline]
fn shift_for_depth(replacement: &Expr, depth: usize) -> Expr {
    if depth > 0 && replacement.loose_bvar_range() > 0 {
        crate::ast::ops::shift(replacement, depth as isize, 0)
    } else {
        replacement.clone()
    }
}

/// Rewrite subterms in `expr` that are definitionally equal to `old` (under `env`,
/// `local_context`, and solved metavariables in `snapshot`) into `new`.
pub fn rewrite_def_eq(
    expr: &Expr,
    old: &Expr,
    new: &Expr,
    local_context: &[LocalDecl],
    env: &Environment,
    snapshot: &Snapshot,
) -> Result<(Expr, bool), KernelError> {
    let expr_inst = instantiate_mvars_arc(&Arc::new(expr.clone()), snapshot)?;
    let old_inst = instantiate_mvars_arc(&Arc::new(old.clone()), snapshot)?;
    let new_inst = instantiate_mvars_arc(&Arc::new(new.clone()), snapshot)?;

    if *old_inst == *new_inst {
        return Ok(((*expr_inst).clone(), false));
    }

    let (rewritten_arc, changed) = rewrite_def_eq_arc(
        expr_inst,
        &old_inst,
        &new_inst,
        0,
        local_context,
        env,
        snapshot,
    )?;
    let out = Arc::try_unwrap(rewritten_arc).unwrap_or_else(|a| (*a).clone());
    Ok((out, changed))
}

fn rewrite_def_eq_arc(
    cur: Arc<Expr>,
    old: &Arc<Expr>,
    new: &Arc<Expr>,
    depth: usize,
    local_context: &[LocalDecl],
    env: &Environment,
    snapshot: &Snapshot,
) -> Result<(Arc<Expr>, bool), KernelError> {
    let shifted_old = if depth > 0 && old.loose_bvar_range() > 0 {
        Arc::new(crate::ast::ops::shift(old, depth as isize, 0))
    } else {
        Arc::clone(old)
    };

    if is_def_eq_arc(Arc::clone(&cur), shifted_old, env, local_context) {
        let replacement = shift_for_depth(new, depth);
        return Ok((Arc::new(replacement), true));
    }

    match &*cur {
        Expr::BVar(_) | Expr::FVar(_) | Expr::Sort(_) | Expr::Const(_) | Expr::MVar(_) => {
            Ok((cur, false))
        }
        Expr::Lit(lit) => match &lit.lit {
            Literal::Nat(_) | Literal::String(_) => Ok((cur, false)),
        },
        Expr::App(app) => {
            let (new_f, f_changed) = rewrite_def_eq_arc(
                Arc::clone(&app.f),
                old,
                new,
                depth,
                local_context,
                env,
                snapshot,
            )?;
            let (new_arg, arg_changed) = rewrite_def_eq_arc(
                Arc::clone(&app.arg),
                old,
                new,
                depth,
                local_context,
                env,
                snapshot,
            )?;
            if !f_changed && !arg_changed {
                Ok((cur, false))
            } else {
                Ok((Arc::new(Expr::app(new_f, new_arg)), true))
            }
        }
        Expr::Lam(lam) => {
            let (new_t, t_changed) = rewrite_def_eq_arc(
                Arc::clone(&lam.t),
                old,
                new,
                depth,
                local_context,
                env,
                snapshot,
            )?;

            let fvar = fresh_rewrite_fvar();
            let fvar_name = match &fvar {
                Expr::FVar(v) => v.name.clone(),
                _ => unreachable!(),
            };
            let opened_body = Arc::new(crate::ast::ops::instantiate_bvar(&lam.body, &fvar));
            let mut binder_ctx = local_context.to_vec();
            binder_ctx.push(LocalDecl::hypothesis(fvar_name.clone(), (*new_t).clone()));

            let (new_opened_body, body_changed) = rewrite_def_eq_arc(
                opened_body,
                old,
                new,
                depth + 1,
                &binder_ctx,
                env,
                snapshot,
            )?;

            if !t_changed && !body_changed {
                Ok((cur, false))
            } else {
                let rebound_body =
                    Arc::new(crate::ast::ops::bind(&new_opened_body, &fvar_name));
                Ok((
                    Arc::new(Expr::lam(lam.var.clone(), new_t, rebound_body)),
                    true,
                ))
            }
        }
        Expr::Pi(pi) => {
            let (new_t, t_changed) = rewrite_def_eq_arc(
                Arc::clone(&pi.t),
                old,
                new,
                depth,
                local_context,
                env,
                snapshot,
            )?;

            let fvar = fresh_rewrite_fvar();
            let fvar_name = match &fvar {
                Expr::FVar(v) => v.name.clone(),
                _ => unreachable!(),
            };
            let opened_body = Arc::new(crate::ast::ops::instantiate_bvar(&pi.body, &fvar));
            let mut binder_ctx = local_context.to_vec();
            binder_ctx.push(LocalDecl::hypothesis(fvar_name.clone(), (*new_t).clone()));

            let (new_opened_body, body_changed) = rewrite_def_eq_arc(
                opened_body,
                old,
                new,
                depth + 1,
                &binder_ctx,
                env,
                snapshot,
            )?;

            if !t_changed && !body_changed {
                Ok((cur, false))
            } else {
                let rebound_body =
                    Arc::new(crate::ast::ops::bind(&new_opened_body, &fvar_name));
                Ok((
                    Arc::new(Expr::pi(pi.var.clone(), new_t, rebound_body)),
                    true,
                ))
            }
        }
        Expr::Let(let_expr) => {
            let (new_t, t_changed) = rewrite_def_eq_arc(
                Arc::clone(&let_expr.t),
                old,
                new,
                depth,
                local_context,
                env,
                snapshot,
            )?;
            let (new_val, val_changed) = rewrite_def_eq_arc(
                Arc::clone(&let_expr.value),
                old,
                new,
                depth,
                local_context,
                env,
                snapshot,
            )?;

            let fvar = fresh_rewrite_fvar();
            let fvar_name = match &fvar {
                Expr::FVar(v) => v.name.clone(),
                _ => unreachable!(),
            };
            let opened_body =
                Arc::new(crate::ast::ops::instantiate_bvar(&let_expr.body, &fvar));
            let mut let_ctx = local_context.to_vec();
            let_ctx.push(LocalDecl::let_binding(
                fvar_name.clone(),
                (*new_t).clone(),
                (*new_val).clone(),
            ));

            let (new_opened_body, body_changed) = rewrite_def_eq_arc(
                opened_body,
                old,
                new,
                depth + 1,
                &let_ctx,
                env,
                snapshot,
            )?;

            if !t_changed && !val_changed && !body_changed {
                Ok((cur, false))
            } else {
                let rebound_body =
                    Arc::new(crate::ast::ops::bind(&new_opened_body, &fvar_name));
                Ok((
                    Arc::new(Expr::let_(
                        let_expr.var.clone(),
                        new_t,
                        new_val,
                        rebound_body,
                    )),
                    true,
                ))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// PyO3 Python Bindings
// ---------------------------------------------------------------------------

fn read_env(env: &Arc<RwLock<Environment>>) -> PyResult<std::sync::RwLockReadGuard<'_, Environment>> {
    env.read()
        .map_err(|_| PyRuntimeError::new_err("Environment read lock poisoned"))
}

#[pyfunction]
#[pyo3(name = "instantiate_mvars")]
pub fn py_instantiate_mvars(expr: Expr, manager: &ProofManager) -> PyResult<Expr> {
    let snapshot = manager.session().current_snapshot();
    Ok(instantiate_mvars(&expr, snapshot)?)
}

#[pyfunction]
#[pyo3(name = "whnf")]
pub fn py_whnf(expr: Expr, manager: &ProofManager) -> PyResult<Expr> {
    let shared_env = manager.shared_env();
    let env_guard = read_env(&shared_env)?;
    let snapshot = manager.session().current_snapshot();
    Ok(whnf(&expr, &env_guard, snapshot)?)
}

#[pyfunction]
#[pyo3(name = "is_def_eq")]
pub fn py_is_def_eq(t: Expr, s: Expr, manager: &ProofManager) -> PyResult<bool> {
    let shared_env = manager.shared_env();
    let env_guard = read_env(&shared_env)?;
    let snapshot = manager.session().current_snapshot();
    Ok(is_def_eq(&t, &s, &env_guard, snapshot)?)
}

#[pyfunction]
#[pyo3(name = "infer", signature = (expr, manager, goal = None))]
pub fn py_infer(expr: Expr, manager: &ProofManager, goal: Option<&Goal>) -> PyResult<Expr> {
    let shared_env = manager.shared_env();
    let env_guard = read_env(&shared_env)?;
    let snapshot = manager.session().current_snapshot();
    let local_context: &[LocalDecl] = match goal {
        Some(g) => &g.local_context,
        None => snapshot
            .current_goal()
            .map_or(&[], |curr| curr.local_context.as_slice()),
    };
    Ok(infer(&expr, &env_guard, local_context, snapshot)?)
}

#[pyfunction]
#[pyo3(name = "rewrite_def_eq", signature = (expr, old, new, manager, goal = None))]
pub fn py_rewrite_def_eq(
    expr: Expr,
    old: crate::builders::expr::ExprInput,
    new: crate::builders::expr::ExprInput,
    manager: &ProofManager,
    goal: Option<&Goal>,
) -> PyResult<(Expr, bool)> {
    let shared_env = manager.shared_env();
    let env_guard = read_env(&shared_env)?;
    let snapshot = manager.session().current_snapshot();
    let local_context: &[LocalDecl] = match goal {
        Some(g) => &g.local_context,
        None => snapshot
            .current_goal()
            .map_or(&[], |curr| curr.local_context.as_slice()),
    };
    Ok(rewrite_def_eq(
        &expr,
        &old.0,
        &new.0,
        local_context,
        &env_guard,
        snapshot,
    )?)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(py_instantiate_mvars, m)?)?;
    m.add_function(wrap_pyfunction!(py_whnf, m)?)?;
    m.add_function(wrap_pyfunction!(py_is_def_eq, m)?)?;
    m.add_function(wrap_pyfunction!(py_infer, m)?)?;
    m.add_function(wrap_pyfunction!(py_rewrite_def_eq, m)?)?;
    Ok(())
}
