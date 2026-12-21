"""Tactic for performing structural induction over an inductive hypothesis."""
from __future__ import annotations

from ..core import (
    ConstructorDecl,
    EConst,
    EPi,
    Expr,
    InductiveDecl,
    LocalDecl,
    ProofManager,
    app,
    const_,
    decompose_app,
    instantiate_bvar,
    instantiate_univ_level,
    lam,
    subgoal,
    subst_fvars,
    var,
    whnf,
)
from ..errors import TacticError
from .helpers import (
    catch_core_error,
    generate_local_name,
    generate_unique_name,
    head_name,
    infer_sort_level,
    require_current_goal,
    requires_active_goal,
    select_recursor,
)


@catch_core_error
@requires_active_goal
def induction(manager: ProofManager, hyp_name: str) -> None:
    """Perform structural induction on an inductive hypothesis in the current goal."""
    current_goal = require_current_goal(manager, tactic_name="induction")
    hyp_decl = next(
        (
            decl
            for decl in reversed(current_goal.local_context)
            if decl.is_hypothesis() and decl.name == hyp_name
        ),
        None,
    )
    if hyp_decl is None:
        raise TacticError(f"Unknown hypothesis '{hyp_name}'.")

    hypothesis_type = whnf(hyp_decl.ty, manager)
    ind_head_name = head_name(hypothesis_type)
    if ind_head_name is None:
        raise TacticError(
            "Induction hypothesis type must be an inductive type, "
            + f"found non-constant head: {hypothesis_type}"
        )

    env = manager.env()
    inductive_decl = env.get(ind_head_name)
    if not isinstance(inductive_decl, InductiveDecl):
        raise TacticError(f"'{ind_head_name}' is not an inductive type.")

    ctors = env.get_ctors(ind_head_name)
    if not ctors:
        raise TacticError(f"Inductive type '{ind_head_name}' has no constructors.")

    recs = env.get_recs(ind_head_name)
    if not recs:
        raise TacticError(f"Missing recursor declaration for '{ind_head_name}'.")
    elim_level = infer_sort_level(current_goal.statement, manager)
    head, _ = decompose_app(hypothesis_type)
    ind_levels = list(head.levels) if isinstance(head, EConst) else []
    recursor_decl, rec_levels = select_recursor(recs, elim_level, ind_levels)

    _, raw_hyp_args = decompose_app(hypothesis_type)
    hypothesis_args = list(raw_hyp_args)
    num_params = recursor_decl.num_params
    num_indices = recursor_decl.num_indices


    motive_var = generate_unique_name("induction.motive")
    motive_body = subst_fvars(current_goal.statement, {hyp_name: var(motive_var)})
    motive = lam([(motive_var, hypothesis_type)], motive_body)

    subgoals = []
    branch_terms: list[Expr] = []

    for ctor_decl in ctors:
        if not isinstance(ctor_decl, ConstructorDecl):
            raise TacticError(f"'{ctor_decl.name}' is not a constructor declaration.")

        used_names: set[str] = set()
        ctor_const = const_(ctor_decl.name, env=env, univ_levels=ind_levels)
        current_type = instantiate_univ_level(
            ctor_decl.ty, ctor_decl.level_params, ind_levels
        )
        branch_binders: list[tuple[str, Expr]] = []
        branch_expr: Expr = ctor_const

        while isinstance(current_type, EPi):
            arg_name = generate_local_name(
                current_type.var, current_goal, used_names=used_names
            )
            used_names.add(arg_name)
            arg_fvar = var(arg_name)
            branch_binders.append((arg_name, current_type.t))
            branch_expr = app(branch_expr, arg_fvar)
            current_type = instantiate_bvar(current_type.body, arg_fvar)

        param_subst: dict[str, Expr] = {}
        for idx in range(min(num_params, len(hypothesis_args), len(branch_binders))):
            param_subst[branch_binders[idx][0]] = hypothesis_args[idx]

        ctor_arg_binders = branch_binders[num_params:]
        if param_subst:
            branch_expr = subst_fvars(branch_expr, param_subst)

        branch_statement = subst_fvars(
            current_goal.statement, {hyp_name: branch_expr}
        )
        branch_hyp_ty = subst_fvars(hypothesis_type, param_subst)

        branch_ctx: list[LocalDecl] = []
        for decl in current_goal.local_context:
            if decl.name == hyp_name:
                branch_ctx.append(LocalDecl(hyp_name, branch_hyp_ty))
            else:
                new_ty = subst_fvars(decl.ty, {hyp_name: branch_expr})
                new_val = (
                    subst_fvars(decl.value, {hyp_name: branch_expr})
                    if decl.value is not None
                    else None
                )
                branch_ctx.append(LocalDecl(decl.name, new_ty, new_val))

        minor_binders: list[tuple[str, Expr]] = []
        for arg_name, arg_ty in ctor_arg_binders:
            spec_ty = subst_fvars(arg_ty, param_subst) if param_subst else arg_ty
            minor_binders.append((arg_name, spec_ty))
            branch_ctx.append(LocalDecl(arg_name, spec_ty))

            if head_name(spec_ty) == ind_head_name:
                ih_name = generate_local_name("ih", current_goal, used_names=used_names)
                used_names.add(ih_name)
                ih_ty = subst_fvars(
                    current_goal.statement, {hyp_name: var(arg_name)}
                )
                minor_binders.append((ih_name, ih_ty))
                branch_ctx.append(LocalDecl(ih_name, ih_ty))

        sg, mvar = subgoal(branch_statement, local_context=branch_ctx)
        subgoals.append(sg)
        branch_terms.append(lam(minor_binders, mvar))

    rec_const = const_(recursor_decl.name, env=env, univ_levels=rec_levels)
    param_args = hypothesis_args[:num_params]
    index_args = hypothesis_args[num_params : num_params + num_indices]

    assignment = app(
        rec_const,
        *param_args,
        motive,
        *branch_terms,
        *index_args,
        var(hyp_name),
    )
    manager.refine_goal(assignment, subgoals)
