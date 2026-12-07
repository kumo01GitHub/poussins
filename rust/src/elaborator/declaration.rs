//! Elaborator for top-level declarations (`AxiomSpec`, `DefinitionSpec`, `TheoremSpec`,
//! `InductiveSpec`) and PyO3 `declare_*` entry points.
//!
//! Pure elaboration functions (`elaborate_*`) operate strictly on a read-only `&Environment`
//! without cloning or mutating environments, producing kernel `*Decl` structures that are
//! atomically registered via `crate::kernel::declaration::register_*`.

use std::collections::HashSet;
use uuid::Uuid;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::ast::ops::{
    abstract_lam_telescope, abstract_pi_telescope, build_app, collect_univ_level_params,
    decompose_app, instantiate_bvar, subst_fvars,
};
use crate::ast::univ_level::UnivLevel;
use crate::builders::expr::ExprInput;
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

// ---------------------------------------------------------------------------
// 1. PyO3 Specification Classes (`*Spec`)
// ---------------------------------------------------------------------------

/// Specification for declaring an axiom in an [`Environment`].
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct AxiomSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
    #[pyo3(get)]
    pub level_params: Option<Vec<String>>,
}

#[pymethods]
impl AxiomSpec {
    #[new]
    #[pyo3(signature = (name, ty, level_params = None))]
    fn new(name: String, ty: ExprInput, level_params: Option<Vec<String>>) -> Self {
        Self {
            name,
            ty: ty.0,
            level_params,
        }
    }
}

/// Specification for declaring a transparent or opaque definition in an [`Environment`].
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct DefinitionSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
    #[pyo3(get)]
    pub value: Expr,
    #[pyo3(get)]
    pub level_params: Option<Vec<String>>,
    #[pyo3(get)]
    pub is_opaque: bool,
}

#[pymethods]
impl DefinitionSpec {
    #[new]
    #[pyo3(signature = (name, ty, value, level_params = None, is_opaque = false))]
    fn new(
        name: String,
        ty: ExprInput,
        value: ExprInput,
        level_params: Option<Vec<String>>,
        is_opaque: bool,
    ) -> Self {
        Self {
            name,
            ty: ty.0,
            value: value.0,
            level_params,
            is_opaque,
        }
    }
}

/// Specification for declaring an opaque theorem in an [`Environment`].
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct TheoremSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
    #[pyo3(get)]
    pub value: Expr,
    #[pyo3(get)]
    pub level_params: Option<Vec<String>>,
}

#[pymethods]
impl TheoremSpec {
    #[new]
    #[pyo3(signature = (name, ty, value, level_params = None))]
    fn new(
        name: String,
        ty: ExprInput,
        value: ExprInput,
        level_params: Option<Vec<String>>,
    ) -> Self {
        Self {
            name,
            ty: ty.0,
            value: value.0,
            level_params,
        }
    }
}

/// Specification for declaring an inductive type and its constructors in an [`Environment`].
#[pyclass(module = "poussins._core", frozen)]
#[derive(Clone, Debug)]
pub struct InductiveSpec {
    #[pyo3(get)]
    pub name: String,
    #[pyo3(get)]
    pub ty: Expr,
    #[pyo3(get)]
    pub constructors: Vec<(String, Expr)>,
    #[pyo3(get)]
    pub num_params: usize,
    #[pyo3(get)]
    pub level_params: Option<Vec<String>>,
}

#[pymethods]
impl InductiveSpec {
    #[new]
    #[pyo3(signature = (name, ty, constructors, num_params = 0, level_params = None))]
    fn new(
        name: String,
        ty: ExprInput,
        constructors: Vec<(String, ExprInput)>,
        num_params: usize,
        level_params: Option<Vec<String>>,
    ) -> Self {
        Self {
            name,
            ty: ty.0,
            constructors: constructors
                .into_iter()
                .map(|(cname, cty)| (cname, cty.0))
                .collect(),
            num_params,
            level_params,
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Internal Recursor & Eliminator Synthesis Structures
// ---------------------------------------------------------------------------

#[inline]
fn fresh_elab_fvar(prefix: &str) -> String {
    format!("#elab.{prefix}.{}", Uuid::new_v4())
}

/// Resolve explicit `level_params` if provided, otherwise infer them in deterministic
/// left-to-right pre-order from `exprs`.
fn resolve_level_params<'a>(
    explicit: &Option<Vec<String>>,
    exprs: impl IntoIterator<Item = &'a Expr>,
) -> Vec<String> {
    if let Some(params) = explicit {
        return params.clone();
    }
    let mut ordered = Vec::new();
    let mut seen = HashSet::new();
    for expr in exprs {
        for p in collect_univ_level_params(expr) {
            if seen.insert(p.clone()) {
                ordered.push(p);
            }
        }
    }
    ordered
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
// 3. Pure Elaboration Functions (`&Environment` read-only)
// ---------------------------------------------------------------------------

/// Elaborate an [`AxiomSpec`] into a kernel [`AxiomDecl`].
pub(crate) fn elaborate_axiom(spec: &AxiomSpec) -> AxiomDecl {
    let level_params = resolve_level_params(&spec.level_params, [&spec.ty]);
    AxiomDecl {
        name: spec.name.clone(),
        ty: spec.ty.clone(),
        level_params,
    }
}

/// Elaborate a [`DefinitionSpec`] into a kernel [`DefinitionDecl`].
pub(crate) fn elaborate_definition(spec: &DefinitionSpec) -> DefinitionDecl {
    let level_params = resolve_level_params(&spec.level_params, [&spec.ty, &spec.value]);
    DefinitionDecl {
        name: spec.name.clone(),
        ty: spec.ty.clone(),
        value: spec.value.clone(),
        level_params,
        mutual_decls: Vec::new(),
        is_opaque: spec.is_opaque,
    }
}

/// Elaborate a [`TheoremSpec`] into an opaque kernel [`DefinitionDecl`].
pub(crate) fn elaborate_theorem(spec: &TheoremSpec) -> DefinitionDecl {
    let level_params = resolve_level_params(&spec.level_params, [&spec.ty, &spec.value]);
    DefinitionDecl {
        name: spec.name.clone(),
        ty: spec.ty.clone(),
        value: spec.value.clone(),
        level_params,
        mutual_decls: Vec::new(),
        is_opaque: true,
    }
}

/// Elaborate an [`InductiveSpec`] against a read-only `env`, producing the inductive,
/// constructors, primary recursor (`<name>.rec`), and auxiliary eliminators (`<name>.casesOn`,
/// `<name>.recOn`).
pub(crate) fn elaborate_inductive(
    env: &Environment,
    spec: &InductiveSpec,
) -> Result<
    (
        InductiveDecl,
        Vec<ConstructorDecl>,
        RecursorDecl,
        Vec<DefinitionDecl>,
    ),
    KernelError,
> {
    let mut exprs: Vec<&Expr> = Vec::with_capacity(1 + spec.constructors.len());
    exprs.push(&spec.ty);
    for (_, cty) in &spec.constructors {
        exprs.push(cty);
    }
    let level_params = resolve_level_params(&spec.level_params, exprs);

    // 1. Inspect inductive header on read-only `env`.
    check_is_type(&spec.ty, env, &[])?;
    let (ind_binders, tail) = open_pi_telescope(&spec.ty, env);
    if ind_binders.len() < spec.num_params {
        return Err(KernelError::InvalidValue {
            message: format!(
                "Inductive '{}' has {} binders, fewer than num_params={}.",
                spec.name,
                ind_binders.len(),
                spec.num_params
            ),
            expr: Some(spec.ty.clone()),
        });
    }
    let Expr::Sort(ref sort) = tail else {
        return Err(KernelError::NotASort {
            expr: spec.ty.clone(),
            inferred_type: tail,
        });
    };
    let ind_univ = sort.level.clone();
    let num_params = spec.num_params;
    let num_indices = ind_binders.len() - num_params;

    // 2. Determine whether large elimination applies (Prop without singleton elimination
    //    restricts elimination target sort to `Prop` = `Sort(0)`).
    let allow_large_elim =
        check_supports_large_elimination(env, &spec.name, &ind_univ, num_params, &spec.constructors)?;
    let (rec_level_params, elim_univ) = if allow_large_elim {
        let elim_param = fresh_elim_level_param(&level_params);
        let mut params = level_params.clone();
        params.push(elim_param.clone());
        (params, UnivLevel::param(elim_param))
    } else {
        (level_params.clone(), UnivLevel::zero())
    };

    let rec_name = format!("{}.rec", spec.name);
    let ctor_names: Vec<String> = spec
        .constructors
        .iter()
        .map(|(cname, _)| cname.clone())
        .collect();

    let ind_decl = InductiveDecl {
        name: spec.name.clone(),
        ty: spec.ty.clone(),
        level_params: level_params.clone(),
        mutual_decls: Vec::new(),
        constructor_names: ctor_names,
        recursor_names: vec![rec_name.clone()],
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
    let mut aux_defs = Vec::with_capacity(2);
    if !ctor_decls.is_empty() {
        aux_defs.push(build_cases_on(&spec.name, &rec_info));
    }
    aux_defs.push(build_rec_on(&spec.name, &rec_info));

    Ok((ind_decl, ctor_decls, rec_info.decl, aux_defs))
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
    let (ctor_binders, target) = open_pi_telescope(ctor_ty, env);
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

    let mut local_ctx: Vec<(String, Expr)> = ctor_binders[..num_params].to_vec();
    for (f_var, f_dom) in &ctor_binders[num_params..] {
        let field_univ = infer_sort_level(f_dom, env, &local_ctx)?;
        if !is_zero_univ_level(&field_univ) && !index_vars.contains(f_var) {
            return Ok(false);
        }
        local_ctx.push((f_var.clone(), f_dom.clone()));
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
        let (ctor_binders, ctor_target) = open_pi_telescope(&ctor.ty, env);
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

        for (raw_f_var, raw_dom) in &ctor_binders[num_params..] {
            let f_var = fresh_elab_fvar(raw_f_var);
            let mut field_subst = param_subst.clone();
            for ((orig_prev, _), (fresh_prev, _)) in
                ctor_binders[num_params..].iter().zip(fields.iter())
            {
                field_subst.push((orig_prev.clone(), Expr::fvar(fresh_prev.clone())));
            }
            let f_dom = subst_fvars(raw_dom, &field_subst);

            fields.push((f_var.clone(), f_dom.clone()));
            minor_binders.push((f_var.clone(), f_dom.clone()));
            minor_args.push(MinorArg::Field(f_var.clone()));
            ctor_app_args.push(Expr::fvar(f_var.clone()));

            let (field_pi_binders, field_ret) = open_pi_telescope(&f_dom, env);
            let (ret_head, ret_args) = decompose_app(&field_ret);
            if matches!(ret_head, Expr::Const(c) if c.name == ind_name)
                && ret_args.len() >= num_params
            {
                let ih_var = fresh_elab_fvar("ih");
                let rec_indices: Vec<Expr> =
                    ret_args[num_params..].iter().map(|a| (*a).clone()).collect();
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

        let mut full_ctor_subst = param_subst;
        for ((orig_f, _), (fresh_f, _)) in ctor_binders[num_params..].iter().zip(fields.iter()) {
            full_ctor_subst.push((orig_f.clone(), Expr::fvar(fresh_f.clone())));
        }
        let (_, raw_target_args) = decompose_app(&ctor_target);
        let mut conclusion_args: Vec<Expr> = raw_target_args
            .get(num_params..)
            .unwrap_or(&[])
            .iter()
            .map(|idx| subst_fvars(idx, &full_ctor_subst))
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

    let mut tail_args: Vec<Expr> = index_binders.iter().map(|(v, _)| Expr::fvar(v.clone())).collect();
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

/// Synthesize `<ind>.recOn` directly from [`RecursorInfo`].
fn build_rec_on(ind_name: &str, info: &RecursorInfo) -> DefinitionDecl {
    let rec_on_name = format!("{ind_name}.recOn");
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
    rec_call_args.extend(info.index_binders.iter().map(|(v, _)| Expr::fvar(v.clone())));
    rec_call_args.push(Expr::fvar(info.major_var.clone()));

    let call = build_app(Expr::const_(info.decl.name.clone(), rec_levels), rec_call_args);
    let value = abstract_lam_telescope(&rec_on_binders, call);

    DefinitionDecl {
        name: rec_on_name,
        ty,
        value,
        level_params: info.decl.level_params.clone(),
        mutual_decls: Vec::new(),
        is_opaque: false,
    }
}

/// Synthesize `<ind>.casesOn` directly from [`RecursorInfo`].
fn build_cases_on(ind_name: &str, info: &RecursorInfo) -> DefinitionDecl {
    let cases_on_name = format!("{ind_name}.casesOn");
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
    rec_call_args.extend(info.index_binders.iter().map(|(v, _)| Expr::fvar(v.clone())));
    rec_call_args.push(Expr::fvar(info.major_var.clone()));

    let call = build_app(Expr::const_(info.decl.name.clone(), rec_levels), rec_call_args);
    let value = abstract_lam_telescope(&cases_on_binders, call);

    DefinitionDecl {
        name: cases_on_name,
        ty,
        value,
        level_params: info.decl.level_params.clone(),
        mutual_decls: Vec::new(),
        is_opaque: false,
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
// 4. PyO3 Entry Points (`declare_*`)
// ---------------------------------------------------------------------------

/// Elaborate, kernel-validate, and atomically register an axiom into `env`.
#[pyfunction]
pub fn declare_axiom(env: &PyEnvironment, spec: &AxiomSpec) -> PyResult<()> {
    let shared = env.shared();
    let mut guard = shared
        .write()
        .map_err(|_| PyValueError::new_err("Environment write lock poisoned"))?;
    let decl = elaborate_axiom(spec);
    register_axiom(&mut guard, decl)?;
    Ok(())
}

/// Elaborate, kernel-validate, and atomically register a definition into `env`.
#[pyfunction]
pub fn declare_definition(env: &PyEnvironment, spec: &DefinitionSpec) -> PyResult<()> {
    let shared = env.shared();
    let mut guard = shared
        .write()
        .map_err(|_| PyValueError::new_err("Environment write lock poisoned"))?;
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
    let mut guard = shared
        .write()
        .map_err(|_| PyValueError::new_err("Environment write lock poisoned"))?;
    let decl = elaborate_theorem(spec);
    register_theorem(&mut guard, decl)?;
    Ok(())
}

/// Elaborate, kernel-validate, and atomically register an inductive type, its constructors,
/// its recursor (`<name>.rec`), and its eliminators (`<name>.casesOn`, `<name>.recOn`) into `env`.
#[pyfunction]
pub fn declare_inductive(env: &PyEnvironment, spec: &InductiveSpec) -> PyResult<()> {
    let shared = env.shared();
    let mut guard = shared
        .write()
        .map_err(|_| PyValueError::new_err("Environment write lock poisoned"))?;
    let (ind_decl, ctor_decls, rec_decl, aux_defs) = elaborate_inductive(&guard, spec)?;
    register_inductive(&mut guard, ind_decl, ctor_decls, rec_decl)?;
    for aux in aux_defs {
        register_definition(&mut guard, aux)?;
    }
    Ok(())
}

/// Register declaration specs and `declare_*` functions into the `poussins._core` Python module.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<AxiomSpec>()?;
    m.add_class::<DefinitionSpec>()?;
    m.add_class::<TheoremSpec>()?;
    m.add_class::<InductiveSpec>()?;
    m.add_function(wrap_pyfunction!(declare_axiom, m)?)?;
    m.add_function(wrap_pyfunction!(declare_definition, m)?)?;
    m.add_function(wrap_pyfunction!(declare_theorem, m)?)?;
    m.add_function(wrap_pyfunction!(declare_inductive, m)?)?;
    Ok(())
}
