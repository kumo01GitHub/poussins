//! Reduction engine for expressions in the poussins kernel.
//!
//! Implements Weak Head Normal Form (WHNF) evaluation, including beta,
//! zeta (let-expansion), delta (constant unfolding), and iota (recursor
//! computation) reduction rules.
//!
//! Traversal uses an explicit argument spine (`Vec<Arc<Expr>>`) to achieve:
//! - Stack safety for arbitrarily deep application chains.
//! - Batch beta/iota reduction without intermediate App node allocation.
//! - Copy-on-Write sharing and O(1) early returns via `loose_bvar_range`.
//!

use std::cell::Cell;
use std::sync::Arc;

use crate::ast::expr::{EConst, ELam, ELet, Expr, Literal};
use crate::ast::ops::instantiate_bvar;
use crate::environment::declaration::Declaration;
use crate::environment::environment::Environment;
use crate::error::KernelError;
use crate::kernel::equality::instantiate_univ_level;
use crate::kernel::primitive::int::int_literal_constructor;
use crate::kernel::primitive::prim::{dispatch, is_prim, is_prim_decl};
use crate::kernel::primitive::string::string_literal_constructor;
use crate::state::goal::LocalDecl;

const MAX_WHNF_DEPTH: usize = 512;

thread_local! {
    static WHNF_DEPTH: Cell<usize> = const { Cell::new(0) };
}

struct WhnfDepthGuard;

impl WhnfDepthGuard {
    fn enter() -> Option<Self> {
        WHNF_DEPTH.with(|depth| {
            let current = depth.get();
            if current >= MAX_WHNF_DEPTH {
                None
            } else {
                depth.set(current + 1);
                Some(Self)
            }
        })
    }
}

impl Drop for WhnfDepthGuard {
    fn drop(&mut self) {
        WHNF_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

// ---------------------------------------------------------------------------
// 1-step reduction rules
// ---------------------------------------------------------------------------

/// 1-step beta reduction: `(λx. body) arg` ==> `instantiate_bvar(body, arg)`.
///
/// Takes the concrete `&ELam` struct directly (type-safe, no enum matching overhead)
/// and delegates to `instantiate_bvar`, taking advantage of `loose_bvar_range` for O(1)
/// early returns and Copy-on-Write structural sharing.
#[inline]
pub(crate) fn beta(lam: &ELam, arg: &Expr) -> Expr {
    instantiate_bvar(&lam.body, arg)
}

/// 1-step zeta reduction (let-expansion): `let x : t = value in body` ==> `instantiate_bvar(body, value)`.
///
/// Takes the concrete `&ELet` struct directly (matching `beta`'s type-safe signature)
/// and delegates to `instantiate_bvar`.
#[inline]
pub(crate) fn zeta(let_expr: &ELet) -> Expr {
    instantiate_bvar(&let_expr.body, &let_expr.value)
}

/// 1-step delta reduction: unfold a transparent `DefinitionDecl` with level instantiation.
pub(crate) fn delta(env: &Environment, c: &EConst) -> Option<Expr> {
    let Declaration::Definition(def) = env.get(&c.name)? else {
        return None;
    };
    if def.is_opaque || def.level_params.len() != c.levels.len() {
        return None;
    }
    instantiate_univ_level(&def.value, &def.level_params, &c.levels).ok()
}

/// 1-step iota reduction: recursor computation rule on a constructor major premise.
///
/// Expected argument layout in `spine` (where `spine.last()` is argument 0):
/// `[params (num_params), motives (num_motives), minors (num_minors), indices (num_indices), major, extra...]`
///
/// When `major` reduces in WHNF to `ctor params_ctor fields...` matching a `RecursorRule`,
/// consumes `num_params + num_motives + num_minors + num_indices + 1` arguments from `spine`
/// and returns `rhs[levels] params... motives... minors... fields...`.
pub(crate) fn iota(
    env: &Environment,
    rec_const: &EConst,
    spine: &mut Vec<Arc<Expr>>,
    outer: &[LocalDecl],
    inner: &[LocalDecl],
) -> Result<Option<Expr>, KernelError> {
    let Some(decl) = env.get(&rec_const.name) else {
        return Ok(None);
    };
    let Declaration::Recursor(rec) = decl else {
        return Ok(None);
    };
    if rec.level_params.len() != rec_const.levels.len() {
        return Ok(None);
    }

    let major_idx = rec.num_params + rec.num_motives + rec.num_minors + rec.num_indices;
    if spine.len() <= major_idx {
        return Ok(None);
    }

    // Access major premise at logical index `major_idx` without draining `spine` yet.
    let major_pos = spine.len() - 1 - major_idx;
    let major_whnf = whnf_arc(Arc::clone(&spine[major_pos]), env, outer, inner)?;
    let major_whnf = if let Expr::Lit(lit) = &*major_whnf
        && is_prim(env, &lit.lit)
    {
        match &lit.lit {
            Literal::Nat(0) => Arc::new(Expr::const_("Nat.zero", vec![])),
            Literal::Nat(n) => Arc::new(Expr::app(
                Arc::new(Expr::const_("Nat.succ", vec![])),
                Arc::new(Expr::lit(Literal::Nat(n - 1))),
            )),
            Literal::Int(value) => int_literal_constructor(*value),
            Literal::String(code_points) => string_literal_constructor(code_points),
        }
    } else {
        major_whnf
    };

    // Unwind constructor head and its arguments iteratively.
    let mut ctor_args: Vec<Arc<Expr>> = Vec::new();
    let mut ctor_head = major_whnf;
    while let Expr::App(ref app) = *ctor_head {
        ctor_args.push(Arc::clone(&app.arg));
        ctor_head = Arc::clone(&app.f);
    }
    ctor_args.reverse();

    let Expr::Const(ref ctor_const) = *ctor_head else {
        return Ok(None);
    };
    let Some(ctor_decl_any) = env.get(&ctor_const.name) else {
        return Ok(None);
    };
    let Declaration::Constructor(ctor_decl) = ctor_decl_any else {
        return Ok(None);
    };
    if ctor_decl.level_params.len() != ctor_const.levels.len() {
        return Ok(None);
    }

    let rule = rec
        .rules
        .iter()
        .find(|r| r.constructor_name == ctor_const.name);
    let Some(rule) = rule else {
        return Ok(None);
    };

    // Constructor arguments consist of inductive parameters followed by constructor fields.
    if ctor_args.len() != rec.num_params + rule.num_fields {
        return Ok(None);
    }

    // Instantiate universe level parameters on the rule's right-hand side.
    let mut rhs = Arc::new(instantiate_univ_level(
        &rule.rhs,
        &rec.level_params,
        &rec_const.levels,
    )?);

    // Consume `params`, `motives`, `minors` (popping from `spine` yields them in forward order)
    // and apply them to `rhs`.
    let prefix_count = rec.num_params + rec.num_motives + rec.num_minors;
    for _ in 0..prefix_count {
        let arg = spine.pop().unwrap();
        rhs = Arc::new(Expr::app(rhs, arg));
    }

    // Discard `indices` and `major` from `spine`.
    spine.truncate(spine.len() - (rec.num_indices + 1));

    // Apply constructor fields (skipping the first `rec.num_params` inductive parameters).
    for field in ctor_args.into_iter().skip(rec.num_params) {
        rhs = Arc::new(Expr::app(rhs, field));
    }

    Ok(Some(Arc::try_unwrap(rhs).unwrap_or_else(|a| (*a).clone())))
}

// ---------------------------------------------------------------------------
// WHNF (Weak Head Normal Form) Engine
// ---------------------------------------------------------------------------

/// Checked context-aware WHNF that returns `KernelError` on depth-limit overflow.
pub(crate) fn whnf_arc(
    expr: Arc<Expr>,
    env: &Environment,
    outer: &[LocalDecl],
    inner: &[LocalDecl],
) -> Result<Arc<Expr>, KernelError> {
    let _guard = match WhnfDepthGuard::enter() {
        Some(guard) => guard,
        None => {
            return Err(KernelError::InvalidValue {
                message: format!("WHNF reduction exceeded maximum depth of {MAX_WHNF_DEPTH}"),
                expr: Some((*expr).clone()),
            });
        }
    };
    whnf_core(expr, env, outer, inner)
}

/// Core iterative WHNF evaluation loop.
fn whnf_core(
    mut curr: Arc<Expr>,
    env: &Environment,
    outer: &[LocalDecl],
    inner: &[LocalDecl],
) -> Result<Arc<Expr>, KernelError> {
    // The spine stores argument Arcs in reverse order:
    // For `(((f a1) a2) a3)`, unwinding pushes `a3`, then `a2`, then `a1`.
    // Thus `spine.pop()` yields `a1` first.
    let mut spine: Vec<Arc<Expr>> = Vec::new();
    let mut reduced_any = false;
    let orig = Arc::clone(&curr);

    loop {
        // 1. Flatten application spine into head `curr` and argument stack.
        while let Expr::App(ref app) = *curr {
            spine.push(Arc::clone(&app.arg));
            curr = Arc::clone(&app.f);
        }

        // 2. Dispatch on the head expression.
        match *curr {
            // --- Local let-binding expansion ---
            Expr::FVar(ref v) => {
                let binding = inner
                    .iter()
                    .rev()
                    .find(|binding| binding.name == v.name)
                    .or_else(|| outer.iter().rev().find(|binding| binding.name == v.name));
                if let Some(value) = binding.and_then(|binding| binding.value.as_ref()) {
                    curr = Arc::new(value.clone());
                    reduced_any = true;
                } else {
                    break;
                }
            }
            // --- Beta reduction: (λx. body) applied to an argument ---
            Expr::Lam(ref lam) if !spine.is_empty() => {
                let arg = spine.pop().unwrap();
                let next_term = beta(lam, &arg);
                curr = Arc::new(next_term);
                reduced_any = true;
            }
            // --- Zeta reduction: Let-binding expansion ---
            Expr::Let(ref let_expr) => {
                let next_term = zeta(let_expr);
                curr = Arc::new(next_term);
                reduced_any = true;
            }
            // --- Delta / Iota reduction: Constant unfolding or Recursor computation ---
            Expr::Const(ref c) => {
                // Primitive `Nat` constructors fold to literals when
                // their argument does: `Nat.zero` is literal zero and
                // `Nat.succ` of a literal is the next literal. Overflow
                // leaves the constructor form untouched.
                if c.levels.is_empty() && is_prim_decl(env, "Nat") {
                    if c.name == "Nat.zero" {
                        curr = Arc::new(Expr::lit(Literal::Nat(0)));
                        reduced_any = true;
                        continue;
                    }
                    if c.name == "Nat.succ" && !spine.is_empty() {
                        let arg_whnf =
                            whnf_arc(Arc::clone(spine.last().unwrap()), env, outer, inner)?;
                        if let Expr::Lit(lit) = &*arg_whnf
                            && let Literal::Nat(n) = lit.lit
                            && let Some(next) = n.checked_add(1)
                        {
                            spine.pop();
                            curr = Arc::new(Expr::lit(Literal::Nat(next)));
                            reduced_any = true;
                            continue;
                        }
                    }
                }
                // Primitive `Int` constructors fold to literals when
                // their magnitude does: `Int.ofNat n` is literal `n`
                // and `Int.negSucc n` is literal `-(n + 1)`. A
                // magnitude outside the `i64` payload leaves the
                // constructor form untouched.
                if c.levels.is_empty()
                    && is_prim_decl(env, "Int")
                    && is_prim_decl(env, "Nat")
                    && (c.name == "Int.ofNat" || c.name == "Int.negSucc")
                    && !spine.is_empty()
                {
                    let arg_whnf = whnf_arc(Arc::clone(spine.last().unwrap()), env, outer, inner)?;
                    if let Expr::Lit(lit) = &*arg_whnf
                        && let Literal::Nat(n) = lit.lit
                    {
                        let folded = if c.name == "Int.ofNat" {
                            i64::try_from(n).ok()
                        } else {
                            i64::try_from(n)
                                .ok()
                                .and_then(|n| n.checked_add(1))
                                .map(|n| -n)
                        };
                        if let Some(value) = folded {
                            spine.pop();
                            curr = Arc::new(Expr::lit(Literal::Int(value)));
                            reduced_any = true;
                            continue;
                        }
                    }
                }
                // Primitive acceleration: a closed primitive operation
                // computes directly instead of peeling constructors
                // through its definition. It fires only when the
                // declaration carries `is_prim`; see
                // `kernel::primitive::prim` for the full rule. Arguments
                // are reduced to WHNF in logical order and the leading
                // literal prefix is dispatched; extraction stops at the
                // first argument that does not reduce to a literal.
                // Each examined argument's WHNF form is written back
                // into its spine slot, so when acceleration does not
                // fire the fallback reduction reuses it instead of
                // recomputing the original argument.
                let accelerated = if c.levels.is_empty() && is_prim_decl(env, &c.name) {
                    let mut values: Vec<Literal> = Vec::new();
                    for slot in (0..spine.len()).rev() {
                        let arg_whnf = whnf_arc(Arc::clone(&spine[slot]), env, outer, inner)?;
                        if !Arc::ptr_eq(&spine[slot], &arg_whnf) {
                            spine[slot] = Arc::clone(&arg_whnf);
                            reduced_any = true;
                        }
                        let Expr::Lit(lit) = &*arg_whnf else {
                            break;
                        };
                        values.push(lit.lit.clone());
                    }
                    dispatch(&c.name, &values).map(|value| (values.len(), value))
                } else {
                    None
                };
                if let Some((consumed, value)) = accelerated {
                    for _ in 0..consumed {
                        spine.pop();
                    }
                    curr = value;
                    reduced_any = true;
                } else if let Some(unfolded) = delta(env, c) {
                    curr = Arc::new(unfolded);
                    reduced_any = true;
                } else if let Some(reduced) = iota(env, c, &mut spine, outer, inner)? {
                    curr = Arc::new(reduced);
                    reduced_any = true;
                } else {
                    break;
                }
            }
            // --- Head is irreducible in WHNF ---
            _ => break,
        }
    }

    // Fast return: if no reduction was performed, return the original Arc directly.
    // This ensures neutral application chains (e.g. `(f a b)`) require zero reconstruction.
    if !reduced_any {
        return Ok(orig);
    }

    // 3. Reconstruct remaining application spine from left to right.
    let mut result = curr;
    while let Some(arg) = spine.pop() {
        result = Arc::new(Expr::app(result, arg));
    }
    Ok(result)
}
