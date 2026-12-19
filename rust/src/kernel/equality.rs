//! Definitional equality for universe levels and expressions in the poussins kernel.
//!
//! Stage 1 (pure syntactic + WHNF + delta/iota equality):
//! - Universe level algebra (`is_def_eq_univ_level`): `max`, `imax`, `succ` normalization & semilattice laws.
//! - Expression definitional equality (`is_def_eq`):
//!   1. Fast pointer / structural equality check.
//!   2. Weak Head Normal Form (WHNF) reduction via `whnf_arc` (beta, zeta, delta, iota).
//!   3. Structural head & binder comparison (`Sort`, `Const`, `FVar`, `BVar`, `Lit`, `MVar`, `App`, `Lam`, `Pi`, `Let`).
//!
//! Stage 2 (proof irrelevance, eta-equivalence, Nat literals):
//! - Proof irrelevance and context-aware expression equality are implemented.
//! - Eta-equivalence is implemented for `Lam` vs non-`Lam`.
//! - Nat literals compare with `Nat.zero` / `Nat.succ` representations.
//!
//! Stage 3 TODOs (review items — optimization, stack safety, and design evaluation):
//! - [Universe `IMax` & branching] At the leaves of `is_def_eq_univ_level_with_splits`, all parameters
//!   are instantiated to `0` or `Succ(p)` (>= 1), so each `imax` right-hand side is determined;
//!   consider simplifying `normalize_univ_level` to return a single `NUnivLevel` when called from splits
//!   (while keeping standalone safety), and add a fast pre-split equality check to mitigate 2^N branching.
//! - [Pre-WHNF structural check] Evaluate whether `*t == *s` before `whnf_arc` causes redundant tree
//!   traversals on large terms that differ only at leaves; consider restricting the fast path to
//!   `Arc::ptr_eq(&t, &s)` (or leaf nodes) unless structural hashing/size metadata is cached on `Expr`.
//! - Deep recursion is guarded by an explicit per-thread depth limit.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::ast::expr::{Expr, Literal};
use crate::ast::ops::instantiate_bvar;
use crate::ast::univ_level::UnivLevel;
use crate::environment::environment::Environment;
use crate::kernel::inference::{InferScope, infer, is_prop};
use crate::kernel::reduction::whnf_arc;
use crate::state::goal::LocalDecl;

const MAX_EQ_DEPTH: usize = 512;

thread_local! {
    static EQ_DEPTH: Cell<usize> = const { Cell::new(0) };
}

struct EqDepthGuard;

impl EqDepthGuard {
    fn enter() -> Option<Self> {
        EQ_DEPTH.with(|depth| {
            let current = depth.get();
            if current >= MAX_EQ_DEPTH {
                None
            } else {
                depth.set(current + 1);
                Some(Self)
            }
        })
    }
}

impl Drop for EqDepthGuard {
    fn drop(&mut self) {
        EQ_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

// ---------------------------------------------------------------------------
// Universe Level Definitional Equality
// ---------------------------------------------------------------------------

/// Canonical normalized form of a universe level expression:
/// represents `max(k, p_1 + k_1, p_2 + k_2, ...)` where `k` is the base constant offset.
#[derive(Clone, Debug, PartialEq, Eq)]
struct NUnivLevel {
    const_offset: usize,
    /// Set of `(param_name, additive_offset)` representing `Param(p) + k_i`.
    params: BTreeSet<(String, usize)>,
}

impl NUnivLevel {
    fn zero() -> Self {
        Self {
            const_offset: 0,
            params: BTreeSet::new(),
        }
    }

    fn param(name: String) -> Self {
        let mut params = BTreeSet::new();
        params.insert((name, 0));
        Self {
            const_offset: 0,
            params,
        }
    }

    fn add_offset(&self, k: usize) -> Self {
        let params = self
            .params
            .iter()
            .map(|(name, off)| (name.clone(), off + k))
            .collect();
        Self {
            const_offset: self.const_offset + k,
            params,
        }
    }

    fn max_with(&self, other: &Self) -> Self {
        let const_offset = self.const_offset.max(other.const_offset);
        let mut params = BTreeSet::new();
        let mut all_names = BTreeSet::new();
        for (name, _) in &self.params {
            all_names.insert(name.clone());
        }
        for (name, _) in &other.params {
            all_names.insert(name.clone());
        }
        for name in all_names {
            let max_off_self = self
                .params
                .iter()
                .filter(|(n, _)| n == &name)
                .map(|(_, off)| *off)
                .max();
            let max_off_other = other
                .params
                .iter()
                .filter(|(n, _)| n == &name)
                .map(|(_, off)| *off)
                .max();
            let best = match (max_off_self, max_off_other) {
                (Some(a), Some(b)) => a.max(b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => unreachable!(),
            };
            params.insert((name, best));
        }
        Self {
            const_offset,
            params,
        }
    }

    fn is_definitely_zero(&self) -> bool {
        self.const_offset == 0 && self.params.is_empty()
    }

    fn is_definitely_nonzero(&self) -> bool {
        self.const_offset >= 1
    }
}

/// Normalize a `UnivLevel` into a list of `NUnivLevel` forms.
fn normalize_univ_level(level: &UnivLevel) -> Vec<NUnivLevel> {
    match level {
        UnivLevel::Zero(_) => vec![NUnivLevel::zero()],
        UnivLevel::Param(p) => vec![NUnivLevel::param(p.name.clone())],
        UnivLevel::Succ(s) => normalize_univ_level(&s.pred)
            .into_iter()
            .map(|nl| nl.add_offset(1))
            .collect(),
        UnivLevel::Max(m) => {
            let lefts = normalize_univ_level(&m.left);
            let rights = normalize_univ_level(&m.right);
            let mut res = Vec::with_capacity(lefts.len() * rights.len());
            for l in &lefts {
                for r in &rights {
                    res.push(l.max_with(r));
                }
            }
            res
        }
        UnivLevel::IMax(im) => {
            let rights = normalize_univ_level(&im.right);
            if rights.iter().all(NUnivLevel::is_definitely_zero) {
                return vec![NUnivLevel::zero()];
            }
            let lefts = normalize_univ_level(&im.left);
            let mut res = Vec::with_capacity(lefts.len() * rights.len() + 1);
            // If `right` is not guaranteed >= 1, include the `right == 0 => 0` branch.
            if !rights.iter().all(NUnivLevel::is_definitely_nonzero) {
                res.push(NUnivLevel::zero());
            }
            for l in &lefts {
                for r in &rights {
                    res.push(l.max_with(r));
                }
            }
            res
        }
    }
}

fn normalize_univ_level_single(level: &UnivLevel) -> Option<NUnivLevel> {
    match level {
        UnivLevel::Zero(_) => Some(NUnivLevel::zero()),
        UnivLevel::Param(p) => Some(NUnivLevel::param(p.name.clone())),
        UnivLevel::Succ(s) => normalize_univ_level_single(&s.pred).map(|nl| nl.add_offset(1)),
        UnivLevel::Max(m) => {
            let left = normalize_univ_level_single(&m.left)?;
            let right = normalize_univ_level_single(&m.right)?;
            Some(left.max_with(&right))
        }
        UnivLevel::IMax(im) => {
            let right = normalize_univ_level_single(&im.right)?;
            if right.is_definitely_zero() {
                return Some(NUnivLevel::zero());
            }
            if right.is_definitely_nonzero() {
                let left = normalize_univ_level_single(&im.left)?;
                return Some(left.max_with(&right));
            }
            None
        }
    }
}

/// Check whether two universe levels are definitionally equal.
///
/// Decides equality modulo:
/// - Associativity, commutativity, and idempotence of `max` (`max(u, u) == u`, `max(u, v) == max(v, u)`)
/// - `Zero` identity (`max(0, u) == u`)
/// - `Succ` distribution (`succ(max(u, v)) == max(succ(u), succ(v))`)
/// - `IMax` zero/succ reduction (`imax(u, 0) == 0`, `imax(u, succ(v)) == max(u, succ(v))`)
pub fn is_def_eq_univ_level(l1: &UnivLevel, l2: &UnivLevel) -> bool {
    if l1 == l2 {
        return true;
    }
    let mut param_names = BTreeSet::new();
    collect_univ_level_params(l1, &mut param_names);
    collect_univ_level_params(l2, &mut param_names);
    let params: Vec<String> = param_names.into_iter().collect();
    is_def_eq_univ_level_with_splits(l1, l2, &params, 0)
}

fn collect_univ_level_params(level: &UnivLevel, acc: &mut BTreeSet<String>) {
    match level {
        UnivLevel::Zero(_) => {}
        UnivLevel::Param(p) => {
            acc.insert(p.name.clone());
        }
        UnivLevel::Succ(s) => collect_univ_level_params(&s.pred, acc),
        UnivLevel::Max(m) => {
            collect_univ_level_params(&m.left, acc);
            collect_univ_level_params(&m.right, acc);
        }
        UnivLevel::IMax(im) => {
            collect_univ_level_params(&im.left, acc);
            collect_univ_level_params(&im.right, acc);
        }
    }
}

/// Exact decision procedure for universe level equality via `0` vs `Succ(p)` case-splitting
/// on free universe parameters.
fn is_def_eq_univ_level_with_splits(
    l1: &UnivLevel,
    l2: &UnivLevel,
    params: &[String],
    idx: usize,
) -> bool {
    if l1 == l2 {
        return true;
    }
    if let (Some(n1), Some(n2)) = (
        normalize_univ_level_single(l1),
        normalize_univ_level_single(l2),
    ) {
        return n1 == n2;
    }
    if idx == params.len() {
        return normalize_univ_level(l1) == normalize_univ_level(l2);
    }
    let param = &params[idx];

    // Branch 1: `param = 0`
    let l1_zero = subst_univ_level_param(l1, param, &UnivLevel::zero());
    let l2_zero = subst_univ_level_param(l2, param, &UnivLevel::zero());
    if !is_def_eq_univ_level_with_splits(&l1_zero, &l2_zero, params, idx + 1) {
        return false;
    }

    // Branch 2: `param = Succ(param)` (represents any level >= 1)
    let succ_param = UnivLevel::succ(Arc::new(UnivLevel::param(param.clone())));
    let l1_succ = subst_univ_level_param(l1, param, &succ_param);
    let l2_succ = subst_univ_level_param(l2, param, &succ_param);
    is_def_eq_univ_level_with_splits(&l1_succ, &l2_succ, params, idx + 1)
}

fn subst_univ_level_param(level: &UnivLevel, target: &str, replacement: &UnivLevel) -> UnivLevel {
    match level {
        UnivLevel::Zero(_) => level.clone(),
        UnivLevel::Param(p) if p.name == target => replacement.clone(),
        UnivLevel::Param(_) => level.clone(),
        UnivLevel::Succ(s) => UnivLevel::succ(Arc::new(subst_univ_level_param(
            &s.pred,
            target,
            replacement,
        ))),
        UnivLevel::Max(m) => UnivLevel::max(
            Arc::new(subst_univ_level_param(&m.left, target, replacement)),
            Arc::new(subst_univ_level_param(&m.right, target, replacement)),
        ),
        UnivLevel::IMax(im) => UnivLevel::imax(
            Arc::new(subst_univ_level_param(&im.left, target, replacement)),
            Arc::new(subst_univ_level_param(&im.right, target, replacement)),
        ),
    }
}

// ---------------------------------------------------------------------------
// Expression Definitional Equality (Stage 1: WHNF + Structural + Binder)
// ---------------------------------------------------------------------------

/// Create a fresh free variable for opening binders during equality checks.
///
/// The `#` namespace is reserved for kernel-internal names; the UUID suffix
/// makes the name unpredictable, so a caller-supplied `FVar` cannot collide
/// with (and be captured by) a binder opened here.
#[inline]
fn fresh_eq_fvar() -> Expr {
    Expr::fvar(format!("#eq.{}", uuid::Uuid::new_v4()))
}

/// Check whether two expressions `t` and `s` are definitionally equal under `env`.
pub fn is_def_eq(t: &Expr, s: &Expr, env: &Environment, local_context: &[LocalDecl]) -> bool {
    is_def_eq_arc(Arc::new(t.clone()), Arc::new(s.clone()), env, local_context)
}

/// Core definitional equality check operating on shared `Arc<Expr>` nodes.
pub(crate) fn is_def_eq_arc(
    t: Arc<Expr>,
    s: Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    is_def_eq_arc_ref(&t, &s, env, local_context)
}

fn is_def_eq_arc_ref(
    t: &Arc<Expr>,
    s: &Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    let _guard = match EqDepthGuard::enter() {
        Some(guard) => guard,
        None => return false,
    };

    // 1. Fast pointer / structural equality check before any reduction.
    if Arc::ptr_eq(t, s) {
        return true;
    }
    if are_structurally_equal_atoms(t.as_ref(), s.as_ref()) {
        return true;
    }

    if same_const_args_are_def_eq(t, s, env, local_context) {
        return true;
    }

    if is_prop_irrelevant(t, s, env, local_context) {
        return true;
    }

    // 2. Reduce both sides to Weak Head Normal Form (WHNF).
    let t_whnf = match whnf_arc(Arc::clone(t), env, local_context, &[]) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let s_whnf = match whnf_arc(Arc::clone(s), env, local_context, &[]) {
        Ok(v) => v,
        Err(_) => return false,
    };

    // Re-check pointer / structural equality after WHNF reduction.
    if Arc::ptr_eq(&t_whnf, &s_whnf) || *t_whnf == *s_whnf {
        return true;
    }

    // 3. Structural comparison on WHNF heads.
    if is_def_eq_whnf(&t_whnf, &s_whnf, env, local_context) {
        return true;
    }

    if is_eta_equivalent(&t_whnf, &s_whnf, env, local_context)
        || is_nat_literal_equivalent(&t_whnf, &s_whnf, env, local_context)
    {
        return true;
    }

    false
}

fn same_const_args_are_def_eq(
    t: &Arc<Expr>,
    s: &Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    fn unwind(expr: &Arc<Expr>) -> (Option<String>, Vec<Arc<Expr>>, Option<Vec<UnivLevel>>) {
        let mut args = Vec::new();
        let mut head = expr;
        while let Expr::App(app) = &**head {
            args.push(Arc::clone(&app.arg));
            head = &app.f;
        }
        match &**head {
            Expr::Const(c) => (Some(c.name.clone()), args, Some(c.levels.clone())),
            _ => (None, args, None),
        }
    }

    let (Some(t_name), mut t_args, Some(t_levels)) = unwind(t) else {
        return false;
    };
    let (Some(s_name), mut s_args, Some(s_levels)) = unwind(s) else {
        return false;
    };
    if t_name != s_name || t_levels != s_levels || t_args.len() != s_args.len() {
        return false;
    }
    t_args.reverse();
    s_args.reverse();
    t_args
        .iter()
        .zip(s_args.iter())
        .all(|(ta, sa)| is_def_eq_arc_ref(ta, sa, env, local_context))
}

fn is_prop_irrelevant(
    t: &Arc<Expr>,
    s: &Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    if !is_prop(t, env, local_context) || !is_prop(s, env, local_context) {
        return false;
    }
    let Ok(t_ty) = infer(t, env, local_context) else {
        return false;
    };
    let Ok(s_ty) = infer(s, env, local_context) else {
        return false;
    };
    is_def_eq_arc_ref(&Arc::new(t_ty), &Arc::new(s_ty), env, local_context)
}

fn is_eta_equivalent(
    t: &Arc<Expr>,
    s: &Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    let (lam, other) = match (&**t, &**s) {
        (Expr::Lam(lam), _) if !matches!(&**s, Expr::Lam(_)) => (lam, s),
        (_, Expr::Lam(lam)) if !matches!(&**t, Expr::Lam(_)) => (lam, t),
        _ => return false,
    };

    let mut scope = InferScope::new(local_context);
    let Ok(other_ty) = crate::kernel::inference::infer_arc(other, env, &mut scope) else {
        return false;
    };
    let Ok(other_ty) = whnf_arc(other_ty, env, local_context, &[]) else {
        return false;
    };
    let Expr::Pi(pi) = &*other_ty else {
        return false;
    };

    let fvar_name = format!("#eq.eta.{}", uuid::Uuid::new_v4());
    let fvar = Expr::fvar(fvar_name.clone());
    let lam_body = Arc::new(instantiate_bvar(&lam.body, &fvar));
    let app_body = Arc::new(Expr::app(other.clone(), Arc::new(fvar)));
    let mut eta_context = local_context.to_vec();
    eta_context.push(LocalDecl::hypothesis(fvar_name, (*pi.t).clone()));
    is_def_eq_arc_ref(&lam_body, &app_body, env, &eta_context)
}

/// Check a `Nat` literal against a constructor-headed term by peeling one
/// `Nat.succ` at a time and recursing on the argument with full definitional
/// equality, so `Lit(2)` matches `Nat.succ (Lit(1))` and arguments that only
/// reduce to a constructor form after delta/beta/let unfolding. Peeling
/// instead of building the unary constructor chain keeps the work bounded by
/// the size of the other term, even for huge literals. Assumes `Nat.zero` /
/// `Nat.succ` are the canonical `Nat` constructors, as elsewhere in the
/// kernel (literal inference, `Nat.rec` iota reduction).
fn is_nat_literal_equivalent(
    t: &Arc<Expr>,
    s: &Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    fn is_nat_ctor(expr: &Expr, name: &str) -> bool {
        matches!(expr, Expr::Const(c) if c.name == name && c.levels.is_empty())
    }

    let (n, expr) = match (&**t, &**s) {
        (Expr::Lit(lit), expr) | (expr, Expr::Lit(lit)) => match &lit.lit {
            Literal::Nat(n) => (*n, expr),
            Literal::String(_) => return false,
        },
        _ => return false,
    };

    if n == 0 {
        return is_nat_ctor(expr, "Nat.zero");
    }
    match expr {
        Expr::App(app) if is_nat_ctor(&app.f, "Nat.succ") => is_def_eq_arc_ref(
            &app.arg,
            &Arc::new(Expr::lit(Literal::Nat(n - 1))),
            env,
            local_context,
        ),
        _ => false,
    }
}

/// Compare two expressions that are already in Weak Head Normal Form.
fn is_def_eq_whnf(t: &Expr, s: &Expr, env: &Environment, local_context: &[LocalDecl]) -> bool {
    match (t, s) {
        (Expr::Sort(s1), Expr::Sort(s2)) => is_def_eq_univ_level(&s1.level, &s2.level),
        (Expr::FVar(v1), Expr::FVar(v2)) => v1.name == v2.name,
        (Expr::BVar(b1), Expr::BVar(b2)) => b1.idx == b2.idx,
        (Expr::MVar(m1), Expr::MVar(m2)) => m1.id == m2.id,
        (Expr::Const(c1), Expr::Const(c2)) => {
            c1.name == c2.name
                && c1.levels.len() == c2.levels.len()
                && c1
                    .levels
                    .iter()
                    .zip(c2.levels.iter())
                    .all(|(l1, l2)| is_def_eq_univ_level(l1, l2))
        }
        (Expr::Lit(l1), Expr::Lit(l2)) => is_def_eq_literal(&l1.lit, &l2.lit),
        (Expr::App(a1), Expr::App(a2)) => {
            is_def_eq_arc_ref(&a1.f, &a2.f, env, local_context)
                && is_def_eq_arc_ref(&a1.arg, &a2.arg, env, local_context)
        }
        (Expr::Lam(l1), Expr::Lam(l2)) => {
            if !is_def_eq_arc_ref(&l1.t, &l2.t, env, local_context) {
                return false;
            }
            let fvar = fresh_eq_fvar();
            let fvar_name = match &fvar {
                Expr::FVar(v) => v.name.clone(),
                _ => unreachable!(),
            };
            let body1 = Arc::new(instantiate_bvar(&l1.body, &fvar));
            let body2 = Arc::new(instantiate_bvar(&l2.body, &fvar));
            let mut binder_context = local_context.to_vec();
            binder_context.push(LocalDecl::hypothesis(fvar_name, (*l1.t).clone()));
            is_def_eq_arc_ref(&body1, &body2, env, &binder_context)
        }
        (Expr::Pi(p1), Expr::Pi(p2)) => {
            if !is_def_eq_arc_ref(&p1.t, &p2.t, env, local_context) {
                return false;
            }
            let fvar = fresh_eq_fvar();
            let fvar_name = match &fvar {
                Expr::FVar(v) => v.name.clone(),
                _ => unreachable!(),
            };
            let body1 = Arc::new(instantiate_bvar(&p1.body, &fvar));
            let body2 = Arc::new(instantiate_bvar(&p2.body, &fvar));
            let mut binder_context = local_context.to_vec();
            binder_context.push(LocalDecl::hypothesis(fvar_name, (*p1.t).clone()));
            is_def_eq_arc_ref(&body1, &body2, env, &binder_context)
        }
        // `whnf_arc` always zeta-reduces `Expr::Let`, so this arm is defensive only.
        (Expr::Let(l1), Expr::Let(l2)) => {
            if !is_def_eq_arc_ref(&l1.t, &l2.t, env, local_context)
                || !is_def_eq_arc_ref(&l1.value, &l2.value, env, local_context)
            {
                return false;
            }
            let fvar = fresh_eq_fvar();
            let fvar_name = match &fvar {
                Expr::FVar(v) => v.name.clone(),
                _ => unreachable!(),
            };
            let body1 = Arc::new(instantiate_bvar(&l1.body, &fvar));
            let body2 = Arc::new(instantiate_bvar(&l2.body, &fvar));
            let mut let_context = local_context.to_vec();
            let_context.push(LocalDecl::let_binding(
                fvar_name,
                (*l1.t).clone(),
                (*l1.value).clone(),
            ));
            is_def_eq_arc_ref(&body1, &body2, env, &let_context)
        }
        _ => false,
    }
}

fn are_structurally_equal_atoms(t: &Expr, s: &Expr) -> bool {
    match (t, s) {
        (Expr::Sort(_), Expr::Sort(_))
        | (Expr::FVar(_), Expr::FVar(_))
        | (Expr::BVar(_), Expr::BVar(_))
        | (Expr::MVar(_), Expr::MVar(_))
        | (Expr::Const(_), Expr::Const(_))
        | (Expr::Lit(_), Expr::Lit(_)) => t == s,
        _ => false,
    }
}

fn is_def_eq_literal(l1: &Literal, l2: &Literal) -> bool {
    match (l1, l2) {
        (Literal::Nat(a), Literal::Nat(b)) => a == b,
        (Literal::String(a), Literal::String(b)) => a == b,
        _ => false,
    }
}

/// Check whether universe level `l1` is less than or equal to `l2` (`l1 <= l2`)
/// under all assignments to universe level parameters.
///
/// Uses the semilattice identity `l1 <= l2  <==>  max(l1, l2) == l2`.
pub(crate) fn is_leq_univ_level(l1: &UnivLevel, l2: &UnivLevel) -> bool {
    if l1 == l2 || matches!(l1, UnivLevel::Zero(_)) {
        return true;
    }
    let max_level = UnivLevel::max(Arc::new(l1.clone()), Arc::new(l2.clone()));
    is_def_eq_univ_level(&max_level, l2)
}

/// Check whether universe level `l` is definitionally equal to `0` (`Prop`).
pub(crate) fn is_zero_univ_level(l: &UnivLevel) -> bool {
    is_def_eq_univ_level(l, &UnivLevel::zero())
}
