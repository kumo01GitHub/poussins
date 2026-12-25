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
//! - `normalize`: recursively normalize subterms (beta, zeta, delta, iota) under the
//!   current active goal's local context and solved metavariables.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use pyo3::prelude::*;

use crate::ast::expr::{EConst, Expr, Literal};
use crate::ast::ops::{
    abstract_lam_telescope, abstract_pi_telescope, bind, build_app, collect_fvar_names,
    decompose_app, instantiate_bvar, shift, subst_fvars,
};
use crate::ast::univ_level::{UnivLevel, UnivLevelInput, try_build_univ_level};
use crate::elaborator::manager::ProofManager;
use crate::environment::declaration::{Declaration, InductiveDecl, RecursorDecl};
use crate::environment::environment::{Environment, PyEnvironment};
use crate::error::KernelError;
use crate::kernel::equality::{instantiate_univ_level, is_def_eq_arc};
use crate::kernel::inference::{InferScope, infer_arc_with_mvar};
use crate::kernel::reduction::{beta, delta, iota, whnf_arc as kernel_whnf_arc, zeta};
use crate::state::goal::{Goal, LocalDecl};
use crate::state::snapshot::Snapshot;

#[inline]
fn fvar_name_of(fvar: &Expr) -> String {
    match fvar {
        Expr::FVar(v) => v.name.clone(),
        _ => unreachable!(),
    }
}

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

static INSTANTIATE_MVAR_FVAR_ID: AtomicU64 = AtomicU64::new(0);

fn fresh_instantiate_mvar_fvar() -> Expr {
    let id = INSTANTIATE_MVAR_FVAR_ID.fetch_add(1, Ordering::Relaxed);
    Expr::fvar(format!("#inst.mvar.{id}"))
}

fn contains_solved_mvar(expr: &Expr, snapshot: &Snapshot) -> bool {
    match expr {
        Expr::MVar(m) => snapshot
            .goals
            .get(&m.id)
            .is_some_and(|goal| goal.assignment.is_some()),
        Expr::App(app) => {
            contains_solved_mvar(&app.f, snapshot) || contains_solved_mvar(&app.arg, snapshot)
        }
        Expr::Lam(lam) => {
            contains_solved_mvar(&lam.t, snapshot) || contains_solved_mvar(&lam.body, snapshot)
        }
        Expr::Pi(pi) => {
            contains_solved_mvar(&pi.t, snapshot) || contains_solved_mvar(&pi.body, snapshot)
        }
        Expr::Let(let_expr) => {
            contains_solved_mvar(&let_expr.t, snapshot)
                || contains_solved_mvar(&let_expr.value, snapshot)
                || contains_solved_mvar(&let_expr.body, snapshot)
        }
        Expr::BVar(_) | Expr::FVar(_) | Expr::Sort(_) | Expr::Const(_) | Expr::Lit(_) => false,
    }
}

fn instantiate_mvar_binder_body(
    var: &str,
    body: &Arc<Expr>,
    snapshot: &Snapshot,
    visited: &mut HashSet<String>,
) -> Result<Arc<Expr>, KernelError> {
    if !contains_solved_mvar(body, snapshot) {
        return Ok(Arc::clone(body));
    }
    let fvar = fresh_instantiate_mvar_fvar();
    let fvar_name = fvar_name_of(&fvar);
    let opened_body = Arc::new(instantiate_bvar(body, &fvar));
    let instantiated_body = instantiate_mvars_inner(&opened_body, snapshot, visited)?;
    let named_body = if var != "_" {
        Arc::new(bind(&instantiated_body, var))
    } else {
        instantiated_body
    };
    Ok(Arc::new(bind(&named_body, &fvar_name)))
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
                        message: format!("Cyclic metavariable assignment detected for '?{}'", m.id),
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
            let body = instantiate_mvar_binder_body(&lam.var, &lam.body, snapshot, visited)?;
            if Arc::ptr_eq(&lam.t, &t) && Arc::ptr_eq(&lam.body, &body) {
                Ok(Arc::clone(expr))
            } else {
                Ok(Arc::new(Expr::lam(lam.var.clone(), t, body)))
            }
        }
        Expr::Pi(pi) => {
            let t = instantiate_mvars_inner(&pi.t, snapshot, visited)?;
            let body = instantiate_mvar_binder_body(&pi.var, &pi.body, snapshot, visited)?;
            if Arc::ptr_eq(&pi.t, &t) && Arc::ptr_eq(&pi.body, &body) {
                Ok(Arc::clone(expr))
            } else {
                Ok(Arc::new(Expr::pi(pi.var.clone(), t, body)))
            }
        }
        Expr::Let(let_expr) => {
            let t = instantiate_mvars_inner(&let_expr.t, snapshot, visited)?;
            let value = instantiate_mvars_inner(&let_expr.value, snapshot, visited)?;
            let body =
                instantiate_mvar_binder_body(&let_expr.var, &let_expr.body, snapshot, visited)?;
            if Arc::ptr_eq(&let_expr.t, &t)
                && Arc::ptr_eq(&let_expr.value, &value)
                && Arc::ptr_eq(&let_expr.body, &body)
            {
                Ok(Arc::clone(expr))
            } else {
                Ok(Arc::new(Expr::let_(let_expr.var.clone(), t, value, body)))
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
    kernel_whnf_arc(inst, env, local_context, &[])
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
// Metavariable-Aware Full Normalization (`normalize`)
// ---------------------------------------------------------------------------

static NORMALIZE_FVAR_ID: AtomicU64 = AtomicU64::new(0);

#[inline]
fn fresh_normalize_fvar() -> Expr {
    let id = NORMALIZE_FVAR_ID.fetch_add(1, Ordering::Relaxed);
    Expr::fvar(format!("#norm.{id}"))
}

/// Recursively normalize `expr` under `env`, the active goal's local context,
/// and solved metavariables in `snapshot`.
///
/// When `unfolding` is `Some(allowed)`, only definitions listed in `allowed` are
/// delta-unfolded; when `None`, full WHNF reduction (including all transparent
/// definitions) is applied at each step.
pub fn normalize(
    expr: &Expr,
    env: &Environment,
    snapshot: &Snapshot,
    unfolding: Option<&HashSet<String>>,
) -> Result<Expr, KernelError> {
    let local_context = current_goal_local_context(snapshot);
    let arc_res = normalize_arc(
        Arc::new(expr.clone()),
        env,
        local_context,
        snapshot,
        unfolding,
    )?;
    Ok(Arc::try_unwrap(arc_res).unwrap_or_else(|a| (*a).clone()))
}

/// `Arc<Expr>` version of `normalize` preserving pointer identity when unchanged.
pub(crate) fn normalize_arc(
    expr: Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
    snapshot: &Snapshot,
    unfolding: Option<&HashSet<String>>,
) -> Result<Arc<Expr>, KernelError> {
    let inst = instantiate_mvars_arc(&expr, snapshot)?;
    normalize_inner(inst, env, local_context, snapshot, unfolding)
}

fn rebuild_spine(mut head: Arc<Expr>, spine: &mut Vec<Arc<Expr>>) -> Arc<Expr> {
    while let Some(arg) = spine.pop() {
        head = Arc::new(Expr::app(head, arg));
    }
    head
}

fn reduce_head_arc(
    expr: Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
    unfolding: Option<&HashSet<String>>,
) -> Result<Arc<Expr>, KernelError> {
    if unfolding.is_none() {
        return kernel_whnf_arc(expr, env, local_context, &[]);
    }

    let allowed = unfolding.unwrap();
    let mut curr = expr;
    loop {
        let mut spine: Vec<Arc<Expr>> = Vec::new();
        let mut head = Arc::clone(&curr);
        while let Expr::App(ref app) = *head {
            spine.push(Arc::clone(&app.arg));
            head = Arc::clone(&app.f);
        }

        match &*head {
            Expr::Lam(lam) if !spine.is_empty() => {
                let arg = spine.pop().unwrap();
                curr = rebuild_spine(Arc::new(beta(lam, &arg)), &mut spine);
            }
            Expr::Let(let_expr) => {
                curr = rebuild_spine(Arc::new(zeta(let_expr)), &mut spine);
            }
            Expr::FVar(v) => {
                if let Some(val) = local_context
                    .iter()
                    .rev()
                    .find(|b| b.name == v.name)
                    .and_then(|b| b.value.as_ref())
                {
                    curr = rebuild_spine(Arc::new(val.clone()), &mut spine);
                } else {
                    break;
                }
            }
            Expr::Const(c) => {
                if allowed.contains(&c.name)
                    && let Some(unfolded) = delta(env, c)
                {
                    curr = rebuild_spine(Arc::new(unfolded), &mut spine);
                } else if let Some(iota_reduced) = iota(env, c, &mut spine, local_context, &[])? {
                    curr = rebuild_spine(Arc::new(iota_reduced), &mut spine);
                } else {
                    break;
                }
            }
            _ => break,
        }
    }
    Ok(curr)
}

fn normalize_binder_body(
    body: &Expr,
    ty: &Arc<Expr>,
    let_val: Option<&Arc<Expr>>,
    env: &Environment,
    local_context: &[LocalDecl],
    snapshot: &Snapshot,
    unfolding: Option<&HashSet<String>>,
) -> Result<Arc<Expr>, KernelError> {
    let fvar = fresh_normalize_fvar();
    let fvar_name = fvar_name_of(&fvar);
    let opened_body = Arc::new(instantiate_bvar(body, &fvar));
    let mut binder_ctx = local_context.to_vec();
    let decl = match let_val {
        Some(val) => LocalDecl::let_binding(fvar_name.clone(), (**ty).clone(), (**val).clone()),
        None => LocalDecl::hypothesis(fvar_name.clone(), (**ty).clone()),
    };
    binder_ctx.push(decl);
    let new_opened_body = normalize_inner(opened_body, env, &binder_ctx, snapshot, unfolding)?;
    Ok(Arc::new(bind(&new_opened_body, &fvar_name)))
}

fn normalize_inner(
    expr: Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
    snapshot: &Snapshot,
    unfolding: Option<&HashSet<String>>,
) -> Result<Arc<Expr>, KernelError> {
    let head_reduced = reduce_head_arc(expr, env, local_context, unfolding)?;

    match &*head_reduced {
        Expr::BVar(_)
        | Expr::FVar(_)
        | Expr::Sort(_)
        | Expr::Const(_)
        | Expr::MVar(_)
        | Expr::Lit(_) => Ok(head_reduced),

        Expr::App(app) => {
            let new_f =
                normalize_inner(Arc::clone(&app.f), env, local_context, snapshot, unfolding)?;
            let new_arg = normalize_inner(
                Arc::clone(&app.arg),
                env,
                local_context,
                snapshot,
                unfolding,
            )?;
            if Arc::ptr_eq(&app.f, &new_f) && Arc::ptr_eq(&app.arg, &new_arg) {
                Ok(head_reduced)
            } else {
                let rebuilt = Arc::new(Expr::app(new_f, new_arg));
                reduce_head_arc(rebuilt, env, local_context, unfolding)
            }
        }

        Expr::Lam(lam) => {
            let new_t =
                normalize_inner(Arc::clone(&lam.t), env, local_context, snapshot, unfolding)?;
            let rebound_body = normalize_binder_body(
                &lam.body,
                &new_t,
                None,
                env,
                local_context,
                snapshot,
                unfolding,
            )?;
            if Arc::ptr_eq(&lam.t, &new_t) && *lam.body == *rebound_body {
                Ok(head_reduced)
            } else {
                Ok(Arc::new(Expr::lam(lam.var.clone(), new_t, rebound_body)))
            }
        }

        Expr::Pi(pi) => {
            let new_t =
                normalize_inner(Arc::clone(&pi.t), env, local_context, snapshot, unfolding)?;
            let rebound_body = normalize_binder_body(
                &pi.body,
                &new_t,
                None,
                env,
                local_context,
                snapshot,
                unfolding,
            )?;
            if Arc::ptr_eq(&pi.t, &new_t) && *pi.body == *rebound_body {
                Ok(head_reduced)
            } else {
                Ok(Arc::new(Expr::pi(pi.var.clone(), new_t, rebound_body)))
            }
        }

        Expr::Let(let_expr) => {
            let new_t = normalize_inner(
                Arc::clone(&let_expr.t),
                env,
                local_context,
                snapshot,
                unfolding,
            )?;
            let new_val = normalize_inner(
                Arc::clone(&let_expr.value),
                env,
                local_context,
                snapshot,
                unfolding,
            )?;
            let rebound_body = normalize_binder_body(
                &let_expr.body,
                &new_t,
                Some(&new_val),
                env,
                local_context,
                snapshot,
                unfolding,
            )?;
            if Arc::ptr_eq(&let_expr.t, &new_t)
                && Arc::ptr_eq(&let_expr.value, &new_val)
                && *let_expr.body == *rebound_body
            {
                Ok(head_reduced)
            } else {
                Ok(Arc::new(Expr::let_(
                    let_expr.var.clone(),
                    new_t,
                    new_val,
                    rebound_body,
                )))
            }
        }
    }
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

static REWRITE_DEF_EQ_FVAR_ID: AtomicU64 = AtomicU64::new(0);

#[inline]
fn fresh_rewrite_fvar() -> Expr {
    let id = REWRITE_DEF_EQ_FVAR_ID.fetch_add(1, Ordering::Relaxed);
    Expr::fvar(format!("#rw.{id}"))
}

#[inline]
fn shift_for_depth(replacement: &Expr, depth: usize) -> Expr {
    if depth > 0 && replacement.loose_bvar_range() > 0 {
        shift(replacement, depth as isize, 0)
    } else {
        replacement.clone()
    }
}

struct RewriteCtx<'a> {
    old: &'a Arc<Expr>,
    new: &'a Arc<Expr>,
    depth: usize,
    local_context: &'a [LocalDecl],
    env: &'a Environment,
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
    let ctx = RewriteCtx {
        old: &old_inst,
        new: &new_inst,
        depth: 0,
        local_context,
        env,
    };
    let (rewritten_arc, changed) = rewrite_def_eq_arc(expr_inst, &ctx)?;
    let out = Arc::try_unwrap(rewritten_arc).unwrap_or_else(|a| (*a).clone());
    Ok((out, changed))
}

fn rewrite_binder_body(
    body: &Expr,
    ty: &Arc<Expr>,
    let_val: Option<&Arc<Expr>>,
    ctx: &RewriteCtx<'_>,
) -> Result<(Arc<Expr>, bool), KernelError> {
    let fvar = fresh_rewrite_fvar();
    let fvar_name = fvar_name_of(&fvar);
    let opened_body = Arc::new(instantiate_bvar(body, &fvar));
    let mut binder_ctx = ctx.local_context.to_vec();
    let decl = match let_val {
        Some(val) => LocalDecl::let_binding(fvar_name.clone(), (**ty).clone(), (**val).clone()),
        None => LocalDecl::hypothesis(fvar_name.clone(), (**ty).clone()),
    };
    binder_ctx.push(decl);
    let inner_ctx = RewriteCtx {
        depth: ctx.depth + 1,
        local_context: &binder_ctx,
        ..*ctx
    };
    let (new_opened_body, body_changed) = rewrite_def_eq_arc(opened_body, &inner_ctx)?;
    Ok((Arc::new(bind(&new_opened_body, &fvar_name)), body_changed))
}

fn rewrite_def_eq_arc(
    cur: Arc<Expr>,
    ctx: &RewriteCtx<'_>,
) -> Result<(Arc<Expr>, bool), KernelError> {
    let shifted_old = if ctx.depth > 0 && ctx.old.loose_bvar_range() > 0 {
        Arc::new(shift(ctx.old, ctx.depth as isize, 0))
    } else {
        Arc::clone(ctx.old)
    };
    if is_def_eq_arc(Arc::clone(&cur), shifted_old, ctx.env, ctx.local_context) {
        let replacement = shift_for_depth(ctx.new, ctx.depth);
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
            let (new_f, f_changed) = rewrite_def_eq_arc(Arc::clone(&app.f), ctx)?;
            let (new_arg, arg_changed) = rewrite_def_eq_arc(Arc::clone(&app.arg), ctx)?;
            if !f_changed && !arg_changed {
                Ok((cur, false))
            } else {
                Ok((Arc::new(Expr::app(new_f, new_arg)), true))
            }
        }
        Expr::Lam(lam) => {
            let (new_t, t_changed) = rewrite_def_eq_arc(Arc::clone(&lam.t), ctx)?;
            let (rebound_body, body_changed) = rewrite_binder_body(&lam.body, &new_t, None, ctx)?;
            if !t_changed && !body_changed {
                Ok((cur, false))
            } else {
                Ok((
                    Arc::new(Expr::lam(lam.var.clone(), new_t, rebound_body)),
                    true,
                ))
            }
        }
        Expr::Pi(pi) => {
            let (new_t, t_changed) = rewrite_def_eq_arc(Arc::clone(&pi.t), ctx)?;
            let (rebound_body, body_changed) = rewrite_binder_body(&pi.body, &new_t, None, ctx)?;
            if !t_changed && !body_changed {
                Ok((cur, false))
            } else {
                Ok((
                    Arc::new(Expr::pi(pi.var.clone(), new_t, rebound_body)),
                    true,
                ))
            }
        }
        Expr::Let(let_expr) => {
            let (new_t, t_changed) = rewrite_def_eq_arc(Arc::clone(&let_expr.t), ctx)?;
            let (new_val, val_changed) = rewrite_def_eq_arc(Arc::clone(&let_expr.value), ctx)?;
            let (rebound_body, body_changed) =
                rewrite_binder_body(&let_expr.body, &new_t, Some(&new_val), ctx)?;
            if !t_changed && !val_changed && !body_changed {
                Ok((cur, false))
            } else {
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
// Generic eliminator term construction
//
// These operations build recursor / `casesOn` applications and the proof
// terms used to clean up index equations after eliminating an indexed
// family.  They are generic over the inductive family involved: the
// equality family, and the true/false families used by discrimination,
// are named by the caller, so nothing here knows which declarations
// play those roles.  Declaration metadata (constructor names, recursor
// names, `casesOn` names) is read from the environment.
// ---------------------------------------------------------------------------

static ELIM_FVAR_ID: AtomicU64 = AtomicU64::new(0);

type Binder = (String, Expr);
/// An inductive family a type belongs to: declaration, universe levels,
/// parameters, indices.
type IndexFamily = (InductiveDecl, Vec<UnivLevel>, Vec<Expr>, Vec<Expr>);
/// A derived field equation: field type, left field, right field, proof,
/// universe level.
type FieldEquation = (Expr, Expr, Expr, Expr, UnivLevel);

fn fresh_elim_name(prefix: &str) -> String {
    let id = ELIM_FVAR_ID.fetch_add(1, Ordering::Relaxed);
    format!("#{prefix}.{id}")
}

/// Whether a universe level is definitely `0` (`Prop`): built from `Zero`
/// and `Max` of zero levels only (parameters range over levels >= 1).
fn is_zero_level(level: &UnivLevel) -> bool {
    match level {
        UnivLevel::Zero(_) => true,
        UnivLevel::Max(m) => is_zero_level(&m.left) && is_zero_level(&m.right),
        UnivLevel::Succ(_) | UnivLevel::Param(_) => false,
    }
}

fn inductive_decl<'a>(env: &'a Environment, name: &str) -> Option<&'a InductiveDecl> {
    match env.get(name) {
        Some(Declaration::Inductive(decl)) => Some(decl),
        _ => None,
    }
}

/// Pick the recursor for eliminating `name` into `Sort(elim_level)`, with
/// the universe levels to apply it at.  Large-elimination inductives have
/// two recursors: one with an elim universe parameter (levels >= 1) and
/// one with the elim level fixed to `Prop`; Prop-only inductives have a
/// single recursor without an elim parameter.
fn select_recursor<'a>(
    env: &'a Environment,
    name: &str,
    elim_level: &UnivLevel,
    ind_levels: &[UnivLevel],
) -> Option<(&'a RecursorDecl, Vec<UnivLevel>)> {
    let decl = inductive_decl(env, name)?;
    let recs: Vec<&RecursorDecl> = decl
        .recursor_names
        .iter()
        .filter_map(|rec_name| match env.get(rec_name) {
            Some(Declaration::Recursor(rec)) => Some(rec),
            _ => None,
        })
        .collect();
    if recs.is_empty() {
        return None;
    }
    if is_zero_level(elim_level) {
        for rec in &recs {
            if rec.level_params.len() == ind_levels.len() {
                return Some((rec, ind_levels.to_vec()));
            }
        }
    }
    for rec in &recs {
        if rec.level_params.len() == ind_levels.len() + 1 {
            let mut levels = ind_levels.to_vec();
            levels.push(elim_level.clone());
            return Some((rec, levels));
        }
    }
    Some((recs[0], ind_levels.to_vec()))
}

/// Build a recursor application: params, motive, minor premises, indices,
/// major premise, in that order.
#[allow(clippy::too_many_arguments)]
fn eliminator_app(
    env: &Environment,
    name: &str,
    elim_level: &UnivLevel,
    ind_levels: &[UnivLevel],
    params: &[Expr],
    motive: &Expr,
    minors: &[Expr],
    indices: &[Expr],
    major: &Expr,
) -> Option<Expr> {
    let (rec_decl, rec_levels) = select_recursor(env, name, elim_level, ind_levels)?;
    let mut args: Vec<Expr> = params.to_vec();
    args.push(motive.clone());
    args.extend(minors.iter().cloned());
    args.extend(indices.iter().cloned());
    args.push(major.clone());
    Some(build_app(
        Expr::const_(rec_decl.name.clone(), rec_levels),
        args,
    ))
}

/// Build a `casesOn` application (params, motive, indices, major premise,
/// minor premises), choosing the Prop auxiliary for a `Prop` elimination
/// when the inductive has one.  `None` when there is no `casesOn`.
#[allow(clippy::too_many_arguments)]
fn cases_on_app(
    env: &Environment,
    name: &str,
    elim_level: &UnivLevel,
    ind_levels: &[UnivLevel],
    params: &[Expr],
    motive: &Expr,
    indices: &[Expr],
    major: &Expr,
    minors: &[Expr],
) -> Option<Expr> {
    let decl = inductive_decl(env, name)?;
    let aux_name = if is_zero_level(elim_level) && decl.ind_cases_on_name.is_some() {
        decl.ind_cases_on_name.as_ref()?
    } else {
        decl.cases_on_name.as_ref()?
    };
    let aux_decl = env.get(aux_name)?;
    let level_params = match aux_decl {
        Declaration::Definition(d) => &d.level_params,
        Declaration::Axiom(d) => &d.level_params,
        Declaration::Inductive(d) => &d.level_params,
        Declaration::Constructor(d) => &d.level_params,
        Declaration::Recursor(d) => &d.level_params,
    };
    let levels = if level_params.len() == ind_levels.len() + 1 {
        let mut levels = ind_levels.to_vec();
        levels.push(elim_level.clone());
        levels
    } else {
        ind_levels.to_vec()
    };
    let mut args: Vec<Expr> = params.to_vec();
    args.push(motive.clone());
    args.extend(indices.iter().cloned());
    args.push(major.clone());
    args.extend(minors.iter().cloned());
    Some(build_app(Expr::const_(aux_name.clone(), levels), args))
}

/// Index binders of a recursor's motive, parameters instantiated, with
/// fresh binder names.
fn index_binders(
    rec_decl: &RecursorDecl,
    rec_levels: &[UnivLevel],
    params: &[Expr],
) -> Result<Vec<Binder>, KernelError> {
    let rec_ty = instantiate_univ_level(&rec_decl.ty, &rec_decl.level_params, rec_levels)?;
    let mut opened = rec_ty;
    for pos in 0..rec_decl.num_params {
        if let Expr::Pi(pi) = &opened {
            let replacement = params
                .get(pos)
                .cloned()
                .unwrap_or_else(|| Expr::fvar(pi.var.clone()));
            opened = instantiate_bvar(&pi.body, &replacement);
        }
    }
    let mut binders = Vec::new();
    if let Expr::Pi(pi) = &opened {
        let mut motive_pi = (*pi.t).clone();
        for _ in 0..rec_decl.num_indices {
            if let Expr::Pi(index_pi) = &motive_pi {
                let name = fresh_elim_name("elim.idx");
                binders.push((name.clone(), (*index_pi.t).clone()));
                motive_pi = instantiate_bvar(&index_pi.body, &Expr::fvar(name));
            }
        }
    }
    Ok(binders)
}

/// Field binders of a constructor, parameters substituted, with fresh
/// binder names.  `None` when the constructor is not in the environment.
fn constructor_fields(
    env: &Environment,
    ctor_name: &str,
    ind_levels: &[UnivLevel],
    params: &[Expr],
    num_params: usize,
) -> Result<Option<Vec<Binder>>, KernelError> {
    let Some(Declaration::Constructor(ctor_decl)) = env.get(ctor_name) else {
        return Ok(None);
    };
    let ctor_ty = instantiate_univ_level(&ctor_decl.ty, &ctor_decl.level_params, ind_levels)?;
    let mut binders: Vec<Binder> = Vec::new();
    let mut current = ctor_ty;
    while let Expr::Pi(pi) = &current {
        let name = fresh_elim_name("elim.field");
        binders.push((name.clone(), (*pi.t).clone()));
        current = instantiate_bvar(&pi.body, &Expr::fvar(name));
    }
    let rename: Vec<Binder> = (0..num_params.min(params.len()).min(binders.len()))
        .map(|pos| (binders[pos].0.clone(), params[pos].clone()))
        .collect();
    Ok(Some(
        binders
            .into_iter()
            .skip(num_params)
            .map(|(name, ty)| (name, subst_fvars(&ty, &rename)))
            .collect(),
    ))
}

/// Infer the universe level `u` of `expr`'s type (`expr : Sort u`) under
/// the active goal's local context.
fn infer_sort_level(
    expr: &Expr,
    env: &Environment,
    snapshot: &Snapshot,
) -> Result<UnivLevel, KernelError> {
    let local_context = current_goal_local_context(snapshot);
    let ty = whnf(&infer(expr, env, local_context, snapshot)?, env, snapshot)?;
    match &ty {
        Expr::Sort(sort) => Ok(sort.level.clone()),
        other => Err(KernelError::InvalidValue {
            message: format!("Expected a type (Sort), got {other}"),
            expr: Some(other.clone()),
        }),
    }
}

/// Motive over an inductive family returning a constant type.
fn constant_motive(
    env: &Environment,
    snapshot: &Snapshot,
    name: &str,
    ind_levels: &[UnivLevel],
    params: &[Expr],
    result_ty: &Expr,
) -> Result<Option<Expr>, KernelError> {
    let Some(decl) = inductive_decl(env, name) else {
        return Ok(None);
    };
    let Some(rec_decl) = decl
        .recursor_names
        .first()
        .and_then(|rec_name| match env.get(rec_name) {
            Some(Declaration::Recursor(rec)) => Some(rec),
            _ => None,
        })
    else {
        return Ok(None);
    };
    let mut rec_levels = ind_levels.to_vec();
    if rec_decl.level_params.len() == ind_levels.len() + 1 {
        rec_levels.push(infer_sort_level(result_ty, env, snapshot)?);
    }
    let mut binders = index_binders(rec_decl, &rec_levels, params)?;
    let major_name = fresh_elim_name("elim.x");
    let mut major_args: Vec<Expr> = params.to_vec();
    major_args.extend(binders.iter().map(|(name, _)| Expr::fvar(name.clone())));
    let major_ty = build_app(
        Expr::const_(name.to_string(), ind_levels.to_vec()),
        major_args,
    );
    binders.push((major_name, major_ty));
    Ok(Some(abstract_lam_telescope(&binders, result_ty.clone())))
}

/// The inductive family a type expression belongs to: declaration, universe
/// levels, parameters, indices.  `None` when the head is not an inductive.
fn index_inductive(
    env: &Environment,
    snapshot: &Snapshot,
    index_ty: &Expr,
) -> Result<Option<IndexFamily>, KernelError> {
    let reduced = whnf(index_ty, env, snapshot)?;
    let (head, args) = decompose_app(&reduced);
    let Expr::Const(EConst { name, levels }) = head else {
        return Ok(None);
    };
    let Some(decl) = inductive_decl(env, name) else {
        return Ok(None);
    };
    let args: Vec<Expr> = args.into_iter().cloned().collect();
    let num_params = decl.num_params.min(args.len());
    Ok(Some((
        decl.clone(),
        levels.clone(),
        args[..num_params].to_vec(),
        args[num_params..].to_vec(),
    )))
}

/// An application of the caller-named equality family:
/// `eq_name.{level} ty lhs rhs`.
fn equality_type(eq_name: &str, level: &UnivLevel, ty: &Expr, lhs: &Expr, rhs: &Expr) -> Expr {
    build_app(
        Expr::const_(eq_name.to_string(), vec![level.clone()]),
        [ty.clone(), lhs.clone(), rhs.clone()],
    )
}

/// Motive for eliminating an equality proof at `lhs`:
/// `fun y (h : eq_name ty lhs y) => body y`.
fn equality_motive(
    eq_name: &str,
    level: &UnivLevel,
    ty: &Expr,
    lhs: &Expr,
    body: impl Fn(&Expr) -> Expr,
) -> Expr {
    let y_name = fresh_elim_name("elim.y");
    let h_name = fresh_elim_name("elim.h");
    let y = Expr::fvar(y_name.clone());
    let binders = vec![
        (y_name, ty.clone()),
        (h_name, equality_type(eq_name, level, ty, lhs, &y)),
    ];
    abstract_lam_telescope(&binders, body(&y))
}

/// Eliminate an equality proof: apply the equality family's recursor with
/// `motive`, the `minor` case at `base`, and `proof : eq_name ty base target`.
#[allow(clippy::too_many_arguments)]
fn equality_eliminator_app(
    env: &Environment,
    eq_name: &str,
    eq_level: &UnivLevel,
    ty: &Expr,
    base: &Expr,
    motive: &Expr,
    minor: &Expr,
    target: &Expr,
    proof: &Expr,
    elim_level: &UnivLevel,
) -> Option<Expr> {
    eliminator_app(
        env,
        eq_name,
        elim_level,
        std::slice::from_ref(eq_level),
        &[ty.clone(), base.clone()],
        motive,
        std::slice::from_ref(minor),
        std::slice::from_ref(target),
        proof,
    )
}

/// Proof of `target` from an equation between distinct constructors of the
/// family `index_ty` belongs to, or `None` when the equation does not have
/// that shape.  The equality family and the true/false families (with the
/// true family's constructor) are named by the caller.
#[allow(clippy::too_many_arguments)]
fn discriminate_equality(
    env: &Environment,
    snapshot: &Snapshot,
    eq_name: &str,
    eq_level: &UnivLevel,
    index_ty: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    proof: &Expr,
    target: &Expr,
    elim_level: &UnivLevel,
    true_name: &str,
    true_ctor_name: &str,
    false_name: &str,
) -> Result<Option<Expr>, KernelError> {
    if env.get(true_name).is_none() || env.get(false_name).is_none() {
        return Ok(None);
    }
    let Some((decl, levels, params, indices)) = index_inductive(env, snapshot, index_ty)? else {
        return Ok(None);
    };
    let lhs_reduced = whnf(lhs, env, snapshot)?;
    let rhs_reduced = whnf(rhs, env, snapshot)?;
    let (lhs_head, _) = decompose_app(&lhs_reduced);
    let (rhs_head, _) = decompose_app(&rhs_reduced);
    let (Expr::Const(lhs_const), Expr::Const(rhs_const)) = (lhs_head, rhs_head) else {
        return Ok(None);
    };
    let ctor_names = &decl.constructor_names;
    if !ctor_names.contains(&lhs_const.name)
        || !ctor_names.contains(&rhs_const.name)
        || lhs_const.name == rhs_const.name
    {
        return Ok(None);
    }
    let prop = Expr::sort(UnivLevel::zero());
    let Some(motive) = constant_motive(env, snapshot, &decl.name, &levels, &params, &prop)? else {
        return Ok(None);
    };
    let mut minors = Vec::new();
    for ctor_name in ctor_names {
        let Some(fields) = constructor_fields(env, ctor_name, &levels, &params, decl.num_params)?
        else {
            return Ok(None);
        };
        let result = Expr::const_(
            if ctor_name == &lhs_const.name {
                true_name.to_string()
            } else {
                false_name.to_string()
            },
            Vec::new(),
        );
        minors.push(if fields.is_empty() {
            result
        } else {
            abstract_lam_telescope(&fields, result)
        });
    }
    let predicate = |value: &Expr| {
        cases_on_app(
            env,
            &decl.name,
            &UnivLevel::succ(Arc::new(UnivLevel::zero())),
            &levels,
            &params,
            &motive,
            &indices,
            value,
            &minors,
        )
    };
    if predicate(lhs).is_none() {
        return Ok(None);
    }
    let eq_motive = equality_motive(eq_name, eq_level, index_ty, lhs, |y| {
        predicate(y).unwrap_or_else(|| Expr::sort(UnivLevel::zero()))
    });
    let true_intro = Expr::const_(true_ctor_name.to_string(), Vec::new());
    let Some(false_proof) = equality_eliminator_app(
        env,
        eq_name,
        eq_level,
        index_ty,
        lhs,
        &eq_motive,
        &true_intro,
        rhs,
        proof,
        &UnivLevel::zero(),
    ) else {
        return Ok(None);
    };
    // Eliminate the false proof into the target.
    let false_motive = abstract_lam_telescope(
        &[(
            "_".to_string(),
            Expr::const_(false_name.to_string(), Vec::new()),
        )],
        target.clone(),
    );
    Ok(eliminator_app(
        env,
        false_name,
        elim_level,
        &[],
        &[],
        &false_motive,
        &[],
        &[],
        &false_proof,
    ))
}

/// Field equations derived from an equation between applications of the
/// same constructor, as `(field type, left field, right field, proof,
/// level)` tuples.  Only fields whose type mentions no constructor field
/// are derived; their projection is defined by case analysis with the left
/// field as the default value at other constructors.  The equality family
/// and its reflexivity constructor are named by the caller.
#[allow(clippy::too_many_arguments)]
fn inject_equality(
    env: &Environment,
    snapshot: &Snapshot,
    eq_name: &str,
    eq_level: &UnivLevel,
    index_ty: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    proof: &Expr,
    refl_ctor_name: &str,
) -> Result<Option<Vec<FieldEquation>>, KernelError> {
    let Some((decl, levels, params, indices)) = index_inductive(env, snapshot, index_ty)? else {
        return Ok(None);
    };
    let lhs_reduced = whnf(lhs, env, snapshot)?;
    let rhs_reduced = whnf(rhs, env, snapshot)?;
    let (lhs_head, lhs_args) = decompose_app(&lhs_reduced);
    let (rhs_head, rhs_args) = decompose_app(&rhs_reduced);
    let (Expr::Const(lhs_const), Expr::Const(rhs_const)) = (lhs_head, rhs_head) else {
        return Ok(None);
    };
    if lhs_const.name != rhs_const.name || !decl.constructor_names.contains(&lhs_const.name) {
        return Ok(None);
    }
    let num_params = decl.num_params;
    if lhs_args.len() < num_params || rhs_args.len() < num_params {
        return Ok(None);
    }
    let lhs_fields: Vec<Expr> = lhs_args[num_params..]
        .iter()
        .map(|e| (*e).clone())
        .collect();
    let rhs_fields: Vec<Expr> = rhs_args[num_params..]
        .iter()
        .map(|e| (*e).clone())
        .collect();
    let Some(fields) = constructor_fields(env, &lhs_const.name, &levels, &params, num_params)?
    else {
        return Ok(None);
    };
    if fields.len() != lhs_fields.len() {
        return Ok(None);
    }
    let lhs_field_vars: HashSet<&str> = lhs_fields
        .iter()
        .filter_map(|arg| match arg {
            Expr::FVar(v) => Some(v.name.as_str()),
            _ => None,
        })
        .collect();
    let field_names: HashSet<&str> = fields.iter().map(|(name, _)| name.as_str()).collect();
    let mut derived = Vec::new();
    for (pos, ((_, field_ty), lhs_field, rhs_field)) in fields
        .iter()
        .zip(lhs_fields.iter())
        .zip(rhs_fields.iter())
        .enumerate()
        .map(|(pos, ((field, lhs_field), rhs_field))| (pos, (field, lhs_field, rhs_field)))
    {
        // Field type with earlier left fields substituted.
        let subst: Vec<Binder> = (0..pos)
            .map(|p| (fields[p].0.clone(), lhs_fields[p].clone()))
            .collect();
        let field_ty_at = subst_fvars(field_ty, &subst);
        let mentioned = collect_fvar_names(&field_ty_at);
        if mentioned
            .iter()
            .any(|name| lhs_field_vars.contains(name.as_str()))
            || mentioned
                .iter()
                .any(|name| field_names.contains(name.as_str()))
        {
            continue;
        }
        let Some(motive) =
            constant_motive(env, snapshot, &decl.name, &levels, &params, &field_ty_at)?
        else {
            continue;
        };
        let mut minors = Vec::new();
        let mut ok = true;
        for ctor_name in &decl.constructor_names {
            let Some(ctor_fields) =
                constructor_fields(env, ctor_name, &levels, &params, num_params)?
            else {
                ok = false;
                break;
            };
            let result = if ctor_name == &lhs_const.name && pos < ctor_fields.len() {
                Expr::fvar(ctor_fields[pos].0.clone())
            } else {
                lhs_field.clone()
            };
            minors.push(if ctor_fields.is_empty() {
                result
            } else {
                abstract_lam_telescope(&ctor_fields, result)
            });
        }
        if !ok {
            continue;
        }
        let field_level = infer_sort_level(&field_ty_at, env, snapshot)?;
        let projection = |value: &Expr| {
            cases_on_app(
                env,
                &decl.name,
                &field_level,
                &levels,
                &params,
                &motive,
                &indices,
                value,
                &minors,
            )
        };
        let Some(proj_lhs) = projection(lhs) else {
            continue;
        };
        let eq_motive = equality_motive(eq_name, eq_level, index_ty, lhs, |y| {
            equality_type(
                eq_name,
                &field_level,
                &field_ty_at,
                &proj_lhs,
                &projection(y).unwrap_or_else(|| lhs_field.clone()),
            )
        });
        let refl = build_app(
            Expr::const_(refl_ctor_name.to_string(), vec![field_level.clone()]),
            [field_ty_at.clone(), proj_lhs.clone()],
        );
        let Some(field_proof) = equality_eliminator_app(
            env,
            eq_name,
            eq_level,
            index_ty,
            lhs,
            &eq_motive,
            &refl,
            rhs,
            proof,
            &UnivLevel::zero(),
        ) else {
            continue;
        };
        derived.push((
            field_ty_at,
            lhs_field.clone(),
            rhs_field.clone(),
            field_proof,
            field_level,
        ));
    }
    Ok(if derived.is_empty() {
        None
    } else {
        Some(derived)
    })
}

/// Transport a proof of `statement` (with `var_name` replaced by `from`,
/// and the `family` binders at their cleaned types) along
/// `proof : eq_name index_ty from var_name` to a proof of the statement
/// with the family binders rebound.  The equality family is named by the
/// caller; which binders form the family is the caller's decision.
#[allow(clippy::too_many_arguments)]
fn transport_equality(
    env: &Environment,
    eq_name: &str,
    eq_level: &UnivLevel,
    index_ty: &Expr,
    from: &Expr,
    var_name: &str,
    proof: &Expr,
    family: &[Binder],
    statement: &Expr,
    body: &Expr,
    elim_level: &UnivLevel,
) -> Option<Expr> {
    let y_name = fresh_elim_name("elim.y");
    let fresh_names: Vec<String> = family
        .iter()
        .map(|_| fresh_elim_name("elim.family"))
        .collect();
    let rename: Vec<Binder> = family
        .iter()
        .zip(fresh_names.iter())
        .map(|((name, _), fresh)| (name.clone(), Expr::fvar(fresh.clone())))
        .collect();
    let motive_binders: Vec<Binder> = family
        .iter()
        .zip(fresh_names.iter())
        .map(|((_, ty), fresh)| {
            let at_y = subst_fvars(ty, &[(var_name.to_string(), Expr::fvar(y_name.clone()))]);
            (fresh.clone(), subst_fvars(&at_y, &rename))
        })
        .collect();
    let motive_statement = {
        let at_y = subst_fvars(
            statement,
            &[(var_name.to_string(), Expr::fvar(y_name.clone()))],
        );
        subst_fvars(&at_y, &rename)
    };
    let motive_body = if motive_binders.is_empty() {
        motive_statement
    } else {
        abstract_pi_telescope(&motive_binders, motive_statement)
    };
    // The motive binds `y` itself, so build it directly rather than
    // through `equality_motive` (which would choose its own name).
    let h_name = fresh_elim_name("elim.h");
    let eq_motive = abstract_lam_telescope(
        &[
            (y_name.clone(), index_ty.clone()),
            (
                h_name,
                equality_type(eq_name, eq_level, index_ty, from, &Expr::fvar(y_name)),
            ),
        ],
        motive_body,
    );
    let cleaned_family: Vec<Binder> = family
        .iter()
        .map(|(name, ty)| {
            (
                name.clone(),
                subst_fvars(ty, &[(var_name.to_string(), from.clone())]),
            )
        })
        .collect();
    let minor = if cleaned_family.is_empty() {
        body.clone()
    } else {
        abstract_lam_telescope(&cleaned_family, body.clone())
    };
    let transported = equality_eliminator_app(
        env,
        eq_name,
        eq_level,
        index_ty,
        from,
        &eq_motive,
        &minor,
        &Expr::fvar(var_name.to_string()),
        proof,
        elim_level,
    )?;
    if family.is_empty() {
        Some(transported)
    } else {
        Some(build_app(
            transported,
            family.iter().map(|(name, _)| Expr::fvar(name.clone())),
        ))
    }
}

// ---------------------------------------------------------------------------
// PyO3 Exposed Calculation Functions
// ---------------------------------------------------------------------------

fn with_env<T, F>(manager: &ProofManager, f: F) -> PyResult<T>
where
    F: FnOnce(&Environment) -> Result<T, KernelError>,
{
    let py_env: PyEnvironment = manager.env();
    let shared = py_env.shared();
    let env_guard = shared
        .read()
        .map_err(|_| pyo3::exceptions::PyRuntimeError::new_err("Environment read lock poisoned"))?;
    Ok(f(&env_guard)?)
}

/// Instantiate all solved metavariables in `expr` using `manager`'s current snapshot.
#[pyfunction]
#[pyo3(name = "instantiate_mvars")]
pub fn py_instantiate_mvars(expr: Expr, manager: &ProofManager) -> PyResult<Expr> {
    Ok(instantiate_mvars(
        &expr,
        manager.session().current_snapshot(),
    )?)
}

/// Reduce `expr` to Weak Head Normal Form under `manager`'s active goal and environment.
#[pyfunction]
#[pyo3(name = "whnf")]
pub fn py_whnf(expr: Expr, manager: &ProofManager) -> PyResult<Expr> {
    let snapshot = manager.session().current_snapshot();
    with_env(manager, |env| whnf(&expr, env, snapshot))
}

/// Check definitional equality of `t` and `s` under `manager`'s active goal and environment.
#[pyfunction]
#[pyo3(name = "is_def_eq")]
pub fn py_is_def_eq(t: Expr, s: Expr, manager: &ProofManager) -> PyResult<bool> {
    let snapshot = manager.session().current_snapshot();
    with_env(manager, |env| is_def_eq(&t, &s, env, snapshot))
}

/// Infer the type of `expr` under `manager`'s environment and optional `goal` (defaults
/// to the current active goal in `manager`).
#[pyfunction]
#[pyo3(name = "infer", signature = (expr, manager, goal = None))]
pub fn py_infer(expr: Expr, manager: &ProofManager, goal: Option<&Goal>) -> PyResult<Expr> {
    let snapshot = manager.session().current_snapshot();
    let local_context: &[LocalDecl] = match goal {
        Some(g) => g.local_context.as_slice(),
        None => current_goal_local_context(snapshot),
    };
    with_env(manager, |env| infer(&expr, env, local_context, snapshot))
}

/// Rewrite subterms in `expr` that are definitionally equal to `old` into `new`.
#[pyfunction]
#[pyo3(name = "rewrite_def_eq", signature = (expr, old, new, manager, goal = None))]
pub fn py_rewrite_def_eq(
    expr: Expr,
    old: crate::ast::expr::ExprInput,
    new: crate::ast::expr::ExprInput,
    manager: &ProofManager,
    goal: Option<&Goal>,
) -> PyResult<(Expr, bool)> {
    let snapshot = manager.session().current_snapshot();
    let local_context: &[LocalDecl] = match goal {
        Some(g) => &g.local_context,
        None => current_goal_local_context(snapshot),
    };
    with_env(manager, |env| {
        rewrite_def_eq(&expr, &old.0, &new.0, local_context, env, snapshot)
    })
}

/// Recursively normalize `expr` under `manager`'s active goal and environment.
#[pyfunction]
#[pyo3(name = "normalize", signature = (expr, manager, unfolding = None))]
pub fn py_normalize(
    expr: Expr,
    manager: &ProofManager,
    unfolding: Option<Vec<String>>,
) -> PyResult<Expr> {
    let snapshot = manager.session().current_snapshot();
    let allowed: Option<HashSet<String>> = unfolding.map(|names| names.into_iter().collect());
    with_env(manager, |env| {
        normalize(&expr, env, snapshot, allowed.as_ref())
    })
}

/// Instantiate universe parameters in `expr` through the kernel's checked
/// entry point (arity and parameters >= 1 are enforced there).
#[pyfunction]
#[pyo3(name = "instantiate_univ_level")]
pub fn py_instantiate_univ_level(
    expr: Expr,
    params: Vec<String>,
    args: Vec<UnivLevelInput>,
) -> PyResult<Expr> {
    let resolved_args = args
        .into_iter()
        .map(try_build_univ_level)
        .collect::<PyResult<Vec<_>>>()?;
    Ok(instantiate_univ_level(&expr, &params, &resolved_args)?)
}

fn resolve_levels(levels: Vec<UnivLevelInput>) -> PyResult<Vec<UnivLevel>> {
    levels.into_iter().map(try_build_univ_level).collect()
}

/// Index binders of `inductive_name`'s motive (parameters instantiated)
/// and the major premise type over them.
#[pyfunction]
#[pyo3(name = "motive_index_binders")]
#[allow(clippy::too_many_arguments)]
pub fn py_motive_index_binders(
    manager: &ProofManager,
    inductive_name: String,
    elim_level: UnivLevelInput,
    ind_levels: Vec<UnivLevelInput>,
    params: Vec<Expr>,
) -> PyResult<Option<(Vec<Binder>, Expr)>> {
    let elim_level = try_build_univ_level(elim_level)?;
    let ind_levels = resolve_levels(ind_levels)?;
    with_env(manager, |env| {
        let Some((rec_decl, rec_levels)) =
            select_recursor(env, &inductive_name, &elim_level, &ind_levels)
        else {
            return Ok(None);
        };
        let binders = index_binders(rec_decl, &rec_levels, &params)?;
        let mut major_args: Vec<Expr> = params.clone();
        major_args.extend(binders.iter().map(|(name, _)| Expr::fvar(name.clone())));
        let major_ty = build_app(Expr::const_(inductive_name.clone(), ind_levels), major_args);
        Ok(Some((binders, major_ty)))
    })
}

/// Proof of `target` from an equation between distinct constructors; see
/// `discriminate_equality`.  The equality and true/false families are
/// named by the caller.
#[pyfunction]
#[pyo3(name = "discriminate_equality")]
#[allow(clippy::too_many_arguments)]
pub fn py_discriminate_equality(
    manager: &ProofManager,
    eq_name: String,
    eq_level: UnivLevelInput,
    index_ty: Expr,
    lhs: Expr,
    rhs: Expr,
    proof: Expr,
    target: Expr,
    elim_level: UnivLevelInput,
    true_name: String,
    true_ctor_name: String,
    false_name: String,
) -> PyResult<Option<Expr>> {
    let eq_level = try_build_univ_level(eq_level)?;
    let elim_level = try_build_univ_level(elim_level)?;
    let snapshot = manager.session().current_snapshot();
    with_env(manager, |env| {
        discriminate_equality(
            env,
            snapshot,
            &eq_name,
            &eq_level,
            &index_ty,
            &lhs,
            &rhs,
            &proof,
            &target,
            &elim_level,
            &true_name,
            &true_ctor_name,
            &false_name,
        )
    })
}

/// Field equations from an equation between same-constructor applications;
/// see `inject_equality`.  The equality family and its reflexivity
/// constructor are named by the caller.
#[pyfunction]
#[pyo3(name = "inject_equality")]
#[allow(clippy::too_many_arguments)]
pub fn py_inject_equality(
    manager: &ProofManager,
    eq_name: String,
    eq_level: UnivLevelInput,
    index_ty: Expr,
    lhs: Expr,
    rhs: Expr,
    proof: Expr,
    refl_ctor_name: String,
) -> PyResult<Option<Vec<FieldEquation>>> {
    let eq_level = try_build_univ_level(eq_level)?;
    let snapshot = manager.session().current_snapshot();
    with_env(manager, |env| {
        inject_equality(
            env,
            snapshot,
            &eq_name,
            &eq_level,
            &index_ty,
            &lhs,
            &rhs,
            &proof,
            &refl_ctor_name,
        )
    })
}

/// Transport `body` along an equality proof; see `transport_equality`.
/// The equality family is named by the caller.
#[pyfunction]
#[pyo3(name = "transport_equality")]
#[allow(clippy::too_many_arguments)]
pub fn py_transport_equality(
    manager: &ProofManager,
    eq_name: String,
    eq_level: UnivLevelInput,
    index_ty: Expr,
    from_expr: Expr,
    var_name: String,
    proof: Expr,
    family: Vec<Binder>,
    statement: Expr,
    body: Expr,
    elim_level: UnivLevelInput,
) -> PyResult<Option<Expr>> {
    let eq_level = try_build_univ_level(eq_level)?;
    let elim_level = try_build_univ_level(elim_level)?;
    with_env(manager, |env| {
        Ok(transport_equality(
            env,
            &eq_name,
            &eq_level,
            &index_ty,
            &from_expr,
            &var_name,
            &proof,
            &family,
            &statement,
            &body,
            &elim_level,
        ))
    })
}

/// Register calculation functions into the `poussins._core` Python module.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(py_instantiate_mvars, m)?)?;
    m.add_function(wrap_pyfunction!(py_whnf, m)?)?;
    m.add_function(wrap_pyfunction!(py_is_def_eq, m)?)?;
    m.add_function(wrap_pyfunction!(py_infer, m)?)?;
    m.add_function(wrap_pyfunction!(py_rewrite_def_eq, m)?)?;
    m.add_function(wrap_pyfunction!(py_normalize, m)?)?;
    m.add_function(wrap_pyfunction!(py_instantiate_univ_level, m)?)?;
    m.add_function(wrap_pyfunction!(py_motive_index_binders, m)?)?;
    m.add_function(wrap_pyfunction!(py_discriminate_equality, m)?)?;
    m.add_function(wrap_pyfunction!(py_inject_equality, m)?)?;
    m.add_function(wrap_pyfunction!(py_transport_equality, m)?)?;
    Ok(())
}
