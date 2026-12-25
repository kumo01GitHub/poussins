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
from .elimination import build_motive, cleanup_branch
from .helpers import (
    catch_core_error,
    generate_local_name,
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

    # Constructor-less inductives (Empty, False) are the vacuous case:
    # the recursor application below simply has zero minor premises.
    ctors = env.get_ctors(ind_head_name)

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

    # Minor premise structure comes from the recursor type: binders are
    # params, motive, then one minor premise per constructor. Each minor
    # premise binds the constructor fields first, then one induction
    # hypothesis per recursive field. Reading it from the recursor (rather
    # than matching field type head names) keeps e.g. `List (List Nat)`
    # from giving the head argument a spurious hypothesis.
    recursor_ty = instantiate_univ_level(
        recursor_decl.ty, recursor_decl.level_params, rec_levels
    )
    recursor_binders: list[tuple[str, Expr]] = []
    current_recursor_ty = recursor_ty
    while isinstance(current_recursor_ty, EPi) and len(recursor_binders) < (
        num_params + 1 + recursor_decl.num_minors
    ):
        recursor_binders.append((current_recursor_ty.var, current_recursor_ty.t))
        current_recursor_ty = instantiate_bvar(
            current_recursor_ty.body, var(current_recursor_ty.var)
        )
    param_binder_names = [name for name, _ in recursor_binders[:num_params]]
    motive_binder_name = recursor_binders[num_params][0]
    minor_tys = [
        ty for _, ty in recursor_binders[num_params + 1 : num_params + 1 + len(ctors)]
    ]

    params = hypothesis_args[:num_params]
    indices = hypothesis_args[num_params : num_params + num_indices]
    motive_plan = build_motive(
        manager=manager,
        statement=current_goal.statement,
        local_context=current_goal.local_context,
        hyp_name=hyp_name,
        head_name=ind_head_name,
        head_levels=ind_levels,
        params=params,
        indices=indices,
        recursor_decl=recursor_decl,
        rec_levels=rec_levels,
    )
    motive = motive_plan.motive

    subgoals = []
    branch_terms: list[Expr] = []

    for ctor_index, ctor_decl in enumerate(ctors):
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

        # Constructor indices from the constructor type's result.
        result_ty = instantiate_univ_level(
            ctor_decl.ty, ctor_decl.level_params, ind_levels
        )
        for b_name, _ in branch_binders:
            if isinstance(result_ty, EPi):
                result_ty = instantiate_bvar(result_ty.body, var(b_name))
        _, result_args = decompose_app(result_ty)
        ctor_indices = [
            subst_fvars(arg, param_subst)
            for arg in result_args[num_params : num_params + num_indices]
        ]

        dep_binders = motive_plan.dep_branch_binders(ctor_indices, branch_expr)
        dep_tys = dict(dep_binders)
        branch_statement = motive_plan.branch_statement(ctor_indices, branch_expr)

        branch_ctx: list[LocalDecl] = []
        for decl in current_goal.local_context:
            if decl.name in dep_tys:
                branch_ctx.append(LocalDecl(decl.name, dep_tys[decl.name]))
            else:
                branch_ctx.append(decl)

        minor_raw_binders: list[tuple[str, Expr]] = []
        current_minor_ty = minor_tys[ctor_index]
        while isinstance(current_minor_ty, EPi):
            minor_raw_binders.append((current_minor_ty.var, current_minor_ty.t))
            current_minor_ty = instantiate_bvar(
                current_minor_ty.body, var(current_minor_ty.var)
            )
        field_raw_binders = minor_raw_binders[: len(ctor_arg_binders)]
        ih_raw_binders = minor_raw_binders[len(ctor_arg_binders) :]

        minor_subst: dict[str, Expr] = {
            name: hypothesis_args[idx]
            for idx, name in enumerate(param_binder_names)
            if idx < len(hypothesis_args)
        }
        minor_subst[motive_binder_name] = motive
        for (raw_name, _), (arg_name, _) in zip(
            field_raw_binders, ctor_arg_binders, strict=True
        ):
            minor_subst[raw_name] = var(arg_name)

        field_binders: list[tuple[str, Expr]] = []
        for arg_name, arg_ty in ctor_arg_binders:
            spec_ty = subst_fvars(arg_ty, param_subst) if param_subst else arg_ty
            field_binders.append((arg_name, spec_ty))
            branch_ctx.append(LocalDecl(arg_name, spec_ty))

        ih_binders: list[tuple[str, Expr]] = []
        for _, ih_raw_ty in ih_raw_binders:
            ih_name = generate_local_name("ih", current_goal, used_names=used_names)
            used_names.add(ih_name)
            ih_ty = whnf(subst_fvars(ih_raw_ty, minor_subst), manager)
            ih_binders.append((ih_name, ih_ty))
            branch_ctx.append(LocalDecl(ih_name, ih_ty))

        used_eq_names = {decl.name for decl in branch_ctx} | used_names
        eqs = motive_plan.branch_eqs(manager, ctor_indices, used_eq_names)
        eq_binders = [(eq.name, eq.ty(manager)) for eq in eqs]
        cleanup = cleanup_branch(
            manager=manager,
            statement=branch_statement,
            local_context=branch_ctx,
            binders=[*field_binders, *ih_binders, *dep_binders],
            eqs=eqs,
            hyp_name=hyp_name,
            elim_level=elim_level,
        )
        minor_binders = [*field_binders, *ih_binders, *dep_binders, *eq_binders]
        if cleanup.impossible:
            branch_terms.append(lam(minor_binders, cleanup.wrap(var(hyp_name))))
            continue
        sg, mvar = subgoal(cleanup.statement, local_context=cleanup.local_context)
        subgoals.append(sg)
        branch_terms.append(lam(minor_binders, cleanup.wrap(mvar)))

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
    final_args = motive_plan.final_args(manager, indices)
    if final_args:
        assignment = app(assignment, *final_args)
    manager.refine_goal(assignment, subgoals)
