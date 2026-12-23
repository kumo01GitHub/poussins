//! Elaborator for top-level declarations and PyO3 `declare_*` entry points.
//!
//! Pure elaboration functions (`elaborate_*`) operate strictly on a read-only `&Environment`
//! without cloning or mutating environments, producing kernel `*Decl` structures that are
//! atomically registered via `crate::kernel::declaration::register_*`.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock, RwLockWriteGuard};

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::ast::ops::{
    abstract_lam_telescope, abstract_pi_telescope, build_app, collect_univ_level_params,
    collect_univ_level_params_into, decompose_app, instantiate_bvar, subst_fvars,
};
use crate::ast::univ_level::UnivLevel;
use crate::elaborator::spec::{
    AdmittedSpec, AxiomSpec, DefinitionSpec, InductiveSpec, TheoremSpec,
};
use crate::environment::declaration::{
    AxiomDecl, ConstructorDecl, DefinitionDecl, InductiveDecl, RecursorDecl, RecursorRule,
};
use crate::environment::environment::{Environment, PyEnvironment};
use crate::error::KernelError;
use crate::kernel::declaration::{
    register_axiom, register_definition, register_inductive, register_theorem,
};
use crate::kernel::equality::is_zero_univ_level;
use crate::kernel::inference::{infer_sort_level, open_pi_telescope};
use crate::kernel::type_checker::check_is_type;
use crate::state::goal::LocalDecl;

// ---------------------------------------------------------------------------
// 1. Internal Recursor & Eliminator Synthesis Structures
// ---------------------------------------------------------------------------

static ELAB_FVAR_ID: AtomicU64 = AtomicU64::new(0);

#[inline]
fn fresh_elab_fvar(prefix: &str) -> String {
    let id = ELAB_FVAR_ID.fetch_add(1, Ordering::Relaxed);
    format!("#elab.{prefix}.{id}")
}

// ---------------------------------------------------------------------------
// Generated declaration names
//
// The elaborator owns the naming rule for the declarations it generates
// for an inductive. These functions are the single place that rule is
// written down: generation below calls them, and they are exposed to
// Python so that static specs (which are built without an environment)
// reference generated declarations through the same functions instead of
// hard-coding literals such as "Nat.rec". They only compute the name;
// whether that declaration is actually generated depends on the
// inductive (`.ind` requires large elimination, `.casesOn` requires at
// least one constructor). Where an environment is available, prefer the
// metadata on `InductiveDecl` (`recursor_names`, `cases_on_name`,
// `rec_on_name`, `ind_cases_on_name`, `ind_rec_on_name`).
// ---------------------------------------------------------------------------

/// Name of the primary recursor generated for an inductive: `<ind>.rec`.
#[pyfunction]
pub fn rec_name(inductive_name: &str) -> String {
    format!("{inductive_name}.rec")
}

/// Name of the `Prop` eliminator generated for an inductive that supports
/// large elimination: `<ind>.ind`.
#[pyfunction]
pub fn ind_rec_name(inductive_name: &str) -> String {
    format!("{inductive_name}.ind")
}

/// Name of the `casesOn` auxiliary derived from `<ind>.rec`:
/// `<ind>.casesOn`.
#[pyfunction]
pub fn cases_on_name(inductive_name: &str) -> String {
    format!("{inductive_name}.casesOn")
}

/// Name of the `recOn` auxiliary derived from `<ind>.rec`:
/// `<ind>.recOn`.
#[pyfunction]
pub fn rec_on_name(inductive_name: &str) -> String {
    format!("{inductive_name}.recOn")
}

/// Name of the `casesOn` auxiliary derived from `<ind>.ind`:
/// `<ind>.indCasesOn`.
#[pyfunction]
pub fn ind_cases_on_name(inductive_name: &str) -> String {
    format!("{inductive_name}.indCasesOn")
}

/// Name of the `recOn` auxiliary derived from `<ind>.ind`:
/// `<ind>.indRecOn`.
#[pyfunction]
pub fn ind_rec_on_name(inductive_name: &str) -> String {
    format!("{inductive_name}.indRecOn")
}

/// Choose a fresh elimination universe parameter name not colliding with `ind_level_params`.
fn fresh_elim_level_param(ind_level_params: &[String]) -> String {
    if !ind_level_params.iter().any(|p| p == "u") {
        return "u".to_string();
    }
    let mut idx = 1usize;
    loop {
        let candidate = format!("u_{idx}");
        if !ind_level_params.iter().any(|p| p == &candidate) {
            return candidate;
        }
        idx += 1;
    }
}

struct OpenedCtor {
    binders: Vec<(String, Expr)>,
    target_args: Vec<Expr>,
}

/// Infer the number of leading inductive parameters shared across all constructors.
fn infer_num_params(
    env: &Environment,
    ind_binders: &[(String, Expr)],
    constructors: &[(String, Expr)],
) -> Result<usize, KernelError> {
    if constructors.is_empty() || ind_binders.is_empty() {
        return Ok(0);
    }

    let mut max_candidate = ind_binders.len();
    let mut opened_ctors: Vec<OpenedCtor> = Vec::with_capacity(constructors.len());

    for (_, cty) in constructors {
        let (binders, ctor_target) = open_pi_telescope(cty, env)?;
        let target_args: Vec<Expr> = decompose_app(&ctor_target).1.into_iter().cloned().collect();
        max_candidate = max_candidate.min(binders.len()).min(target_args.len());
        opened_ctors.push(OpenedCtor {
            binders,
            target_args,
        });
    }

    let mut params = 0usize;
    for idx in 0..max_candidate {
        let all_match = opened_ctors.iter().all(|ctor| {
            let expected_fvar = &ctor.binders[idx].0;
            matches!(&ctor.target_args[idx], Expr::FVar(fv) if &fv.name == expected_fvar)
        });
        if all_match {
            params += 1;
        } else {
            break;
        }
    }

    Ok(params)
}

/// Type-safe representation of an argument expected by a minor premise in a recursor rule.
enum MinorArg {
    /// A constructor field `f_i`.
    Field(String),
    /// An inductive hypothesis `ih_i` for a recursive field `f_i : Π (y_1 ... y_r), Ind ...`.
    InductionHypothesis {
        field_var: String,
        pi_binders: Vec<(String, Expr)>,
        rec_indices: Vec<Expr>,
    },
}

/// Analyzed structure of a single constructor used to synthesize `rec`, `casesOn`, and `recOn`.
struct CtorInfo {
    name: String,
    /// Constructor fields (excluding leading inductive parameters), opened with fresh FVars.
    fields: Vec<(String, Expr)>,
    /// Ordered arguments passed to the minor premise in `RecursorRule.rhs`.
    minor_args: Vec<MinorArg>,
    /// Full type of the minor premise in `rec`.
    minor_ty: Expr,
}

/// Intermediate representation of the primary recursor used to derive `casesOn` and `recOn`.
struct RecursorInfo {
    decl: RecursorDecl,
    param_binders: Vec<(String, Expr)>,
    motive_var: String,
    motive_ty: Expr,
    minor_vars: Vec<(String, Expr)>,
    index_binders: Vec<(String, Expr)>,
    major_var: String,
    major_ty: Expr,
    tail_ty: Expr,
}

// ---------------------------------------------------------------------------
// 2. Pure Elaboration Functions (`&Environment` read-only)
// ---------------------------------------------------------------------------

/// Elaborate an [`AxiomSpec`] into a kernel [`AxiomDecl`].
pub(crate) fn elaborate_axiom(spec: &AxiomSpec) -> AxiomDecl {
    let level_params = collect_univ_level_params(&spec.ty);
    AxiomDecl {
        name: spec.name.clone(),
        ty: spec.ty.clone(),
        level_params,
        admitted: false,
    }
}

/// Elaborate an [`AdmittedSpec`] into a kernel [`AxiomDecl`] marked admitted.
pub(crate) fn elaborate_admitted(spec: &AdmittedSpec) -> AxiomDecl {
    let level_params = collect_univ_level_params(&spec.ty);
    AxiomDecl {
        name: spec.name.clone(),
        ty: spec.ty.clone(),
        level_params,
        admitted: true,
    }
}

/// Elaborate a [`DefinitionSpec`] into a kernel [`DefinitionDecl`].
pub(crate) fn elaborate_definition(spec: &DefinitionSpec) -> DefinitionDecl {
    elaborate_definition_with_prim(spec, false)
}

/// Elaborate a [`DefinitionSpec`], optionally marking the declaration
/// primitive. This is the elaborator-side mechanism only: it does not
/// know which declarations are primitive, and it is not exposed to
/// Python. The primitive bundles in builders decide the mark.
pub(crate) fn elaborate_definition_with_prim(
    spec: &DefinitionSpec,
    is_prim: bool,
) -> DefinitionDecl {
    let params = collect_univ_level_params(&spec.ty);
    let level_params = collect_univ_level_params_into(&spec.value, &params);
    DefinitionDecl {
        name: spec.name.clone(),
        ty: spec.ty.clone(),
        value: spec.value.clone(),
        level_params,
        mutual_decls: Vec::new(),
        is_opaque: spec.is_opaque,
        is_prim,
    }
}

/// Elaborate a [`TheoremSpec`] into an opaque kernel [`DefinitionDecl`].
pub(crate) fn elaborate_theorem(spec: &TheoremSpec) -> DefinitionDecl {
    let params = collect_univ_level_params(&spec.ty);
    let level_params = collect_univ_level_params_into(&spec.value, &params);
    DefinitionDecl {
        name: spec.name.clone(),
        ty: spec.ty.clone(),
        value: spec.value.clone(),
        level_params,
        mutual_decls: Vec::new(),
        is_opaque: true,
        is_prim: false,
    }
}

/// Elaborate an [`InductiveSpec`] against a read-only `env`, producing the inductive,
/// constructors, recursors (`<name>.rec` for Type elimination and, when large
/// elimination applies, `<name>.ind` for `Prop` elimination -- universe
/// parameters are `>= 1`, so the elim parameter of `.rec` cannot be
/// instantiated with `Prop`), and the auxiliaries derived from each
/// recursor (`<name>.casesOn` / `<name>.recOn`, and `<name>.indCasesOn` /
/// `<name>.indRecOn` when large elimination applies).
pub(crate) fn elaborate_inductive(
    env: &Environment,
    spec: &InductiveSpec,
) -> Result<
    (
        InductiveDecl,
        Vec<ConstructorDecl>,
        Vec<RecursorDecl>,
        Vec<DefinitionDecl>,
    ),
    KernelError,
> {
    elaborate_inductive_with_prim(env, spec, false)
}

/// Elaborate an [`InductiveSpec`], optionally marking the inductive
/// declaration primitive. Generated constructors, recursors, and
/// auxiliaries never carry the mark. Not exposed to Python; builders'
/// primitive bundles decide which root types are primitive.
pub(crate) fn elaborate_inductive_with_prim(
    env: &Environment,
    spec: &InductiveSpec,
    is_prim: bool,
) -> Result<
    (
        InductiveDecl,
        Vec<ConstructorDecl>,
        Vec<RecursorDecl>,
        Vec<DefinitionDecl>,
    ),
    KernelError,
> {
    let mut level_params = collect_univ_level_params(&spec.ty);
    for (_, cty) in &spec.constructors {
        level_params = collect_univ_level_params_into(cty, &level_params);
    }

    // 1. Inspect inductive header on read-only `env`.
    check_is_type(&spec.ty, env, &[])?;
    let (ind_binders, tail) = open_pi_telescope(&spec.ty, env)?;
    let Expr::Sort(ref sort) = tail else {
        return Err(KernelError::NotASort {
            expr: spec.ty.clone(),
            inferred_type: tail,
        });
    };
    let ind_univ = sort.level.clone();
    let num_params = infer_num_params(env, &ind_binders, &spec.constructors)?;
    let num_indices = ind_binders.len() - num_params;

    // 2. Determine whether large elimination applies (Prop without singleton elimination
    //    restricts elimination target sort to `Prop` = `Sort(0)`).
    let allow_large_elim = check_supports_large_elimination(
        env,
        &spec.name,
        &ind_univ,
        num_params,
        &spec.constructors,
    )?;

    let (rec_level_params, elim_univ) = if allow_large_elim {
        let elim_param = fresh_elim_level_param(&level_params);
        let mut params = level_params.clone();
        params.push(elim_param.clone());
        (params, UnivLevel::param(elim_param))
    } else {
        (level_params.clone(), UnivLevel::zero())
    };

    let rec_name = rec_name(&spec.name);
    let ind_rec_name = ind_rec_name(&spec.name);
    let ctor_names: Vec<String> = spec
        .constructors
        .iter()
        .map(|(cname, _)| cname.clone())
        .collect();

    let mut ind_decl = InductiveDecl {
        name: spec.name.clone(),
        ty: spec.ty.clone(),
        level_params: level_params.clone(),
        num_params,
        mutual_decls: Vec::new(),
        constructor_names: ctor_names,
        recursor_names: if allow_large_elim {
            vec![rec_name.clone(), ind_rec_name.clone()]
        } else {
            vec![rec_name.clone()]
        },
        cases_on_name: None,
        rec_on_name: None,
        ind_cases_on_name: None,
        ind_rec_on_name: None,
        is_prim,
    };

    let ctor_decls: Vec<ConstructorDecl> = spec
        .constructors
        .iter()
        .map(|(cname, cty)| ConstructorDecl {
            name: cname.clone(),
            ty: cty.clone(),
            level_params: level_params.clone(),
            inductive_name: spec.name.clone(),
        })
        .collect();

    // 3. Synthesize primary recursor `<name>.rec`.
    let rec_info = build_recursor_info(
        env,
        &spec.name,
        &level_params,
        &rec_name,
        &rec_level_params,
        &elim_univ,
        &ind_binders,
        num_params,
        num_indices,
        &ctor_decls,
    )?;

    // 4. Synthesize `casesOn` and `recOn` directly from `RecursorInfo` (no `env.clone()`).
    let mut aux_defs = Vec::with_capacity(4);
    if !ctor_decls.is_empty() {
        let cases_on = build_cases_on(&cases_on_name(&spec.name), &rec_info);
        ind_decl.cases_on_name = Some(cases_on.name.clone());
        aux_defs.push(cases_on);
    }
    let rec_on = build_rec_on(&rec_on_name(&spec.name), &rec_info);
    ind_decl.rec_on_name = Some(rec_on.name.clone());
    aux_defs.push(rec_on);

    // 5. When large elimination applies, also synthesize the `Prop`
    //    eliminator `<name>.ind` (elim level fixed to `Sort(0)`, no elim
    //    parameter), since `.rec`'s elim parameter ranges over levels >= 1,
    //    and derive `<name>.indCasesOn` / `<name>.indRecOn` from it, mirroring
    //    step 4: `.casesOn`'s elim parameter cannot be instantiated with
    //    `Prop`, so case analysis into `Prop` needs its own auxiliary.
    let mut rec_decls = vec![rec_info.decl];
    if allow_large_elim {
        let ind_rec_info = build_recursor_info(
            env,
            &spec.name,
            &level_params,
            &ind_rec_name,
            &level_params,
            &UnivLevel::zero(),
            &ind_binders,
            num_params,
            num_indices,
            &ctor_decls,
        )?;
        if !ctor_decls.is_empty() {
            let ind_cases_on = build_cases_on(&ind_cases_on_name(&spec.name), &ind_rec_info);
            ind_decl.ind_cases_on_name = Some(ind_cases_on.name.clone());
            aux_defs.push(ind_cases_on);
        }
        let ind_rec_on = build_rec_on(&ind_rec_on_name(&spec.name), &ind_rec_info);
        ind_decl.ind_rec_on_name = Some(ind_rec_on.name.clone());
        aux_defs.push(ind_rec_on);
        rec_decls.push(ind_rec_info.decl);
    }

    Ok((ind_decl, ctor_decls, rec_decls, aux_defs))
}

/// Register an inductive declaration and its auxiliary definitions atomically.
pub(crate) fn register_inductive_with_aux(
    env: &mut Environment,
    ind_decl: InductiveDecl,
    ctor_decls: Vec<ConstructorDecl>,
    rec_decls: Vec<RecursorDecl>,
    aux_defs: Vec<DefinitionDecl>,
) -> Result<(), KernelError> {
    let snapshot = env.clone();
    if let Err(e) = register_inductive(env, ind_decl, ctor_decls, rec_decls) {
        *env = snapshot;
        return Err(e);
    }
    for aux in aux_defs {
        if let Err(e) = register_definition(env, aux) {
            *env = snapshot;
            return Err(e);
        }
    }
    Ok(())
}

/// Determine whether the inductive type permits elimination into an arbitrary universe `Sort(u)`.
fn check_supports_large_elimination(
    env: &Environment,
    ind_name: &str,
    ind_univ: &UnivLevel,
    num_params: usize,
    constructors: &[(String, Expr)],
) -> Result<bool, KernelError> {
    if !is_zero_univ_level(ind_univ) {
        return Ok(true);
    }
    if constructors.is_empty() {
        return Ok(true);
    }
    if constructors.len() > 1 {
        return Ok(false);
    }

    let (_, ctor_ty) = &constructors[0];
    let (ctor_binders, target) = open_pi_telescope(ctor_ty, env)?;
    if ctor_binders.len() < num_params {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Constructor for '{}' has {} binders, fewer than num_params={}.",
                ind_name,
                ctor_binders.len(),
                num_params
            ),
            expr: Some(ctor_ty.clone()),
        });
    }

    let (_, target_args) = decompose_app(&target);
    let index_vars: HashSet<String> = target_args
        .get(num_params..)
        .unwrap_or(&[])
        .iter()
        .filter_map(|arg| match arg {
            Expr::FVar(v) => Some(v.name.clone()),
            _ => None,
        })
        .collect();

    let mut local_ctx = LocalDecl::from_hypotheses(&ctor_binders[..num_params]);
    for (f_var, f_dom) in &ctor_binders[num_params..] {
        let field_univ = infer_sort_level(f_dom, env, &local_ctx)?;
        if !is_zero_univ_level(&field_univ) && !index_vars.contains(f_var) {
            return Ok(false);
        }
        local_ctx.push(LocalDecl::hypothesis(f_var.clone(), f_dom.clone()));
    }

    Ok(true)
}

#[allow(clippy::too_many_arguments)]
fn build_recursor_info(
    env: &Environment,
    ind_name: &str,
    ind_level_params: &[String],
    rec_name: &str,
    rec_level_params: &[String],
    elim_univ: &UnivLevel,
    ind_binders: &[(String, Expr)],
    num_params: usize,
    num_indices: usize,
    ctors: &[ConstructorDecl],
) -> Result<RecursorInfo, KernelError> {
    let ind_levels: Vec<UnivLevel> = ind_level_params
        .iter()
        .cloned()
        .map(UnivLevel::param)
        .collect();

    let mut param_binders: Vec<(String, Expr)> = Vec::with_capacity(num_params);
    let mut ind_to_rec_params: Vec<(String, Expr)> = Vec::with_capacity(num_params);
    for (i_var, i_dom) in &ind_binders[..num_params] {
        let r_var = fresh_elab_fvar("p");
        let r_dom = subst_fvars(i_dom, &ind_to_rec_params);
        param_binders.push((r_var.clone(), r_dom));
        ind_to_rec_params.push((i_var.clone(), Expr::fvar(r_var)));
    }

    let motive_var = fresh_elab_fvar("motive");
    let mut motive_idx_binders: Vec<(String, Expr)> = Vec::with_capacity(num_indices);
    let mut motive_idx_subst = ind_to_rec_params.clone();
    for (i_var, i_dom) in &ind_binders[num_params..] {
        let idx_var = fresh_elab_fvar("i");
        let idx_dom = subst_fvars(i_dom, &motive_idx_subst);
        motive_idx_binders.push((idx_var.clone(), idx_dom));
        motive_idx_subst.push((i_var.clone(), Expr::fvar(idx_var)));
    }

    let mut motive_major_args: Vec<Expr> = param_binders
        .iter()
        .map(|(v, _)| Expr::fvar(v.clone()))
        .collect();
    motive_major_args.extend(
        motive_idx_binders
            .iter()
            .map(|(v, _)| Expr::fvar(v.clone())),
    );
    let motive_major_ty = build_app(
        Expr::const_(ind_name.to_string(), ind_levels.clone()),
        motive_major_args,
    );

    let mut motive_telescope = motive_idx_binders;
    motive_telescope.push((fresh_elab_fvar("major"), motive_major_ty));
    let motive_ty = abstract_pi_telescope(&motive_telescope, Expr::sort(elim_univ.clone()));

    let mut ctor_infos: Vec<CtorInfo> = Vec::with_capacity(ctors.len());
    for ctor in ctors {
        let (ctor_binders, ctor_target) = open_pi_telescope(&ctor.ty, env)?;
        if ctor_binders.len() < num_params {
            return Err(KernelError::InvalidValue {
                message: format!(
                    "Constructor '{}' has {} binders, fewer than num_params={}.",
                    ctor.name,
                    ctor_binders.len(),
                    num_params
                ),
                expr: Some(ctor.ty.clone()),
            });
        }

        let param_subst: Vec<(String, Expr)> = ctor_binders[..num_params]
            .iter()
            .zip(param_binders.iter())
            .map(|((c_var, _), (r_var, _))| (c_var.clone(), Expr::fvar(r_var.clone())))
            .collect();

        let mut fields: Vec<(String, Expr)> = Vec::new();
        let mut minor_binders: Vec<(String, Expr)> = Vec::new();
        let mut minor_args: Vec<MinorArg> = Vec::new();
        let mut ctor_app_args: Vec<Expr> = param_binders
            .iter()
            .map(|(v, _)| Expr::fvar(v.clone()))
            .collect();
        let mut ctor_subst = param_subst;

        for (raw_f_var, raw_dom) in &ctor_binders[num_params..] {
            let f_var = fresh_elab_fvar(raw_f_var);
            let f_dom = subst_fvars(raw_dom, &ctor_subst);
            fields.push((f_var.clone(), f_dom.clone()));
            minor_binders.push((f_var.clone(), f_dom.clone()));
            minor_args.push(MinorArg::Field(f_var.clone()));
            ctor_app_args.push(Expr::fvar(f_var.clone()));
            ctor_subst.push((raw_f_var.clone(), Expr::fvar(f_var.clone())));

            let (field_pi_binders, field_ret) = open_pi_telescope(&f_dom, env)?;
            let (ret_head, ret_args) = decompose_app(&field_ret);
            if matches!(ret_head, Expr::Const(c) if c.name == ind_name)
                && ret_args.len() >= num_params
            {
                let ih_var = fresh_elab_fvar("ih");
                let rec_indices: Vec<Expr> = ret_args[num_params..]
                    .iter()
                    .map(|a| (*a).clone())
                    .collect();
                let mut ih_motive_args = rec_indices.clone();
                let applied_field = build_app(
                    Expr::fvar(f_var.clone()),
                    field_pi_binders.iter().map(|(v, _)| Expr::fvar(v.clone())),
                );
                ih_motive_args.push(applied_field);
                let ih_body = build_app(Expr::fvar(motive_var.clone()), ih_motive_args);
                let ih_ty = abstract_pi_telescope(&field_pi_binders, ih_body);
                minor_binders.push((ih_var, ih_ty));
                minor_args.push(MinorArg::InductionHypothesis {
                    field_var: f_var,
                    pi_binders: field_pi_binders,
                    rec_indices,
                });
            }
        }

        let (_, raw_target_args) = decompose_app(&ctor_target);
        let mut conclusion_args: Vec<Expr> = raw_target_args
            .get(num_params..)
            .unwrap_or(&[])
            .iter()
            .map(|idx| subst_fvars(idx, &ctor_subst))
            .collect();
        conclusion_args.push(build_app(
            Expr::const_(ctor.name.clone(), ind_levels.clone()),
            ctor_app_args,
        ));
        let conclusion = build_app(Expr::fvar(motive_var.clone()), conclusion_args);
        let minor_ty = abstract_pi_telescope(&minor_binders, conclusion);

        ctor_infos.push(CtorInfo {
            name: ctor.name.clone(),
            fields,
            minor_args,
            minor_ty,
        });
    }

    let minor_vars: Vec<(String, Expr)> = ctor_infos
        .iter()
        .map(|info| (fresh_elab_fvar("minor"), info.minor_ty.clone()))
        .collect();

    let mut index_binders: Vec<(String, Expr)> = Vec::with_capacity(num_indices);
    let mut tail_idx_subst = ind_to_rec_params;
    for (i_var, i_dom) in &ind_binders[num_params..] {
        let r_idx_var = fresh_elab_fvar("idx");
        let r_idx_dom = subst_fvars(i_dom, &tail_idx_subst);
        index_binders.push((r_idx_var.clone(), r_idx_dom));
        tail_idx_subst.push((i_var.clone(), Expr::fvar(r_idx_var)));
    }

    let major_var = fresh_elab_fvar("major");
    let mut major_args: Vec<Expr> = param_binders
        .iter()
        .map(|(v, _)| Expr::fvar(v.clone()))
        .collect();
    major_args.extend(index_binders.iter().map(|(v, _)| Expr::fvar(v.clone())));
    let major_ty = build_app(
        Expr::const_(ind_name.to_string(), ind_levels.clone()),
        major_args,
    );

    let mut tail_args: Vec<Expr> = index_binders
        .iter()
        .map(|(v, _)| Expr::fvar(v.clone()))
        .collect();
    tail_args.push(Expr::fvar(major_var.clone()));
    let tail_ty = build_app(Expr::fvar(motive_var.clone()), tail_args);

    let mut all_rec_binders: Vec<(String, Expr)> = Vec::new();
    all_rec_binders.extend(param_binders.clone());
    all_rec_binders.push((motive_var.clone(), motive_ty.clone()));
    all_rec_binders.extend(minor_vars.clone());
    all_rec_binders.extend(index_binders.clone());
    all_rec_binders.push((major_var.clone(), major_ty.clone()));
    let rec_ty = abstract_pi_telescope(&all_rec_binders, tail_ty.clone());

    let rec_levels: Vec<UnivLevel> = rec_level_params
        .iter()
        .cloned()
        .map(UnivLevel::param)
        .collect();

    let mut rules: Vec<RecursorRule> = Vec::with_capacity(ctor_infos.len());
    for (info, (minor_k_var, _)) in ctor_infos.iter().zip(minor_vars.iter()) {
        let mut applied_minor_args: Vec<Expr> = Vec::with_capacity(info.minor_args.len());
        for marg in &info.minor_args {
            match marg {
                MinorArg::Field(f_var) => applied_minor_args.push(Expr::fvar(f_var.clone())),
                MinorArg::InductionHypothesis {
                    field_var,
                    pi_binders,
                    rec_indices,
                } => {
                    let mut rec_call_args: Vec<Expr> = param_binders
                        .iter()
                        .map(|(v, _)| Expr::fvar(v.clone()))
                        .collect();
                    rec_call_args.push(Expr::fvar(motive_var.clone()));
                    rec_call_args.extend(minor_vars.iter().map(|(v, _)| Expr::fvar(v.clone())));
                    rec_call_args.extend(rec_indices.iter().cloned());
                    let applied_field = build_app(
                        Expr::fvar(field_var.clone()),
                        pi_binders.iter().map(|(v, _)| Expr::fvar(v.clone())),
                    );
                    rec_call_args.push(applied_field);
                    let rec_call = build_app(
                        Expr::const_(rec_name.to_string(), rec_levels.clone()),
                        rec_call_args,
                    );
                    applied_minor_args.push(abstract_lam_telescope(pi_binders, rec_call));
                }
            }
        }

        let body = build_app(Expr::fvar(minor_k_var.clone()), applied_minor_args);
        let mut rhs_binders: Vec<(String, Expr)> = Vec::new();
        rhs_binders.extend(param_binders.clone());
        rhs_binders.push((motive_var.clone(), motive_ty.clone()));
        rhs_binders.extend(minor_vars.clone());
        rhs_binders.extend(info.fields.clone());
        let rhs = abstract_lam_telescope(&rhs_binders, body);

        rules.push(RecursorRule {
            constructor_name: info.name.clone(),
            num_fields: info.fields.len(),
            rhs,
        });
    }

    let decl = RecursorDecl {
        name: rec_name.to_string(),
        ty: rec_ty,
        level_params: rec_level_params.to_vec(),
        mutual_decls: Vec::new(),
        num_params,
        num_indices,
        num_motives: 1,
        num_minors: ctors.len(),
        rules,
    };

    Ok(RecursorInfo {
        decl,
        param_binders,
        motive_var,
        motive_ty,
        minor_vars,
        index_binders,
        major_var,
        major_ty,
        tail_ty,
    })
}

/// Synthesize a `recOn` auxiliary (named `aux_name`) directly from
/// [`RecursorInfo`]: the recursor with the major premise moved before the
/// minor premises.
fn build_rec_on(aux_name: &str, info: &RecursorInfo) -> DefinitionDecl {
    let rec_on_name = aux_name.to_string();
    let rec_levels: Vec<UnivLevel> = info
        .decl
        .level_params
        .iter()
        .cloned()
        .map(UnivLevel::param)
        .collect();

    let mut rec_on_binders: Vec<(String, Expr)> = Vec::new();
    rec_on_binders.extend(info.param_binders.clone());
    rec_on_binders.push((info.motive_var.clone(), info.motive_ty.clone()));
    rec_on_binders.extend(info.index_binders.clone());
    rec_on_binders.push((info.major_var.clone(), info.major_ty.clone()));
    rec_on_binders.extend(info.minor_vars.clone());
    let ty = abstract_pi_telescope(&rec_on_binders, info.tail_ty.clone());

    let mut rec_call_args: Vec<Expr> = info
        .param_binders
        .iter()
        .map(|(v, _)| Expr::fvar(v.clone()))
        .collect();
    rec_call_args.push(Expr::fvar(info.motive_var.clone()));
    rec_call_args.extend(info.minor_vars.iter().map(|(v, _)| Expr::fvar(v.clone())));
    rec_call_args.extend(
        info.index_binders
            .iter()
            .map(|(v, _)| Expr::fvar(v.clone())),
    );
    rec_call_args.push(Expr::fvar(info.major_var.clone()));
    let call = build_app(
        Expr::const_(info.decl.name.clone(), rec_levels),
        rec_call_args,
    );
    let value = abstract_lam_telescope(&rec_on_binders, call);

    DefinitionDecl {
        name: rec_on_name,
        ty,
        value,
        level_params: info.decl.level_params.clone(),
        mutual_decls: Vec::new(),
        is_opaque: false,
        is_prim: false,
    }
}

/// Synthesize a `casesOn` auxiliary (named `aux_name`) directly from
/// [`RecursorInfo`]: case analysis without induction hypotheses, defined by
/// wrapping each minor premise to discard the hypotheses the recursor
/// supplies.
fn build_cases_on(aux_name: &str, info: &RecursorInfo) -> DefinitionDecl {
    let cases_on_name = aux_name.to_string();
    let rec_levels: Vec<UnivLevel> = info
        .decl
        .level_params
        .iter()
        .cloned()
        .map(UnivLevel::param)
        .collect();

    let mut cases_minor_binders: Vec<(String, Expr)> = Vec::with_capacity(info.minor_vars.len());
    let mut wrapped_minors: Vec<Expr> = Vec::with_capacity(info.minor_vars.len());
    for (rule, (_, full_minor_ty)) in info.decl.rules.iter().zip(info.minor_vars.iter()) {
        let cases_minor_var = fresh_elab_fvar("minor_cases");
        let (all_minor_binders, minor_conclusion) = open_pi_telescope_syntactic(full_minor_ty);
        let mut field_only_binders: Vec<(String, Expr)> = Vec::with_capacity(rule.num_fields);
        let mut field_exprs: Vec<Expr> = Vec::with_capacity(rule.num_fields);
        for (b_var, b_dom) in &all_minor_binders {
            let (_, b_ret) = open_pi_telescope_syntactic(b_dom);
            let (b_head, _) = decompose_app(&b_ret);
            let is_ih = matches!(b_head, Expr::FVar(v) if v.name == info.motive_var);
            if !is_ih {
                field_only_binders.push((b_var.clone(), b_dom.clone()));
                field_exprs.push(Expr::fvar(b_var.clone()));
            }
        }
        let cases_minor_ty = abstract_pi_telescope(&field_only_binders, minor_conclusion);
        cases_minor_binders.push((cases_minor_var.clone(), cases_minor_ty));
        let applied_cases_minor = build_app(Expr::fvar(cases_minor_var), field_exprs);
        let wrapped_minor = abstract_lam_telescope(&all_minor_binders, applied_cases_minor);
        wrapped_minors.push(wrapped_minor);
    }

    let mut cases_on_binders: Vec<(String, Expr)> = Vec::new();
    cases_on_binders.extend(info.param_binders.clone());
    cases_on_binders.push((info.motive_var.clone(), info.motive_ty.clone()));
    cases_on_binders.extend(info.index_binders.clone());
    cases_on_binders.push((info.major_var.clone(), info.major_ty.clone()));
    cases_on_binders.extend(cases_minor_binders);
    let ty = abstract_pi_telescope(&cases_on_binders, info.tail_ty.clone());

    let mut rec_call_args: Vec<Expr> = info
        .param_binders
        .iter()
        .map(|(v, _)| Expr::fvar(v.clone()))
        .collect();
    rec_call_args.push(Expr::fvar(info.motive_var.clone()));
    rec_call_args.extend(wrapped_minors);
    rec_call_args.extend(
        info.index_binders
            .iter()
            .map(|(v, _)| Expr::fvar(v.clone())),
    );
    rec_call_args.push(Expr::fvar(info.major_var.clone()));
    let call = build_app(
        Expr::const_(info.decl.name.clone(), rec_levels),
        rec_call_args,
    );
    let value = abstract_lam_telescope(&cases_on_binders, call);

    DefinitionDecl {
        name: cases_on_name,
        ty,
        value,
        level_params: info.decl.level_params.clone(),
        mutual_decls: Vec::new(),
        is_opaque: false,
        is_prim: false,
    }
}

/// Syntactically open leading `Expr::Pi` binders of a `RecursorInfo` minor type.
fn open_pi_telescope_syntactic(ty: &Expr) -> (Vec<(String, Expr)>, Expr) {
    let mut binders = Vec::new();
    let mut cur = ty.clone();
    while let Expr::Pi(ref pi) = cur {
        let fvar_name = fresh_elab_fvar(&pi.var);
        let fvar = Expr::fvar(fvar_name.clone());
        binders.push((fvar_name, (*pi.t).clone()));
        cur = instantiate_bvar(&pi.body, &fvar);
    }
    (binders, cur)
}

// ---------------------------------------------------------------------------
// 3. PyO3 Entry Points (`declare_*`)
// ---------------------------------------------------------------------------

fn write_env(env: &Arc<RwLock<Environment>>) -> PyResult<RwLockWriteGuard<'_, Environment>> {
    env.write()
        .map_err(|_| PyRuntimeError::new_err("Environment write lock poisoned"))
}

/// Elaborate, kernel-validate, and atomically register an axiom into `env`.
#[pyfunction]
pub fn declare_axiom(env: &PyEnvironment, spec: &AxiomSpec) -> PyResult<()> {
    let shared = env.shared();
    let mut guard = write_env(&shared)?;
    let decl = elaborate_axiom(spec);
    register_axiom(&mut guard, decl)?;
    Ok(())
}

/// Elaborate, kernel-validate, and atomically register an admitted theorem into `env`.
#[pyfunction]
pub fn declare_admitted(env: &PyEnvironment, spec: &AdmittedSpec) -> PyResult<()> {
    let shared = env.shared();
    let mut guard = write_env(&shared)?;
    let decl = elaborate_admitted(spec);
    register_axiom(&mut guard, decl)?;
    Ok(())
}

/// Elaborate, kernel-validate, and atomically register a definition into `env`.
#[pyfunction]
pub fn declare_definition(env: &PyEnvironment, spec: &DefinitionSpec) -> PyResult<()> {
    let shared = env.shared();
    let mut guard = write_env(&shared)?;
    let decl = elaborate_definition(spec);
    if decl.is_opaque {
        register_theorem(&mut guard, decl)?;
    } else {
        register_definition(&mut guard, decl)?;
    }
    Ok(())
}

/// Elaborate, kernel-validate, and atomically register an opaque theorem into `env`.
#[pyfunction]
pub fn declare_theorem(env: &PyEnvironment, spec: &TheoremSpec) -> PyResult<()> {
    let shared = env.shared();
    let mut guard = write_env(&shared)?;
    let decl = elaborate_theorem(spec);
    register_theorem(&mut guard, decl)?;
    Ok(())
}

/// Elaborate, kernel-validate, and atomically register an inductive type, its constructors,
/// its recursors (`<name>.rec`, plus `<name>.ind` when large elimination applies), and the
/// auxiliaries derived from each recursor (`<name>.casesOn` / `<name>.recOn`, plus
/// `<name>.indCasesOn` / `<name>.indRecOn` when large elimination applies) into `env`.
#[pyfunction]
pub fn declare_inductive(env: &PyEnvironment, spec: &InductiveSpec) -> PyResult<()> {
    let shared = env.shared();
    let mut guard = write_env(&shared)?;
    let (ind_decl, ctor_decls, rec_decls, aux_defs) = elaborate_inductive(&guard, spec)?;
    register_inductive_with_aux(&mut guard, ind_decl, ctor_decls, rec_decls, aux_defs)?;
    Ok(())
}

/// Register `declare_*` and generated-name functions into the `poussins._core` module.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(declare_axiom, m)?)?;
    m.add_function(wrap_pyfunction!(declare_admitted, m)?)?;
    m.add_function(wrap_pyfunction!(declare_definition, m)?)?;
    m.add_function(wrap_pyfunction!(declare_theorem, m)?)?;
    m.add_function(wrap_pyfunction!(declare_inductive, m)?)?;
    m.add_function(wrap_pyfunction!(rec_name, m)?)?;
    m.add_function(wrap_pyfunction!(ind_rec_name, m)?)?;
    m.add_function(wrap_pyfunction!(cases_on_name, m)?)?;
    m.add_function(wrap_pyfunction!(rec_on_name, m)?)?;
    m.add_function(wrap_pyfunction!(ind_cases_on_name, m)?)?;
    m.add_function(wrap_pyfunction!(ind_rec_on_name, m)?)?;
    Ok(())
}
