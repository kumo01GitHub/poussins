//! Crate-internal kernel validation and atomic declaration registration into [`Environment`].
//!
//! Only `register_*` entry points are exposed (`pub(crate)`). Every registration validates
//! all type-theoretic invariants on a cloned staging environment and commits atomically.

use std::collections::HashSet;
use std::sync::Arc;

use uuid::Uuid;

use crate::ast::expr::Expr;
use crate::ast::ops::{
    bind, collect_fvar_names, collect_mvar_ids, collect_univ_level_params, instantiate_bvar,
};
use crate::ast::univ_level::UnivLevel;
use crate::environment::declaration::{
    AxiomDecl, ConstructorDecl, Declaration, DefinitionDecl, InductiveDecl, RecursorDecl,
};
use crate::environment::environment::Environment;
use crate::error::KernelError;
use crate::kernel::equality::{is_def_eq, is_leq_univ_level, is_zero_univ_level};
use crate::kernel::inference::infer;
use crate::kernel::reduction::whnf;
use crate::kernel::type_checker::{check, check_is_type};

// ---------------------------------------------------------------------------
// 1. Common reusable validation primitives
// ---------------------------------------------------------------------------

/// Ensure `name` is non-empty and not already registered in `env`.
fn check_fresh_name(env: &Environment, name: &str) -> Result<(), KernelError> {
    if name.is_empty() {
        return Err(KernelError::InvalidValue {
            message: "Declaration name cannot be empty.".to_string(),
            expr: None,
        });
    }
    if env.has(name) {
        return Err(KernelError::InvalidValue {
            message: format!("Declaration '{name}' already exists in the environment."),
            expr: None,
        });
    }
    Ok(())
}

/// Ensure `expr` is closed (`loose_bvar_range() == 0`) and contains no metavariables.
fn check_closed_and_no_mvars(decl_name: &str, expr: &Expr) -> Result<(), KernelError> {
    let range = expr.loose_bvar_range();
    if range > 0 {
        return Err(KernelError::UnboundBVar {
            idx: range - 1,
            context_len: 0,
        });
    }
    let mvars = collect_mvar_ids(expr);
    if !mvars.is_empty() {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Declaration '{decl_name}' cannot contain unresolved metavariables: {:?}",
                mvars
            ),
            expr: Some(expr.clone()),
        });
    }
    Ok(())
}

/// Ensure `level_params` has no duplicates and every `UnivLevel::Param` occurring
/// in `exprs` is declared in `level_params`.
fn check_level_params<'a>(
    decl_name: &str,
    level_params: &[String],
    exprs: impl IntoIterator<Item = &'a Expr>,
) -> Result<(), KernelError> {
    let mut declared = HashSet::with_capacity(level_params.len());
    for param in level_params {
        if !declared.insert(param.as_str()) {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "Duplicate universe level parameter '{param}' in declaration '{decl_name}'."
                ),
                expr: None,
            });
        }
    }

    for expr in exprs {
        for used in collect_univ_level_params(expr) {
            if !declared.contains(used.as_str()) {
                return Err(KernelError::InvalidValue {
                    message: format!(
                        "Undeclared universe level parameter '{used}' in declaration '{decl_name}'."
                    ),
                    expr: Some(expr.clone()),
                });
            }
        }
    }
    Ok(())
}

/// Infer the type of `ty` under `(env, ctx)`, ensure it reduces in WHNF to `Sort(u)`,
/// and return the universe level `u`.
fn check_type_sort(
    ty: &Expr,
    env: &Environment,
    ctx: &[(String, Expr)],
) -> Result<UnivLevel, KernelError> {
    let inferred = infer(ty, env, ctx)?;
    let reduced = whnf(&inferred, env);
    match reduced {
        Expr::Sort(ref s) => Ok(s.level.clone()),
        other => Err(KernelError::NotASort {
            expr: ty.clone(),
            inferred_type: other,
        }),
    }
}

/// Generate a collision-free fresh free variable name for kernel binder opening.
#[inline]
fn fresh_kernel_fvar(prefix: &str) -> String {
    format!("#k.{prefix}.{}", Uuid::new_v4())
}

/// Open all leading `Pi` binders of `ty` into fresh `FVar`s, returning
/// `(opened_binders, body_in_whnf)`.
fn open_pi_telescope(ty: &Expr, env: &Environment) -> (Vec<(String, Expr)>, Expr) {
    let mut binders = Vec::new();
    let mut cur = whnf(ty, env);
    while let Expr::Pi(ref pi) = cur {
        let fvar_name = fresh_kernel_fvar(&pi.var);
        let fvar = Expr::fvar(fvar_name.clone());
        binders.push((fvar_name, (*pi.t).clone()));
        cur = whnf(&instantiate_bvar(&pi.body, &fvar), env);
    }
    (binders, cur)
}

/// Wrap `body` in dependent `Pi` binders from right to left, binding each `FVar(name)`
/// to the corresponding de Bruijn variable.
fn abstract_pi_telescope(binders: &[(String, Expr)], mut body: Expr) -> Expr {
    for (name, dom) in binders.iter().rev() {
        let bound_body = bind(&body, name);
        body = Expr::pi(name.clone(), Arc::new(dom.clone()), Arc::new(bound_body));
    }
    body
}

/// Decompose a left-nested application `f a1 a2 ... an` into `(head, args)`.
fn decompose_app(expr: &Expr) -> (&Expr, Vec<&Expr>) {
    let mut args = Vec::new();
    let mut cur = expr;
    while let Expr::App(app) = cur {
        args.push(app.arg.as_ref());
        cur = app.f.as_ref();
    }
    args.reverse();
    (cur, args)
}

/// Build left-nested application `head args[0] args[1] ...`.
fn build_app(mut head: Expr, args: impl IntoIterator<Item = Expr>) -> Expr {
    for arg in args {
        head = Expr::app(Arc::new(head), Arc::new(arg));
    }
    head
}

/// Check whether constant `target_name` occurs anywhere inside `expr`.
fn occurs_in(target_name: &str, expr: &Expr) -> bool {
    let mut stack = vec![expr];
    while let Some(cur) = stack.pop() {
        match cur {
            Expr::Const(c) if c.name == target_name => return true,
            Expr::App(app) => {
                stack.push(&app.arg);
                stack.push(&app.f);
            }
            Expr::Lam(lam) => {
                stack.push(&lam.body);
                stack.push(&lam.t);
            }
            Expr::Pi(pi) => {
                stack.push(&pi.body);
                stack.push(&pi.t);
            }
            Expr::Let(let_expr) => {
                stack.push(&let_expr.body);
                stack.push(&let_expr.value);
                stack.push(&let_expr.t);
            }
            Expr::Lit(lit) => {
                if let crate::ast::expr::Literal::Array(items) = &lit.lit {
                    for item in items.iter().rev() {
                        stack.push(item);
                    }
                }
            }
            _ => {}
        }
    }
    false
}

/// Apply a sequence of `FVar` replacements.
fn subst_fvars(expr: &Expr, subst: &[(String, Expr)]) -> Expr {
    let mut cur = expr.clone();
    for (name, replacement) in subst {
        let bound = bind(&cur, name);
        cur = instantiate_bvar(&bound, replacement);
    }
    cur
}

// ---------------------------------------------------------------------------
// 2. Axiom and Definition validation
// ---------------------------------------------------------------------------

fn check_axiom(env: &Environment, decl: &AxiomDecl) -> Result<(), KernelError> {
    check_fresh_name(env, &decl.name)?;
    check_closed_and_no_mvars(&decl.name, &decl.ty)?;
    check_level_params(&decl.name, &decl.level_params, [&decl.ty])?;
    check_is_type(&decl.ty, env, &[])
}

fn check_definition(env: &Environment, decl: &DefinitionDecl) -> Result<(), KernelError> {
    check_fresh_name(env, &decl.name)?;
    check_closed_and_no_mvars(&decl.name, &decl.ty)?;
    check_closed_and_no_mvars(&decl.name, &decl.value)?;
    check_level_params(&decl.name, &decl.level_params, [&decl.ty, &decl.value])?;
    check_is_type(&decl.ty, env, &[])?;
    check(&decl.value, &decl.ty, env, &[])
}

// ---------------------------------------------------------------------------
// 3. Inductive, Constructor, Strict Positivity, Large Elim, and Recursor Rules
// ---------------------------------------------------------------------------

/// Validate the inductive declaration header `ind.ty = Π (p_1 ... p_k) (i_1 ... i_m), Sort(u)`
/// and return `(opened_binders, result_univ_level)`.
fn check_inductive_signature(
    env: &Environment,
    ind: &InductiveDecl,
    num_params: usize,
    num_indices: usize,
) -> Result<(Vec<(String, Expr)>, UnivLevel), KernelError> {
    check_closed_and_no_mvars(&ind.name, &ind.ty)?;
    check_level_params(&ind.name, &ind.level_params, [&ind.ty])?;
    check_is_type(&ind.ty, env, &[])?;

    let (binders, tail) = open_pi_telescope(&ind.ty, env);
    let expected_arity = num_params + num_indices;
    if binders.len() != expected_arity {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Inductive '{}' arity mismatch: type has {} Pi binders, but recursor specifies \
                 num_params={} + num_indices={} ({}).",
                ind.name,
                binders.len(),
                num_params,
                num_indices,
                expected_arity
            ),
            expr: Some(ind.ty.clone()),
        });
    }

    let Expr::Sort(ref sort) = tail else {
        return Err(KernelError::NotASort {
            expr: ind.ty.clone(),
            inferred_type: tail,
        });
    };

    Ok((binders, sort.level.clone()))
}

/// Strictly check that `ind_name` occurs only in strictly positive positions inside `ty`.
fn check_strict_positivity(
    env: &Environment,
    ind_name: &str,
    num_params: usize,
    ty: &Expr,
    ctx: &[(String, Expr)],
) -> Result<(), KernelError> {
    let mut local_ctx = ctx.to_vec();
    let mut cur = whnf(ty, env);

    while let Expr::Pi(ref pi) = cur {
        if occurs_in(ind_name, &pi.t) {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "Strict positivity violated: '{ind_name}' occurs in negative (Pi domain) \
                     position: {:?}",
                    pi.t
                ),
                expr: Some((*pi.t).clone()),
            });
        }
        let fvar_name = fresh_kernel_fvar(&pi.var);
        let fvar = Expr::fvar(fvar_name.clone());
        local_ctx.push((fvar_name, (*pi.t).clone()));
        cur = whnf(&instantiate_bvar(&pi.body, &fvar), env);
    }

    check_positive_occurrence(env, ind_name, num_params, &cur, &local_ctx)
}

/// Verify that the head application `target` (in WHNF) contains `ind_name` only in valid
/// strictly positive positions (either a direct recursive occurrence with no nested `ind_name`
/// inside indices, or inside a strictly positive parameter of a previously declared inductive).
fn check_positive_occurrence(
    env: &Environment,
    ind_name: &str,
    num_params: usize,
    target: &Expr,
    ctx: &[(String, Expr)],
) -> Result<(), KernelError> {
    if !occurs_in(ind_name, target) {
        return Ok(());
    }

    let (head, args) = decompose_app(target);
    let Expr::Const(head_const) = head else {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Strict positivity violated: '{ind_name}' occurs under non-constant head: {target:?}"
            ),
            expr: Some(target.clone()),
        });
    };

    if head_const.name == ind_name {
        if args.len() < num_params {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "Partial application of inductive type '{ind_name}' in constructor field: {target:?}"
                ),
                expr: Some(target.clone()),
            });
        }
        for idx_arg in &args[num_params..] {
            if occurs_in(ind_name, idx_arg) {
                return Err(KernelError::InvalidValue {
                    message: format!(
                        "Strict positivity violated: '{ind_name}' occurs inside index argument \
                         of recursive occurrence: {idx_arg:?}"
                    ),
                    expr: Some((*idx_arg).clone()),
                });
            }
        }
        return Ok(());
    }

    let Some(Declaration::Inductive(other_ind)) = env.get(&head_const.name) else {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Strict positivity violated: '{ind_name}' occurs inside non-inductive constant \
                 '{}': {target:?}",
                head_const.name
            ),
            expr: Some(target.clone()),
        });
    };

    let other_num_params = other_ind
        .recursor_names
        .first()
        .and_then(|rec_name| match env.get(rec_name) {
            Some(Declaration::Recursor(r)) => Some(r.num_params),
            _ => None,
        })
        .unwrap_or(0);

    for (arg_idx, arg) in args.iter().enumerate() {
        if !occurs_in(ind_name, arg) {
            continue;
        }
        if arg_idx >= other_num_params {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "Strict positivity violated: '{ind_name}' occurs in index position {} of \
                     nested inductive '{}': {target:?}",
                    arg_idx, other_ind.name
                ),
                expr: Some(target.clone()),
            });
        }
        for ctor_name in &other_ind.constructor_names {
            let Some(Declaration::Constructor(other_ctor)) = env.get(ctor_name) else {
                return Err(KernelError::UnknownConstant {
                    name: ctor_name.clone(),
                });
            };
            let (other_ctor_binders, _) = open_pi_telescope(&other_ctor.ty, env);
            if arg_idx >= other_ctor_binders.len() {
                return Err(KernelError::InvalidValue {
                    message: format!(
                        "Malformed nested inductive constructor '{}' for '{}'.",
                        ctor_name, other_ind.name
                    ),
                    expr: None,
                });
            }
            let param_fvar_name = &other_ctor_binders[arg_idx].0;
            for (_, field_dom) in other_ctor_binders.iter().skip(other_num_params) {
                check_param_positivity_in_type(env, param_fvar_name, field_dom)?;
            }
        }
        check_positive_occurrence(env, ind_name, num_params, arg, ctx)?;
    }

    Ok(())
}

/// Ensure free variable `param_var` occurs only strictly positively inside `ty`.
fn check_param_positivity_in_type(
    env: &Environment,
    param_var: &str,
    ty: &Expr,
) -> Result<(), KernelError> {
    let mut cur = whnf(ty, env);
    while let Expr::Pi(ref pi) = cur {
        if collect_fvar_names(&pi.t).contains(param_var) {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "Nested inductive parameter '{param_var}' is not strictly positive in: {:?}",
                    pi.t
                ),
                expr: Some((*pi.t).clone()),
            });
        }
        let fvar = Expr::fvar(fresh_kernel_fvar(&pi.var));
        cur = whnf(&instantiate_bvar(&pi.body, &fvar), env);
    }
    Ok(())
}

/// Validate a constructor declaration against its parent inductive declaration.
fn check_constructor(
    env: &Environment,
    ind: &InductiveDecl,
    ind_params: &[(String, Expr)],
    ind_univ: &UnivLevel,
    num_indices: usize,
    ctor: &ConstructorDecl,
) -> Result<(), KernelError> {
    if ctor.inductive_name != ind.name {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Constructor '{}' inductive_name '{}' does not match '{}'.",
                ctor.name, ctor.inductive_name, ind.name
            ),
            expr: None,
        });
    }
    if ctor.level_params != ind.level_params {
        return Err(KernelError::InvalidUniverseArity {
            name: ctor.name.clone(),
            expected: ind.level_params.len(),
            actual: ctor.level_params.len(),
        });
    }

    check_closed_and_no_mvars(&ctor.name, &ctor.ty)?;
    check_level_params(&ctor.name, &ctor.level_params, [&ctor.ty])?;
    check_is_type(&ctor.ty, env, &[])?;

    let num_params = ind_params.len();
    let (ctor_binders, target) = open_pi_telescope(&ctor.ty, env);
    if ctor_binders.len() < num_params {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Constructor '{}' has {} binders, fewer than inductive '{}' num_params={}.",
                ctor.name,
                ctor_binders.len(),
                ind.name,
                num_params
            ),
            expr: Some(ctor.ty.clone()),
        });
    }

    // 1. Check leading parameter binders match `ind_params` up to definitional equality.
    let mut param_rename: Vec<(String, Expr)> = Vec::with_capacity(num_params);
    let mut local_ctx: Vec<(String, Expr)> = Vec::with_capacity(ctor_binders.len());
    for ((c_var, c_dom), (i_var, i_dom)) in ctor_binders[..num_params].iter().zip(ind_params.iter())
    {
        let expected_dom = subst_fvars(i_dom, &param_rename);
        if !is_def_eq(c_dom, &expected_dom, env) {
            return Err(KernelError::DefEqMismatch {
                lhs: c_dom.clone(),
                rhs: expected_dom,
            });
        }
        param_rename.push((i_var.clone(), Expr::fvar(c_var.clone())));
        local_ctx.push((c_var.clone(), c_dom.clone()));
    }

    // 2. Check non-parameter fields: strict positivity + universe level predicativity.
    let ind_is_prop = is_zero_univ_level(ind_univ);
    for (f_var, f_dom) in &ctor_binders[num_params..] {
        check_strict_positivity(env, &ind.name, num_params, f_dom, &local_ctx)?;
        let field_univ = check_type_sort(f_dom, env, &local_ctx)?;
        if !ind_is_prop && !is_leq_univ_level(&field_univ, ind_univ) {
            return Err(KernelError::UniverseMismatch {
                lhs: field_univ,
                rhs: ind_univ.clone(),
            });
        }
        local_ctx.push((f_var.clone(), f_dom.clone()));
    }

    // 3. Check target type `Ind.{levels} p_1 ... p_k idx_1 ... idx_m`.
    let expected_levels: Vec<UnivLevel> = ind
        .level_params
        .iter()
        .cloned()
        .map(UnivLevel::param)
        .collect();
    let expected_head = Expr::const_(ind.name.clone(), expected_levels.clone());
    let (head, target_args) = decompose_app(&target);
    let Expr::Const(head_const) = head else {
        return Err(KernelError::TypeMismatch {
            expected: expected_head,
            actual: target.clone(),
            context_expr: Some(ctor.ty.clone()),
        });
    };
    if head_const.name != ind.name {
        return Err(KernelError::TypeMismatch {
            expected: expected_head,
            actual: head.clone(),
            context_expr: Some(ctor.ty.clone()),
        });
    }
    if head_const.levels != expected_levels {
        return Err(KernelError::InvalidUniverseArity {
            name: head_const.name.clone(),
            expected: expected_levels.len(),
            actual: head_const.levels.len(),
        });
    }
    if target_args.len() != num_params + num_indices {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Constructor '{}' target has {} arguments, expected num_params + num_indices = {}.",
                ctor.name,
                target_args.len(),
                num_params + num_indices
            ),
            expr: Some(target.clone()),
        });
    }
    for ((c_var, _), arg) in ctor_binders[..num_params]
        .iter()
        .zip(target_args[..num_params].iter())
    {
        match arg {
            Expr::FVar(v) if &v.name == c_var => {}
            other => {
                return Err(KernelError::DefEqMismatch {
                    lhs: (*other).clone(),
                    rhs: Expr::fvar(c_var.clone()),
                });
            }
        }
    }

    Ok(())
}

/// Enforce impredicative `Prop` large elimination / singleton elimination restrictions.
fn check_large_elimination(
    env: &Environment,
    ind: &InductiveDecl,
    ctors: &[ConstructorDecl],
    ind_univ: &UnivLevel,
    rec: &RecursorDecl,
) -> Result<(), KernelError> {
    if !is_zero_univ_level(ind_univ) {
        return Ok(());
    }

    let has_extra_elim_level = rec.level_params.len() > ind.level_params.len();
    if !has_extra_elim_level || ctors.is_empty() {
        return Ok(());
    }

    if ctors.len() > 1 {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Large elimination is forbidden for Prop inductive '{}' with {} constructors.",
                ind.name,
                ctors.len()
            ),
            expr: Some(rec.ty.clone()),
        });
    }

    // Single constructor: verify singleton elimination condition.
    let ctor = &ctors[0];
    let (ctor_binders, target) = open_pi_telescope(&ctor.ty, env);
    let (_, target_args) = decompose_app(&target);
    let index_vars: HashSet<String> = target_args[rec.num_params..]
        .iter()
        .filter_map(|arg| match arg {
            Expr::FVar(v) => Some(v.name.clone()),
            _ => None,
        })
        .collect();

    let mut local_ctx: Vec<(String, Expr)> = ctor_binders[..rec.num_params].to_vec();
    for (f_var, f_dom) in &ctor_binders[rec.num_params..] {
        let field_univ = check_type_sort(f_dom, env, &local_ctx)?;
        if !is_zero_univ_level(&field_univ) && !index_vars.contains(f_var) {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "Singleton elimination violated for Prop inductive '{}': field '{}' in \
                     constructor '{}' has non-Prop sort {:?} and is not an index variable.",
                    ind.name, f_var, ctor.name, field_univ
                ),
                expr: Some(f_dom.clone()),
            });
        }
        local_ctx.push((f_var.clone(), f_dom.clone()));
    }

    Ok(())
}

/// Build the expected type of a minor premise for `ctor` given `param_binders`, `motive_var`,
/// and inductive universe arguments `ind_levels`.
fn build_expected_minor_type(
    env: &Environment,
    ind_name: &str,
    ind_levels: &[UnivLevel],
    param_binders: &[(String, Expr)],
    motive_var: &str,
    ctor: &ConstructorDecl,
) -> Expr {
    let num_params = param_binders.len();
    let (ctor_binders, ctor_target) = open_pi_telescope(&ctor.ty, env);

    let param_subst: Vec<(String, Expr)> = ctor_binders[..num_params]
        .iter()
        .zip(param_binders.iter())
        .map(|((c_var, _), (r_var, _))| (c_var.clone(), Expr::fvar(r_var.clone())))
        .collect();

    let mut minor_binders: Vec<(String, Expr)> = Vec::new();
    let mut ctor_app_args: Vec<Expr> = param_binders
        .iter()
        .map(|(v, _)| Expr::fvar(v.clone()))
        .collect();

    for (f_var, raw_dom) in &ctor_binders[num_params..] {
        let field_dom = subst_fvars(raw_dom, &param_subst);
        minor_binders.push((f_var.clone(), field_dom.clone()));
        ctor_app_args.push(Expr::fvar(f_var.clone()));

        // Add induction hypothesis `ih : Π (y_1 ... y_r), motive rec_idx_1 ... rec_idx_m (f y_1 ... y_r)`
        // whenever the field is recursive (direct or higher-order ending in `ind_name`).
        let (field_pi_binders, field_ret) = open_pi_telescope(&field_dom, env);
        let (ret_head, ret_args) = decompose_app(&field_ret);
        if matches!(ret_head, Expr::Const(c) if c.name == ind_name) && ret_args.len() >= num_params
        {
            let ih_name = fresh_kernel_fvar(&format!("ih_{f_var}"));
            let mut ih_motive_args: Vec<Expr> = ret_args[num_params..]
                .iter()
                .map(|a| (*a).clone())
                .collect();
            let applied_field = build_app(
                Expr::fvar(f_var.clone()),
                field_pi_binders.iter().map(|(v, _)| Expr::fvar(v.clone())),
            );
            ih_motive_args.push(applied_field);
            let ih_body = build_app(Expr::fvar(motive_var.to_string()), ih_motive_args);
            let ih_ty = abstract_pi_telescope(&field_pi_binders, ih_body);
            minor_binders.push((ih_name, ih_ty));
        }
    }

    let (_, ctor_target_args) = decompose_app(&ctor_target);
    let mut conclusion_args: Vec<Expr> = ctor_target_args[num_params..]
        .iter()
        .map(|idx_arg| subst_fvars(idx_arg, &param_subst))
        .collect();
    let ctor_term = build_app(
        Expr::const_(ctor.name.clone(), ind_levels.to_vec()),
        ctor_app_args,
    );
    conclusion_args.push(ctor_term);
    let conclusion = build_app(Expr::fvar(motive_var.to_string()), conclusion_args);

    abstract_pi_telescope(&minor_binders, conclusion)
}

/// Validate the recursor header, arity counts, elimination universe, motive type,
/// all minor premise types, index/major binders, and return type.
fn check_recursor_header(
    env: &Environment,
    ind: &InductiveDecl,
    ctors: &[ConstructorDecl],
    ind_binders: &[(String, Expr)],
    rec: &RecursorDecl,
) -> Result<(), KernelError> {
    if !ind.recursor_names.iter().any(|n| n == &rec.name) {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Recursor '{}' is not listed in inductive '{}' recursor_names: {:?}",
                rec.name, ind.name, ind.recursor_names
            ),
            expr: None,
        });
    }
    if rec.num_motives != 1 {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Recursor '{}' must have num_motives == 1 for non-mutual inductive '{}', got {}.",
                rec.name, ind.name, rec.num_motives
            ),
            expr: None,
        });
    }
    if rec.num_minors != ctors.len() {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Recursor '{}' num_minors ({}) does not match constructor count ({}) of '{}'.",
                rec.name,
                rec.num_minors,
                ctors.len(),
                ind.name
            ),
            expr: None,
        });
    }

    check_closed_and_no_mvars(&rec.name, &rec.ty)?;
    check_level_params(&rec.name, &rec.level_params, [&rec.ty])?;
    check_is_type(&rec.ty, env, &[])?;

    // Check universe parameter list: either identical to `ind.level_params` (Prop-only elim)
    // or `[ind.level_params..., elim_param]` (arbitrary target sort elim).
    let elim_univ = if rec.level_params == ind.level_params {
        UnivLevel::zero()
    } else if rec.level_params.len() == ind.level_params.len() + 1
        && rec.level_params[..ind.level_params.len()] == ind.level_params[..]
    {
        UnivLevel::param(rec.level_params.last().unwrap().clone())
    } else {
        return Err(KernelError::InvalidUniverseArity {
            name: rec.name.clone(),
            expected: ind.level_params.len() + 1,
            actual: rec.level_params.len(),
        });
    };

    let expected_binders =
        rec.num_params + rec.num_motives + rec.num_minors + rec.num_indices + 1;
    let (binders, tail) = open_pi_telescope(&rec.ty, env);
    if binders.len() != expected_binders {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Recursor '{}' type must have {expected_binders} Pi binders, got {}.",
                rec.name,
                binders.len()
            ),
            expr: Some(rec.ty.clone()),
        });
    }

    // 1. Check parameter binders match `ind_binders[..num_params]`.
    let param_binders = &binders[..rec.num_params];
    let mut param_rename: Vec<(String, Expr)> = Vec::with_capacity(rec.num_params);
    for ((r_var, r_dom), (i_var, i_dom)) in
        param_binders.iter().zip(ind_binders[..rec.num_params].iter())
    {
        let expected_dom = subst_fvars(i_dom, &param_rename);
        if !is_def_eq(r_dom, &expected_dom, env) {
            return Err(KernelError::DefEqMismatch {
                lhs: r_dom.clone(),
                rhs: expected_dom,
            });
        }
        param_rename.push((i_var.clone(), Expr::fvar(r_var.clone())));
    }

    // 2. Check motive binder type: `Π (i_1 ... i_m) (major : Ind params i_1 ... i_m), Sort(elim_univ)`.
    let ind_levels: Vec<UnivLevel> = ind
        .level_params
        .iter()
        .cloned()
        .map(UnivLevel::param)
        .collect();
    let mut index_rename = param_rename.clone();
    let mut expected_index_binders: Vec<(String, Expr)> = Vec::with_capacity(rec.num_indices);
    for (i_var, i_dom) in &ind_binders[rec.num_params..] {
        let fresh_idx = fresh_kernel_fvar("idx");
        let expected_dom = subst_fvars(i_dom, &index_rename);
        expected_index_binders.push((fresh_idx.clone(), expected_dom));
        index_rename.push((i_var.clone(), Expr::fvar(fresh_idx)));
    }
    let mut major_args: Vec<Expr> = param_binders
        .iter()
        .map(|(v, _)| Expr::fvar(v.clone()))
        .collect();
    major_args.extend(
        expected_index_binders
            .iter()
            .map(|(v, _)| Expr::fvar(v.clone())),
    );
    let major_ty = build_app(
        Expr::const_(ind.name.clone(), ind_levels.clone()),
        major_args,
    );
    let mut motive_telescope = expected_index_binders;
    motive_telescope.push((fresh_kernel_fvar("major"), major_ty));
    let expected_motive_ty = abstract_pi_telescope(&motive_telescope, Expr::sort(elim_univ));

    let (motive_var, actual_motive_ty) = &binders[rec.num_params];
    if !is_def_eq(actual_motive_ty, &expected_motive_ty, env) {
        return Err(KernelError::DefEqMismatch {
            lhs: actual_motive_ty.clone(),
            rhs: expected_motive_ty,
        });
    }

    // 3. Check each minor premise type against `build_expected_minor_type`.
    let minor_start = rec.num_params + rec.num_motives;
    let minor_end = minor_start + rec.num_minors;
    for ((_, actual_minor_ty), ctor) in binders[minor_start..minor_end].iter().zip(ctors.iter()) {
        let expected_minor_ty = build_expected_minor_type(
            env,
            &ind.name,
            &ind_levels,
            param_binders,
            motive_var,
            ctor,
        );
        if !is_def_eq(actual_minor_ty, &expected_minor_ty, env) {
            return Err(KernelError::DefEqMismatch {
                lhs: actual_minor_ty.clone(),
                rhs: expected_minor_ty,
            });
        }
    }

    // 4. Check trailing index binders, major premise binder, and return type `motive indices... major`.
    let index_start = minor_end;
    let major_idx = index_start + rec.num_indices;
    let mut tail_rename = param_rename;
    for ((r_idx_var, r_idx_dom), (i_var, i_dom)) in binders[index_start..major_idx]
        .iter()
        .zip(ind_binders[rec.num_params..].iter())
    {
        let expected_dom = subst_fvars(i_dom, &tail_rename);
        if !is_def_eq(r_idx_dom, &expected_dom, env) {
            return Err(KernelError::DefEqMismatch {
                lhs: r_idx_dom.clone(),
                rhs: expected_dom,
            });
        }
        tail_rename.push((i_var.clone(), Expr::fvar(r_idx_var.clone())));
    }

    let (major_var, actual_major_dom) = &binders[major_idx];
    let mut expected_major_args: Vec<Expr> = param_binders
        .iter()
        .map(|(v, _)| Expr::fvar(v.clone()))
        .collect();
    expected_major_args.extend(
        binders[index_start..major_idx]
            .iter()
            .map(|(v, _)| Expr::fvar(v.clone())),
    );
    let expected_major_dom =
        build_app(Expr::const_(ind.name.clone(), ind_levels), expected_major_args);
    if !is_def_eq(actual_major_dom, &expected_major_dom, env) {
        return Err(KernelError::DefEqMismatch {
            lhs: actual_major_dom.clone(),
            rhs: expected_major_dom,
        });
    }

    let mut expected_tail_args: Vec<Expr> = binders[index_start..major_idx]
        .iter()
        .map(|(v, _)| Expr::fvar(v.clone()))
        .collect();
    expected_tail_args.push(Expr::fvar(major_var.clone()));
    let expected_tail = build_app(Expr::fvar(motive_var.clone()), expected_tail_args);

    if !is_def_eq(&tail, &expected_tail, env) {
        return Err(KernelError::DefEqMismatch {
            lhs: tail,
            rhs: expected_tail,
        });
    }

    Ok(())
}

/// Type-check every `RecursorRule` against the recursor type and its corresponding constructor.
fn check_recursor_rules(
    env: &Environment,
    ind: &InductiveDecl,
    ctors: &[ConstructorDecl],
    rec: &RecursorDecl,
) -> Result<(), KernelError> {
    if rec.rules.len() != ctors.len() {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Recursor '{}' has {} rules, expected {} (one per constructor of '{}').",
                rec.name,
                rec.rules.len(),
                ctors.len(),
                ind.name
            ),
            expr: None,
        });
    }

    let (rec_binders, _) = open_pi_telescope(&rec.ty, env);
    let prefix_count = rec.num_params + rec.num_motives + rec.num_minors;
    let prefix_binders = &rec_binders[..prefix_count];
    let param_binders = &rec_binders[..rec.num_params];
    let motive_var = &rec_binders[rec.num_params].0;

    let ind_levels: Vec<UnivLevel> = ind
        .level_params
        .iter()
        .cloned()
        .map(UnivLevel::param)
        .collect();

    for (ctor, rule) in ctors.iter().zip(rec.rules.iter()) {
        if rule.constructor_name != ctor.name {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "Recursor '{}' rule constructor '{}' does not match expected '{}'.",
                    rec.name, rule.constructor_name, ctor.name
                ),
                expr: None,
            });
        }
        check_closed_and_no_mvars(&rec.name, &rule.rhs)?;
        check_level_params(&rec.name, &rec.level_params, [&rule.rhs])?;

        let (ctor_binders, ctor_target) = open_pi_telescope(&ctor.ty, env);
        let actual_num_fields = ctor_binders.len().saturating_sub(rec.num_params);
        if rule.num_fields != actual_num_fields {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "Recursor '{}' rule for '{}' specifies num_fields={}, but constructor has {}.",
                    rec.name, ctor.name, rule.num_fields, actual_num_fields
                ),
                expr: Some(rule.rhs.clone()),
            });
        }

        let param_subst: Vec<(String, Expr)> = ctor_binders[..rec.num_params]
            .iter()
            .zip(param_binders.iter())
            .map(|((c_var, _), (r_var, _))| (c_var.clone(), Expr::fvar(r_var.clone())))
            .collect();

        let mut rule_ctx: Vec<(String, Expr)> = prefix_binders.to_vec();
        let mut field_exprs: Vec<Expr> = Vec::with_capacity(actual_num_fields);
        for (f_var, f_dom) in &ctor_binders[rec.num_params..] {
            let aligned_dom = subst_fvars(f_dom, &param_subst);
            rule_ctx.push((f_var.clone(), aligned_dom));
            field_exprs.push(Expr::fvar(f_var.clone()));
        }

        let mut applied_args: Vec<Expr> = prefix_binders
            .iter()
            .map(|(v, _)| Expr::fvar(v.clone()))
            .collect();
        applied_args.extend(field_exprs.iter().cloned());
        let applied_rhs = build_app(rule.rhs.clone(), applied_args);

        let (_, ctor_target_args) = decompose_app(&ctor_target);
        let mut motive_args: Vec<Expr> = ctor_target_args[rec.num_params..]
            .iter()
            .map(|idx_arg| subst_fvars(idx_arg, &param_subst))
            .collect();

        let mut ctor_all_args: Vec<Expr> = param_binders
            .iter()
            .map(|(v, _)| Expr::fvar(v.clone()))
            .collect();
        ctor_all_args.extend(field_exprs);
        let ctor_term = build_app(
            Expr::const_(ctor.name.clone(), ind_levels.clone()),
            ctor_all_args,
        );
        motive_args.push(ctor_term);

        let expected_rhs_ty = build_app(Expr::fvar(motive_var.clone()), motive_args);
        check(&applied_rhs, &expected_rhs_ty, env, &rule_ctx)?;
    }

    Ok(())
}

fn check_recursor(
    env: &Environment,
    ind: &InductiveDecl,
    ctors: &[ConstructorDecl],
    ind_binders: &[(String, Expr)],
    ind_univ: &UnivLevel,
    rec: &RecursorDecl,
) -> Result<(), KernelError> {
    check_recursor_header(env, ind, ctors, ind_binders, rec)?;
    check_large_elimination(env, ind, ctors, ind_univ, rec)?;
    check_recursor_rules(env, ind, ctors, rec)
}

/// Validate against a cloned staging environment and commit atomically on `Ok`.
fn validate_and_commit<F>(
    env: &mut Environment,
    inserts: Vec<(String, Declaration)>,
    check_fn: F,
) -> Result<(), KernelError>
where
    F: FnOnce(&Environment) -> Result<(), KernelError>,
{
    let mut staged = env.clone();
    for (name, decl) in inserts {
        staged.insert(name, decl);
    }
    check_fn(&staged)?;
    *env = staged;
    Ok(())
}

// ---------------------------------------------------------------------------
// 4. Crate-internal Kernel Declaration API (`register_*` only)
// ---------------------------------------------------------------------------

/// Validate and atomically register an [`AxiomDecl`] in `env`.
pub(crate) fn register_axiom(env: &mut Environment, decl: AxiomDecl) -> Result<(), KernelError> {
    check_axiom(env, &decl)?;
    env.insert(decl.name.clone(), Declaration::Axiom(decl));
    Ok(())
}

/// Validate and atomically register a transparent definition ([`DefinitionDecl`]) in `env`.
pub(crate) fn register_definition(
    env: &mut Environment,
    decl: DefinitionDecl,
) -> Result<(), KernelError> {
    let mut def_decl = decl;
    def_decl.is_opaque = false;
    check_definition(env, &def_decl)?;
    env.insert(def_decl.name.clone(), Declaration::Definition(def_decl));
    Ok(())
}

/// Validate and atomically register an opaque theorem ([`DefinitionDecl`]) in `env`.
pub(crate) fn register_theorem(
    env: &mut Environment,
    decl: DefinitionDecl,
) -> Result<(), KernelError> {
    let mut thm_decl = decl;
    thm_decl.is_opaque = true;
    check_definition(env, &thm_decl)?;
    env.insert(thm_decl.name.clone(), Declaration::Definition(thm_decl));
    Ok(())
}

/// Validate and atomically register an inductive type, its constructors, and its recursor.
pub(crate) fn register_inductive(
    env: &mut Environment,
    decl: InductiveDecl,
    ctors: Vec<ConstructorDecl>,
    rec: RecursorDecl,
) -> Result<(), KernelError> {
    if !decl.mutual_decls.is_empty() || !rec.mutual_decls.is_empty() {
        return Err(KernelError::InvalidValue {
            message: "Mutual inductive declarations are not yet supported by register_inductive."
                .to_string(),
            expr: None,
        });
    }

    let mut batch_names = HashSet::with_capacity(2 + ctors.len());
    for name in std::iter::once(decl.name.as_str())
        .chain(ctors.iter().map(|c| c.name.as_str()))
        .chain(std::iter::once(rec.name.as_str()))
    {
        check_fresh_name(env, name)?;
        if !batch_names.insert(name) {
            return Err(KernelError::InvalidValue {
                message: format!("Duplicate declaration name '{name}' within inductive bundle."),
                expr: None,
            });
        }
    }

    let ctor_names: Vec<String> = ctors.iter().map(|c| c.name.clone()).collect();
    if decl.constructor_names != ctor_names {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Inductive '{}' constructor_names {:?} do not match provided constructors {:?}.",
                decl.name, decl.constructor_names, ctor_names
            ),
            expr: None,
        });
    }

    let (ind_binders, ind_univ) =
        check_inductive_signature(env, &decl, rec.num_params, rec.num_indices)?;
    let ind_params = &ind_binders[..rec.num_params];

    let check_ind = decl.clone();
    let check_ctors = ctors.clone();
    let check_rec = rec.clone();

    let mut inserts = Vec::with_capacity(2 + ctors.len());
    inserts.push((decl.name.clone(), Declaration::Inductive(decl)));
    for ctor in ctors {
        inserts.push((ctor.name.clone(), Declaration::Constructor(ctor)));
    }
    inserts.push((rec.name.clone(), Declaration::Recursor(rec)));

    validate_and_commit(env, inserts, |staging| {
        for ctor in &check_ctors {
            check_constructor(
                staging,
                &check_ind,
                ind_params,
                &ind_univ,
                check_rec.num_indices,
                ctor,
            )?;
        }
        check_recursor(
            staging,
            &check_ind,
            &check_ctors,
            &ind_binders,
            &ind_univ,
            &check_rec,
        )
    })
}
