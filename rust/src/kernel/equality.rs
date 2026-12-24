//! Definitional equality for universe levels and expressions in the poussins kernel.
//!
//! Universe level equality (`is_def_eq_univ_level`) compares `max`/`succ`
//! normal forms. Expression equality (`is_def_eq`) combines a fast
//! pointer/structural check, WHNF reduction (beta, zeta, delta, iota),
//! structural head and binder comparison, proof irrelevance,
//! eta-equivalence for `Lam` vs non-`Lam`, and Nat/Int/String primitive
//! values compared against their constructor representations when the
//! root declaration is primitive.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::ast::expr::{Expr, Literal};
use crate::ast::ops::{instantiate_bvar, subst_univ_params};
use crate::ast::univ_level::UnivLevel;
use crate::environment::environment::Environment;
use crate::error::KernelError;
use crate::kernel::inference::{InferScope, infer, is_prop};
use crate::kernel::primitive::prim::{is_prim, is_prim_decl};
use crate::kernel::reduction::whnf_arc;
use crate::state::goal::LocalDecl;

const MAX_EQ_DEPTH: usize = 512;

thread_local! {
    static EQ_DEPTH: Cell<usize> = const { Cell::new(0) };
}

struct EqDepthGuard {
    /// Whether this is the outermost equality call on this thread.
    outermost: bool,
}

impl EqDepthGuard {
    fn enter() -> Option<Self> {
        EQ_DEPTH.with(|depth| {
            let current = depth.get();
            if current >= MAX_EQ_DEPTH {
                None
            } else {
                depth.set(current + 1);
                Some(Self {
                    outermost: current == 0,
                })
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
}

/// Normalize a `UnivLevel` into its canonical `NUnivLevel` form.
///
/// Universe parameters range over levels `>= 1` and there is no `imax`, so
/// every level has a single normal form and equality is decided by comparing
/// normal forms -- no case-splitting on parameters.
fn normalize_univ_level(level: &UnivLevel) -> NUnivLevel {
    match level {
        UnivLevel::Zero(_) => NUnivLevel::zero(),
        UnivLevel::Param(p) => NUnivLevel::param(p.name.clone()),
        UnivLevel::Succ(s) => normalize_univ_level(&s.pred).add_offset(1),
        UnivLevel::Max(m) => {
            normalize_univ_level(&m.left).max_with(&normalize_univ_level(&m.right))
        }
    }
}

/// Check whether two universe levels are definitionally equal.
///
/// Decides equality modulo associativity, commutativity, and idempotence of
/// `max`, the `Zero` identity, and `Succ` distribution over `max`, by
/// comparing canonical normal forms.
pub fn is_def_eq_univ_level(l1: &UnivLevel, l2: &UnivLevel) -> bool {
    l1 == l2 || normalize_univ_level(l1) == normalize_univ_level(l2)
}

// ---------------------------------------------------------------------------
// Expression Definitional Equality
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
    let guard = match EqDepthGuard::enter() {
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

    // Re-check pointer / structural equality after WHNF reduction. The full
    // structural traversal runs only at the outermost call: repeating it at
    // every recursion level makes large terms that differ only at a leaf
    // quadratic, while dropping it entirely makes identical large terms fall
    // through to per-node structural comparison. Recursive calls keep the
    // atom-node check; shared subterms are caught by `Arc::ptr_eq`.
    if Arc::ptr_eq(&t_whnf, &s_whnf)
        || are_structurally_equal_atoms(&t_whnf, &s_whnf)
        || (guard.outermost && *t_whnf == *s_whnf)
    {
        return true;
    }

    // 3. Structural comparison on WHNF heads.
    if is_def_eq_whnf(&t_whnf, &s_whnf, env, local_context) {
        return true;
    }

    if is_eta_equivalent(&t_whnf, &s_whnf, env, local_context)
        || is_nat_literal_equivalent(&t_whnf, &s_whnf, env, local_context)
        || is_int_literal_equivalent(&t_whnf, &s_whnf, env, local_context)
        || is_string_literal_equivalent(&t_whnf, &s_whnf, env, local_context)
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

/// Check a `Nat` literal against a constructor-headed term by
/// peeling one `Nat.succ` at a time and recursing on the argument with
/// full definitional equality, so the literal `2` matches
/// `Nat.succ` applied to the literal `1`, and arguments that
/// only reduce to a constructor form after delta/beta/let unfolding.
/// Peeling instead of building the unary constructor chain keeps the
/// work bounded by the size of the other term, even for huge values.
/// Fires only when `Nat` is primitive in this environment, which is
/// what binds `Nat.zero` / `Nat.succ` to the bundle constructors.
fn is_nat_literal_equivalent(
    t: &Arc<Expr>,
    s: &Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    fn is_nat_ctor(expr: &Expr, name: &str) -> bool {
        matches!(expr, Expr::Const(c) if c.name == name && c.levels.is_empty())
    }

    if !is_prim_decl(env, "Nat") {
        return false;
    }
    let (n, expr) = match (&**t, &**s) {
        (Expr::Lit(lit), expr) | (expr, Expr::Lit(lit)) => match &lit.lit {
            Literal::Nat(n) => (*n, expr),
            Literal::Int(_) | Literal::String(_) => return false,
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

/// Check an `Int` literal against its constructor form:
/// `Int.ofNat n` for a non-negative value and `Int.negSucc n`
/// (meaning `-(n + 1)`) for a negative value, with the magnitude
/// definitionally equal to the corresponding `Nat` literal. Fires
/// only when `Int` is primitive in this environment, which is what
/// binds the constructors to the bundle declarations.
fn is_int_literal_equivalent(
    t: &Arc<Expr>,
    s: &Arc<Expr>,
    env: &Environment,
    local_context: &[LocalDecl],
) -> bool {
    if !is_prim_decl(env, "Int") {
        return false;
    }
    let (value, expr) = match (&**t, &**s) {
        (Expr::Lit(lit), expr) | (expr, Expr::Lit(lit)) => match &lit.lit {
            Literal::Int(value) => (*value, expr),
            Literal::Nat(_) | Literal::String(_) => return false,
        },
        _ => return false,
    };
    let (ctor_name, magnitude) = if value >= 0 {
        ("Int.ofNat", value as u64)
    } else {
        ("Int.negSucc", (-(value + 1)) as u64)
    };
    match expr {
        Expr::App(app) if matches!(&*app.f, Expr::Const(c) if c.name == ctor_name && c.levels.is_empty()) => {
            is_def_eq_arc_ref(
                &app.arg,
                &Arc::new(Expr::lit(Literal::Nat(magnitude))),
                env,
                local_context,
            )
        }
        _ => false,
    }
}

/// Check a `String` literal against `List UnicodeCodePoint`
/// constructor form, peeling one `List.cons` at a time. The head must
/// reduce to `UnicodeCodePoint.mk <code> <proof>` with `<code>`
/// definitionally equal to the primitive code point; the proof
/// component is a `Prop` and is not compared. The loop is bounded by
/// the string length, so a term that unfolds to `List.cons` forever
/// cannot make this diverge. Fires only when `String` is primitive in
/// this environment; the primitive bundle then also supplies the
/// accompanying `List` / `UnicodeCodePoint` declarations.
fn is_string_literal_equivalent(
    t: &Arc<Expr>,
    s: &Arc<Expr>,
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

    if !is_prim_decl(env, "String") {
        return false;
    }
    let (code_points, expr) = match (&**t, &**s) {
        (Expr::Lit(lit), expr) | (expr, Expr::Lit(lit)) => match &lit.lit {
            Literal::String(code_points) => (code_points, expr),
            Literal::Nat(_) | Literal::Int(_) => return false,
        },
        _ => return false,
    };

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
        let code_lit = Arc::new(Expr::lit(Literal::Nat(u64::from(remaining[0]))));
        if !is_def_eq_arc_ref(&mk_args[0], &code_lit, env, local_context) {
            return false;
        }
        remaining = &remaining[1..];
        current = Arc::clone(&args[2]);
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
        (Expr::Lit(l1), Expr::Lit(l2)) => is_def_eq_literal(env, &l1.lit, &l2.lit),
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

fn is_def_eq_literal(env: &Environment, l1: &Literal, l2: &Literal) -> bool {
    if !is_prim(env, l1) {
        return false;
    }
    match (l1, l2) {
        (Literal::Nat(a), Literal::Nat(b)) => a == b,
        (Literal::Int(a), Literal::Int(b)) => a == b,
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
/// The single zero-level check for the kernel: whether `l` is
/// definitionally `0` (`Prop`), decided by normal-form comparison.
/// There is deliberately no syntactic variant on `UnivLevel`, so callers
/// cannot diverge on levels such as `max(0, 0)`.
pub(crate) fn is_zero_univ_level(l: &UnivLevel) -> bool {
    is_def_eq_univ_level(l, &UnivLevel::zero())
}

/// Instantiate universe parameters in `expr`, enforcing the semantic rules:
/// arity must match and parameters range over levels >= 1, so no argument may
/// be definitionally `0` (`Prop`). The substitution itself is structural
/// (`ast::ops::subst_univ_params`); the decision of whether it is allowed
/// belongs to the kernel.
pub(crate) fn instantiate_univ_level(
    expr: &Expr,
    params: &[String],
    args: &[UnivLevel],
) -> Result<Expr, KernelError> {
    if params.len() != args.len() {
        return Err(KernelError::InvalidValue {
            message: format!(
                "params length ({}) must match args length ({})",
                params.len(),
                args.len()
            ),
            expr: None,
        });
    }
    for (param, arg) in params.iter().zip(args) {
        if is_zero_univ_level(arg) {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "universe parameter '{param}' cannot be instantiated with level {arg}: parameters range over levels >= 1"
                ),
                expr: None,
            });
        }
    }
    Ok(subst_univ_params(expr, params, args))
}
