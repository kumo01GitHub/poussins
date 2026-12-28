//! Type inference for expressions in the poussins kernel.
//!
//! Internal kernel module decoupled from `state::Goal` and Python/PyO3 boundaries:
//! - `Sort(u)`          ==> `Sort(succ(u))`
//! - `FVar(x)`          ==> lookup `x` in local context (inner binders first, then outer hypotheses)
//! - `Const(c, ls)`     ==> declaration type with universe level instantiation (`instantiate_univ_level`)
//! - `App(f, a)`        ==> WHNF-reduce `infer(f)` to `Pi(_, dom, body)`, check `infer(a) ≡ dom`,
//!                          return `instantiate_bvar(body, a)`
//! - `Lam(x, t, b)`     ==> verify `infer(t)` reduces to `Sort`, open `b` with `x : t`,
//!                          infer `body_ty`, return `Pi(x, t, bind(body_ty, x))`
//! - `Pi(x, t, b)`      ==> reduce `infer(t)` to `Sort(u)`, open `b` with `x : t`,
//!                          reduce `infer(b)` to `Sort(v)`; return `Sort(0)` if `v` is zero
//!                          (impredicative `Prop`), else `Sort(max(u, v))`
//! - `Let(x, t, v, b)`  ==> verify `infer(t)` reduces to `Sort` and `infer(v) ≡ t`,
//!                          bind `x : t := v` in scope and infer `b` without eager substitution
//! - `Lit(...)`        ==> the literal's root type, only when that declaration is primitive
//!

use std::cell::Cell;
use std::sync::Arc;

use crate::ast::expr::{Expr, Literal};
use crate::ast::ops::{bind, collect_mvar_ids, instantiate_bvar};
use crate::ast::univ_level::UnivLevel;
use crate::environment::declaration::Declaration;
use crate::environment::environment::Environment;
use crate::error::KernelError;
use crate::kernel::equality::{instantiate_univ_level, is_def_eq_arc, is_zero_univ_level};
use crate::kernel::primitive::prim::is_prim;
use crate::kernel::reduction::whnf_arc;
use crate::state::goal::LocalDecl;

const MAX_INFER_DEPTH: usize = 512;

thread_local! {
    static INFER_DEPTH: Cell<usize> = const { Cell::new(0) };
}

struct InferDepthGuard;

impl InferDepthGuard {
    fn enter() -> Option<Self> {
        INFER_DEPTH.with(|depth| {
            let current = depth.get();
            if current >= MAX_INFER_DEPTH {
                None
            } else {
                depth.set(current + 1);
                Some(Self)
            }
        })
    }
}

impl Drop for InferDepthGuard {
    fn drop(&mut self) {
        INFER_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

// ---------------------------------------------------------------------------
// Internal Local Scope (decoupled from `state::Goal`)
// ---------------------------------------------------------------------------

/// Lightweight scope combining caller-supplied hypotheses (e.g. `&goal.local_context`
/// or `&[]` at top-level) with inner binder variables opened during inference.
pub(crate) struct InferScope<'a> {
    outer: &'a [LocalDecl],
    inner: Vec<LocalDecl>,
}

impl<'a> InferScope<'a> {
    pub(crate) fn new(outer: &'a [LocalDecl]) -> Self {
        Self {
            outer,
            inner: Vec::new(),
        }
    }

    fn push(&mut self, name: String, ty: Arc<Expr>) {
        self.inner
            .push(LocalDecl::hypothesis(name, Arc::unwrap_or_clone(ty)));
    }

    fn pop(&mut self) {
        self.inner.pop();
    }

    pub(crate) fn local_context(&self) -> Vec<LocalDecl> {
        let mut context = self.outer.to_vec();
        context.extend(self.inner.iter().cloned());
        context
    }

    /// Look up the most recent binding for `name` (inner binders shadow outer hypotheses,
    /// and later entries shadow earlier entries, matching `Goal::lookup_local`).
    fn lookup(&self, name: &str) -> Option<Arc<Expr>> {
        if let Some(binding) = self.inner.iter().rev().find(|binding| binding.name == name) {
            return Some(Arc::new(binding.ty.clone()));
        }
        self.outer
            .iter()
            .rev()
            .find(|binding| binding.name == name)
            .map(|binding| Arc::new(binding.ty.clone()))
    }

    pub(crate) fn push_let(&mut self, name: String, ty: Arc<Expr>, value: Arc<Expr>) {
        self.inner.push(LocalDecl::let_binding(
            name,
            Arc::unwrap_or_clone(ty),
            Arc::unwrap_or_clone(value),
        ));
    }

    pub(crate) fn outer(&self) -> &[LocalDecl] {
        self.outer
    }

    pub(crate) fn inner(&self) -> &[LocalDecl] {
        &self.inner
    }
}

fn resolve_universe_assignment(
    expected: &UnivLevel,
    actual: &UnivLevel,
    assignments: &mut Vec<(String, UnivLevel)>,
) -> bool {
    if expected == actual {
        return true;
    }
    match (expected, actual) {
        (UnivLevel::Param(p), _) => {
            // Universe parameters range over levels >= 1; never assign `0`.
            if is_zero_univ_level(actual) {
                return false;
            }
            if let Some((_, assigned)) = assignments.iter().find(|(name, _)| name == &p.name) {
                assigned == actual
            } else {
                assignments.push((p.name.clone(), actual.clone()));
                true
            }
        }
        (UnivLevel::Succ(left), UnivLevel::Succ(right)) => {
            resolve_universe_assignment(&left.pred, &right.pred, assignments)
        }
        (UnivLevel::Max(left), UnivLevel::Max(right)) => {
            resolve_universe_assignment(&left.left, &right.left, assignments)
                && resolve_universe_assignment(&left.right, &right.right, assignments)
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Entry Points
// ---------------------------------------------------------------------------

/// Infer the type of `expr` under `env` and an ordered slice of local hypotheses `local_context`.
pub(crate) fn infer(
    expr: &Expr,
    env: &Environment,
    local_context: &[LocalDecl],
) -> Result<Expr, KernelError> {
    let mut scope = InferScope::new(local_context);
    let arc_ty = infer_arc(&Arc::new(expr.clone()), env, &mut scope)?;
    Ok(Arc::try_unwrap(arc_ty).unwrap_or_else(|a| (*a).clone()))
}

/// Check whether `expr` has a type that reduces to `Prop` (`Sort(0)`).
///
/// The sort level is compared definitionally (via `is_zero_univ_level`), not
/// syntactically, so levels that are equal to `0` without being literally
/// `Zero` -- e.g. `max(0, 0)` -- count as `Prop` as well.
pub(crate) fn is_prop(expr: &Expr, env: &Environment, local_context: &[LocalDecl]) -> bool {
    let mut scope = InferScope::new(local_context);
    let Ok(expr_ty) = infer_arc(&Arc::new(expr.clone()), env, &mut scope) else {
        return false;
    };
    let Ok(expr_ty_sort) = infer_arc(&expr_ty, env, &mut scope) else {
        return false;
    };
    let Ok(expr_ty_sort) = whnf_arc(expr_ty_sort, env, scope.outer(), scope.inner()) else {
        return false;
    };
    matches!(
        &*expr_ty_sort,
        Expr::Sort(sort) if is_zero_univ_level(&sort.level)
    )
}

/// Infer the type of an `Arc<Expr>` node in the pure kernel (rejecting any `Expr::MVar`).
pub(crate) fn infer_arc(
    expr: &Arc<Expr>,
    env: &Environment,
    scope: &mut InferScope<'_>,
) -> Result<Arc<Expr>, KernelError> {
    infer_arc_with_mvar(expr, env, scope, &mut |mvar_id| {
        Err(KernelError::KernelValueError {
            message: format!(
                "Cannot infer type of metavariable '?{mvar_id}' without a metavariable context"
            ),
            expr: Some((**expr).clone()),
        })
    })
}

/// Infer the type of an `Arc<Expr>` node, resolving unassigned metavariables via `resolve_mvar`.
///
/// The error type is generic over the caller's wrapping: kernel-judged
/// failures convert through `From<KernelError>`, and the metavariable
/// resolver may fail in the caller's own error type (for example the
/// elaborator reporting an unknown goal as its own state error).
pub(crate) fn infer_arc_with_mvar<E, F>(
    expr: &Arc<Expr>,
    env: &Environment,
    scope: &mut InferScope<'_>,
    resolve_mvar: &mut F,
) -> Result<Arc<Expr>, E>
where
    E: From<KernelError>,
    F: FnMut(&str) -> Result<Arc<Expr>, E>,
{
    let _guard = InferDepthGuard::enter().ok_or_else(|| KernelError::KernelValueError {
        message: format!("Type inference exceeded maximum depth of {MAX_INFER_DEPTH}"),
        expr: Some((**expr).clone()),
    })?;
    match &**expr {
        Expr::Sort(s) => {
            let next_level = UnivLevel::succ(Arc::new(s.level.clone()));
            Ok(Arc::new(Expr::sort(next_level)))
        }
        Expr::BVar(b) => Err(KernelError::UnboundBVar {
            idx: b.idx,
            context_len: scope.outer.len() + scope.inner.len(),
        }
        .into()),
        Expr::MVar(m) => resolve_mvar(&m.id),
        Expr::FVar(v) => scope.lookup(&v.name).ok_or_else(|| {
            KernelError::UnknownFVar {
                name: v.name.clone(),
            }
            .into()
        }),
        Expr::Const(c) => infer_const(&c.name, &c.levels, env).map_err(E::from),
        Expr::App(app) => {
            let fn_ty = infer_arc_with_mvar(&app.f, env, scope, resolve_mvar)?;
            let fn_ty_whnf = whnf_arc(fn_ty, env, scope.outer(), scope.inner())?;
            let Expr::Pi(pi) = &*fn_ty_whnf else {
                return Err(KernelError::NotAPi {
                    expr: (*app.f).clone(),
                    inferred_type: (*fn_ty_whnf).clone(),
                }
                .into());
            };
            let arg_ty = infer_arc_with_mvar(&app.arg, env, scope, resolve_mvar)?;
            let local_context = scope.local_context();
            if is_def_eq_arc(Arc::clone(&arg_ty), Arc::clone(&pi.t), env, &local_context) {
                return Ok(Arc::new(instantiate_bvar(&pi.body, &app.arg)));
            }

            if let (Expr::Sort(expected), Expr::Sort(actual)) = (&*pi.t, &*arg_ty) {
                let mut assignments = Vec::new();
                if resolve_universe_assignment(&expected.level, &actual.level, &mut assignments) {
                    let params: Vec<String> =
                        assignments.iter().map(|(name, _)| name.clone()).collect();
                    let args: Vec<UnivLevel> =
                        assignments.iter().map(|(_, level)| level.clone()).collect();
                    let resolved_body = instantiate_univ_level(&pi.body, &params, &args)?;
                    return Ok(Arc::new(instantiate_bvar(&resolved_body, &app.arg)));
                }
            }

            Err(KernelError::type_mismatch(
                (*pi.t).clone(),
                (*arg_ty).clone(),
                Some((*app.arg).clone()),
            )
            .into())
        }
        Expr::Lam(lam) => {
            // 1. Domain `lam.t` must be a well-formed type (reduces in WHNF to a `Sort`).
            let dom_ty = infer_arc_with_mvar(&lam.t, env, scope, resolve_mvar)?;
            let dom_ty_whnf = whnf_arc(dom_ty, env, scope.outer(), scope.inner())?;
            let Expr::Sort(_) = &*dom_ty_whnf else {
                return Err(KernelError::NotASort {
                    expr: (*lam.t).clone(),
                    inferred_type: (*dom_ty_whnf).clone(),
                }
                .into());
            };

            // 2. Open the body with a fresh FVar `x : lam.t` and infer its type.
            let bind_display_name = lam.var != "_" && !collect_mvar_ids(&lam.body).is_empty();
            let fvar_name = fresh_infer_fvar_name();
            let fvar = Expr::fvar(fvar_name.clone());
            scope.push(fvar_name.clone(), Arc::clone(&lam.t));
            let opened_body = Arc::new(instantiate_bvar(&lam.body, &fvar));
            let body_ty = infer_arc_with_mvar(&opened_body, env, scope, resolve_mvar);
            scope.pop();
            let body_ty = body_ty?;

            // 3. Re-abstract metavariable statements that use the newly
            // introduced display name, then abstract the fresh opening
            // variable. An existing outer name must remain free to avoid
            // capture by this binder.
            let body_ty = if bind_display_name {
                Arc::new(bind(&body_ty, &lam.var))
            } else {
                body_ty
            };
            let abstract_body_ty = Arc::new(bind(&body_ty, &fvar_name));
            Ok(Arc::new(Expr::pi(
                lam.var.clone(),
                Arc::clone(&lam.t),
                abstract_body_ty,
            )))
        }
        Expr::Pi(pi) => {
            // 1. Domain `pi.t : Sort(u)`
            let dom_ty = infer_arc_with_mvar(&pi.t, env, scope, resolve_mvar)?;
            let dom_ty_whnf = whnf_arc(dom_ty, env, scope.outer(), scope.inner())?;
            let Expr::Sort(u_sort) = &*dom_ty_whnf else {
                return Err(KernelError::NotASort {
                    expr: (*pi.t).clone(),
                    inferred_type: (*dom_ty_whnf).clone(),
                }
                .into());
            };

            // 2. Codomain `pi.body[x] : Sort(v)` under `x : pi.t`
            let fvar_name = fresh_infer_fvar_name();
            let fvar = Expr::fvar(fvar_name.clone());
            scope.push(fvar_name, Arc::clone(&pi.t));
            let opened_body = Arc::new(instantiate_bvar(&pi.body, &fvar));
            let codom_ty = infer_arc_with_mvar(&opened_body, env, scope, resolve_mvar);
            scope.pop();
            let codom_ty = codom_ty?;
            let codom_ty_whnf = whnf_arc(codom_ty, env, scope.outer(), scope.inner())?;
            let Expr::Sort(v_sort) = &*codom_ty_whnf else {
                return Err(KernelError::NotASort {
                    expr: (*opened_body).clone(),
                    inferred_type: (*codom_ty_whnf).clone(),
                }
                .into());
            };

            // 3. Product universe: impredicative `Prop` when the codomain
            //    sort is `Sort(0)`, otherwise `Sort(max(u, v))`. Universe
            //    parameters are >= 1, so `v` is definitely zero or not.
            if is_zero_univ_level(&v_sort.level) {
                Ok(Arc::new(Expr::sort(UnivLevel::zero())))
            } else {
                Ok(Arc::new(Expr::sort(UnivLevel::max(
                    Arc::new(u_sort.level.clone()),
                    Arc::new(v_sort.level.clone()),
                ))))
            }
        }
        Expr::Let(let_expr) => {
            // 1. Declared type `let_expr.t` must be a valid `Sort`.
            let decl_ty = infer_arc_with_mvar(&let_expr.t, env, scope, resolve_mvar)?;
            let decl_ty_whnf = whnf_arc(decl_ty, env, scope.outer(), scope.inner())?;
            let Expr::Sort(_) = &*decl_ty_whnf else {
                return Err(KernelError::NotASort {
                    expr: (*let_expr.t).clone(),
                    inferred_type: (*decl_ty_whnf).clone(),
                }
                .into());
            };

            // 2. Value must match the declared type `let_expr.t`.
            let val_ty = infer_arc_with_mvar(&let_expr.value, env, scope, resolve_mvar)?;
            let local_context = scope.local_context();
            if !is_def_eq_arc(
                Arc::clone(&val_ty),
                Arc::clone(&let_expr.t),
                env,
                &local_context,
            ) {
                return Err(KernelError::type_mismatch(
                    (*let_expr.t).clone(),
                    (*val_ty).clone(),
                    Some((*let_expr.value).clone()),
                )
                .into());
            }

            // 3. Open `body` with a fresh FVar bound as a local `let` in `scope`
            //    to preserve sharing and defer zeta reduction until actually needed.
            let fvar_name = fresh_infer_fvar_name();
            let fvar = Expr::fvar(fvar_name.clone());
            scope.push_let(
                fvar_name.clone(),
                Arc::clone(&let_expr.t),
                Arc::clone(&let_expr.value),
            );
            let opened_body = Arc::new(instantiate_bvar(&let_expr.body, &fvar));
            let body_ty = infer_arc_with_mvar(&opened_body, env, scope, resolve_mvar);
            scope.pop();
            let body_ty = body_ty?;

            // Re-wrap as `Let` only if the inferred type mentions the fresh let-variable,
            // avoiding any leakage of internal `#infer.*` free variables.
            let abstracted = bind(&body_ty, &fvar_name);
            if abstracted.loose_bvar_range() > 0 {
                Ok(Arc::new(Expr::let_(
                    let_expr.var.clone(),
                    Arc::clone(&let_expr.t),
                    Arc::clone(&let_expr.value),
                    Arc::new(abstracted),
                )))
            } else {
                Ok(body_ty)
            }
        }
        Expr::Lit(lit) => infer_literal(&lit.lit, env).map_err(E::from),
    }
}

// ---------------------------------------------------------------------------
// Core Type Inference Engine Helpers
// ---------------------------------------------------------------------------

/// Create a fresh free variable name for opening binders during inference.
///
/// The `#` namespace is reserved for kernel-internal names; the UUID suffix
/// makes the name unpredictable, so a caller-supplied `FVar` cannot collide
/// with (and be captured by) a binder opened here.
#[inline]
fn fresh_infer_fvar_name() -> String {
    format!("#infer.{}", uuid::Uuid::new_v4())
}

// ---------------------------------------------------------------------------
// Helpers: Constant Lookup & Literals
// ---------------------------------------------------------------------------

/// Look up a constant in `env` and instantiate its universe level parameters.
fn infer_const(
    name: &str,
    levels: &[UnivLevel],
    env: &Environment,
) -> Result<Arc<Expr>, KernelError> {
    let decl = env.get(name).ok_or_else(|| KernelError::UnknownConstant {
        name: name.to_string(),
    })?;
    let (decl_ty, level_params) = match decl {
        Declaration::Definition(d) => (&d.ty, &d.level_params),
        Declaration::Axiom(d) => (&d.ty, &d.level_params),
        Declaration::Inductive(d) => (&d.ty, &d.level_params),
        Declaration::Constructor(d) => (&d.ty, &d.level_params),
        Declaration::Recursor(d) => (&d.ty, &d.level_params),
    };
    if level_params.len() != levels.len() {
        return Err(KernelError::InvalidUniverseArity {
            name: name.to_string(),
            expected: level_params.len(),
            actual: levels.len(),
        });
    }
    // Universe parameters range over levels >= 1; they cannot be
    // instantiated with `Prop` (`Sort(0)`).
    for (param, level) in level_params.iter().zip(levels) {
        if is_zero_univ_level(level) {
            return Err(KernelError::KernelValueError {
                message: format!(
                    "universe parameter '{param}' of '{name}' cannot be instantiated with level {level}: parameters range over levels >= 1"
                ),
                expr: None,
            });
        }
    }
    let inst_ty = instantiate_univ_level(decl_ty, level_params, levels)?;
    Ok(Arc::new(inst_ty))
}

/// Infer the type of a literal. Its root declaration must exist in
/// the environment as a primitive declaration registered through a
/// primitive bundle; a same-name custom declaration does not give
/// the literal a type.
fn infer_literal(value: &Literal, env: &Environment) -> Result<Arc<Expr>, KernelError> {
    let name = value.root_name();
    if env.get(name).is_none() {
        return Err(KernelError::UnknownConstant {
            name: name.to_string(),
        });
    }
    if !is_prim(env, value) {
        return Err(KernelError::KernelValueError {
            message: format!(
                "literal of type {name} requires {name} to be registered as a primitive declaration through a primitive bundle; this environment's {name} is not primitive"
            ),
            expr: Some(Expr::lit(value.clone())),
        });
    }
    Ok(Arc::new(Expr::const_(name, vec![])))
}

// ---------------------------------------------------------------------------
// Type & Sort Structure Queries (built on `infer` + `whnf`)
// ---------------------------------------------------------------------------

/// Infer the universe sort level of `ty` (verifying `infer(ty) ≡ Sort(u)`).
pub(crate) fn infer_sort_level(
    ty: &Expr,
    env: &Environment,
    local_context: &[LocalDecl],
) -> Result<UnivLevel, KernelError> {
    let mut scope = InferScope::new(local_context);
    let sort_ty = infer_arc(&Arc::new(ty.clone()), env, &mut scope)?;
    let sort_whnf = whnf_arc(sort_ty, env, scope.outer(), scope.inner())?;
    match &*sort_whnf {
        Expr::Sort(s) => Ok(s.level.clone()),
        _ => Err(KernelError::NotASort {
            expr: ty.clone(),
            inferred_type: (*sort_whnf).clone(),
        }),
    }
}

/// Open all leading `Expr::Pi` binders of `ty` (reducing each head in WHNF) with
/// collision-free fresh free variables (`#pi.<var>.<uuid>`), returning `(binders, body)`.
pub(crate) fn open_pi_telescope(
    ty: &Expr,
    env: &Environment,
) -> Result<(Vec<(String, Expr)>, Expr), KernelError> {
    let mut binders = Vec::new();
    let mut cur = Arc::new(ty.clone());
    loop {
        let reduced = whnf_arc(cur, env, &[], &[])?;
        match &*reduced {
            Expr::Pi(pi) => {
                let fvar_name = format!("#pi.{}.{}", pi.var, uuid::Uuid::new_v4());
                let fvar = Expr::fvar(fvar_name.clone());
                binders.push((fvar_name, (*pi.t).clone()));
                cur = Arc::new(instantiate_bvar(&pi.body, &fvar));
            }
            _ => {
                let body = Arc::try_unwrap(reduced).unwrap_or_else(|a| (*a).clone());
                return Ok((binders, body));
            }
        }
    }
}
