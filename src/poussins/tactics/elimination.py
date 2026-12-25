"""Shared motive construction and index-equation cleanup for elimination.

`cases` and `induction` both eliminate a hypothesis whose type may be an
indexed inductive family.  The motive built here binds the indices and the
major premise, abstracts occurrences of the original index expressions and
of the hypothesis in the goal, and reverts hypotheses that depend on the
hypothesis or on a generalized index variable.  For a non-variable index
the motive additionally takes an equation between the branch index and the
original index; branch cleanup then substitutes variables where an equation
determines them, injects constructor equations, discards branches whose
equation equates distinct constructors, and leaves unsolvable equations as
hypotheses in the branch context.
"""

from __future__ import annotations

from collections.abc import Callable, Sequence
from dataclasses import dataclass

from ..core import (
    SORT_PROP,
    ConstructorDecl,
    EConst,
    EFVar,
    EPi,
    Expr,
    Goal,
    InductiveDecl,
    LocalDecl,
    ProofManager,
    RecursorDecl,
    UnivLevel,
    app,
    collect_fvar_names,
    const_,
    decompose_app,
    instantiate_bvar,
    instantiate_univ_level,
    is_def_eq,
    lam,
    pi,
    subst_expr,
    subst_fvars,
    univ_level,
    var,
    whnf,
)
from ..errors import TacticError
from ..library import EQ_SPEC, FALSE_SPEC, TRUE_SPEC
from .helpers import (
    generate_local_name,
    generate_unique_name,
    infer_sort_level,
    is_zero_level,
    select_recursor,
)

Binder = tuple[str, Expr]


@dataclass(frozen=True)
class _EqSpec:
    """An index equation the motive takes as an argument."""

    position: int
    index_ty: Expr
    original: Expr
    level: UnivLevel


@dataclass(frozen=True)
class MotivePlan:
    """Motive and the arguments it must be applied to after elimination."""

    motive: Expr
    index_binders: list[Binder]
    major_name: str
    dep_names: list[str]
    dep_binders_motive: list[Binder]
    eq_specs: list[_EqSpec]
    eq_binders_motive: list[Binder]
    statement_abs: Expr
    dep_tys_abs: list[Expr]

    def _branch_subst(
        self, ctor_indices: Sequence[Expr], ctor_pattern: Expr
    ) -> dict[str, Expr]:
        subst = {self.major_name: ctor_pattern}
        for (idx_name, _), ctor_idx in zip(
            self.index_binders, ctor_indices, strict=False
        ):
            subst[idx_name] = ctor_idx
        return subst

    def dep_branch_binders(
        self, ctor_indices: Sequence[Expr], ctor_pattern: Expr
    ) -> list[Binder]:
        """Reverted dependency binders at the branch index."""
        subst = self._branch_subst(ctor_indices, ctor_pattern)
        return [
            (name, subst_fvars(ty, subst))
            for name, ty in zip(self.dep_names, self.dep_tys_abs, strict=True)
        ]

    def branch_statement(
        self, ctor_indices: Sequence[Expr], ctor_pattern: Expr
    ) -> Expr:
        """Goal statement at the branch index and constructor pattern."""
        return subst_fvars(
            self.statement_abs, self._branch_subst(ctor_indices, ctor_pattern)
        )

    def _index_ty_at(self, spec: _EqSpec, indices: Sequence[Expr]) -> Expr:
        return subst_fvars(
            spec.index_ty,
            {
                name: indices[pos]
                for pos, (name, _) in enumerate(self.index_binders)
                if pos < len(indices)
            },
        )

    def branch_eqs(
        self, ctor_indices: Sequence[Expr], used_names: set[str]
    ) -> list[_EqHyp]:
        """Index equations for a branch, named for the branch context."""
        eqs: list[_EqHyp] = []
        for spec in self.eq_specs:
            name = generate_local_name("heq", None, used_names=used_names)
            used_names.add(name)
            eqs.append(
                _EqHyp(
                    name=name,
                    index_ty=self._index_ty_at(spec, ctor_indices),
                    lhs=ctor_indices[spec.position],
                    rhs=spec.original,
                    proof=var(name),
                    level=spec.level,
                )
            )
        return eqs

    def final_args(self, manager: ProofManager, indices: Sequence[Expr]) -> list[Expr]:
        """Arguments applying the motive result to deps and reflexivity proofs."""
        args: list[Expr] = [var(name) for name in self.dep_names]
        for spec in self.eq_specs:
            refl = const_(
                EQ_SPEC.constructors[0][0],
                env=manager.env(),
                univ_levels=[spec.level],
            )
            args.append(app(refl, self._index_ty_at(spec, indices), spec.original))
        return args


def _abstract(
    expr: Expr,
    hyp_name: str,
    major_name: str,
    indices: Sequence[Expr],
    index_binders: Sequence[Binder],
) -> Expr:
    out = subst_fvars(expr, {hyp_name: var(major_name)})
    for original, (idx_name, _) in zip(indices, index_binders, strict=False):
        out = subst_expr(out, original, var(idx_name))
    return out


def _index_binder_types(
    recursor_decl: RecursorDecl,
    rec_levels: Sequence[UnivLevel],
    params: Sequence[Expr],
) -> list[Binder]:
    """Index binders of the recursor motive, parameters instantiated."""
    rec_ty = instantiate_univ_level(
        recursor_decl.ty, recursor_decl.level_params, list(rec_levels)
    )
    opened = rec_ty
    for pos in range(recursor_decl.num_params):
        if isinstance(opened, EPi):
            replacement = params[pos] if pos < len(params) else var(opened.var)
            opened = instantiate_bvar(opened.body, replacement)
    binders: list[Binder] = []
    if isinstance(opened, EPi):
        motive_pi = opened.t
        for _ in range(recursor_decl.num_indices):
            if isinstance(motive_pi, EPi):
                name = generate_unique_name("elim.idx")
                binders.append((name, motive_pi.t))
                motive_pi = instantiate_bvar(motive_pi.body, var(name))
    return binders


def build_motive(
    manager: ProofManager,
    statement: Expr,
    local_context: Sequence[LocalDecl],
    hyp_name: str,
    head_name: str,
    head_levels: Sequence[UnivLevel],
    params: Sequence[Expr],
    indices: Sequence[Expr],
    elim_level: UnivLevel,
) -> MotivePlan:
    """Build the elimination motive over indices, major premise, deps, equations."""
    recs = manager.env().get_recs(head_name)
    if not recs:
        raise TacticError(f"Missing recursor declaration for '{head_name}'.")
    recursor_decl, rec_levels = select_recursor(recs, elim_level, list(head_levels))
    index_binders = _index_binder_types(recursor_decl, rec_levels, params)
    major_name = generate_unique_name("elim.x")
    major_ty = app(
        const_(head_name, univ_levels=list(head_levels)),
        *params,
        *(var(name) for name, _ in index_binders),
    )

    # Hypotheses depending on the eliminated hypothesis, on a generalized
    # index variable, or on another such hypothesis are reverted into the
    # motive so branch contexts can present them at the branch index.
    index_var_names = {idx.name for idx in indices if isinstance(idx, EFVar)}
    dep_names_set: set[str] = set()
    changed = True
    while changed:
        changed = False
        for decl in local_context:
            if decl.name == hyp_name or decl.name in dep_names_set:
                continue
            mentioned = collect_fvar_names(decl.ty)
            if decl.value is not None:
                mentioned |= collect_fvar_names(decl.value)
            if mentioned & ({hyp_name} | index_var_names | dep_names_set):
                dep_names_set.add(decl.name)
                changed = True
    dep_decls = [decl for decl in local_context if decl.name in dep_names_set]
    dep_names = [decl.name for decl in dep_decls]
    dep_tys_abs = [
        _abstract(decl.ty, hyp_name, major_name, indices, index_binders)
        for decl in dep_decls
    ]
    dep_binders_motive = list(zip(dep_names, dep_tys_abs, strict=True))
    statement_abs = _abstract(statement, hyp_name, major_name, indices, index_binders)

    # Equations are taken for non-variable indices whose type does not
    # mention an earlier index binder.  A variable index is substituted by
    # the branch index through the abstraction above, and a dependent index
    # type would need the equation transported along earlier equations.
    eq_specs: list[_EqSpec] = []
    eq_binders_motive: list[Binder] = []
    earlier_idx_names: set[str] = set()
    for pos, ((idx_name, idx_ty), original) in enumerate(
        zip(index_binders, indices, strict=False)
    ):
        if not isinstance(original, EFVar) and not (
            collect_fvar_names(idx_ty) & earlier_idx_names
        ):
            level = infer_sort_level(
                subst_fvars(
                    idx_ty,
                    {
                        name: indices[p]
                        for p, (name, _) in enumerate(index_binders)
                        if p < len(indices)
                    },
                ),
                manager,
            )
            eq_specs.append(
                _EqSpec(
                    position=pos,
                    index_ty=idx_ty,
                    original=original,
                    level=level,
                )
            )
            eq_ty = app(
                const_(EQ_SPEC.name, env=manager.env(), univ_levels=[level]),
                idx_ty,
                var(idx_name),
                original,
            )
            eq_binders_motive.append((generate_unique_name("elim.heq"), eq_ty))
        earlier_idx_names.add(idx_name)

    body = statement_abs
    inner_binders = dep_binders_motive + eq_binders_motive
    if inner_binders:
        body = pi(inner_binders, body)
    motive = lam([*index_binders, (major_name, major_ty)], body)
    return MotivePlan(
        motive=motive,
        index_binders=index_binders,
        major_name=major_name,
        dep_names=dep_names,
        dep_binders_motive=dep_binders_motive,
        eq_specs=eq_specs,
        eq_binders_motive=eq_binders_motive,
        statement_abs=statement_abs,
        dep_tys_abs=dep_tys_abs,
    )


def constructor_branch(
    constructor_decl: ConstructorDecl,
    head_levels: Sequence[UnivLevel],
    params: Sequence[Expr],
    num_params: int,
    num_indices: int,
    used_names: set[str],
    goal: Goal | None = None,
    names: Sequence[str] = (),
) -> tuple[Expr, list[Binder], list[Expr]]:
    """Build the constructor pattern, field binders, and indices for a branch.

    Field binders are named from the constructor's binder names, avoiding
    `used_names` (and the goal context when given); `names`, when given,
    rename the last field binders.  Parameters are substituted throughout.
    """
    ctor_ty = instantiate_univ_level(
        constructor_decl.ty, constructor_decl.level_params, list(head_levels)
    )
    pattern: Expr = const_(constructor_decl.name, univ_levels=list(head_levels))
    branch_binders: list[Binder] = []
    local_used = set(used_names)
    current_type = ctor_ty
    while isinstance(current_type, EPi):
        var_name = generate_local_name(current_type.var, goal, used_names=local_used)
        local_used.add(var_name)
        branch_binders.append((var_name, current_type.t))
        pattern = app(pattern, var(var_name))
        current_type = instantiate_bvar(current_type.body, var(var_name))

    rename: dict[str, Expr] = {
        branch_binders[idx][0]: params[idx]
        for idx in range(min(num_params, len(params), len(branch_binders)))
    }
    field_binders = list(branch_binders[num_params:])
    if len(names) > len(field_binders):
        raise TacticError("Too many branch names for constructor pattern.")
    if names:
        offset = len(field_binders) - len(names)
        for i, new_name in enumerate(names):
            old_name, old_type = field_binders[offset + i]
            field_binders[offset + i] = (new_name, old_type)
            rename[old_name] = var(new_name)

    pattern = subst_fvars(pattern, rename)
    field_binders = [(name, subst_fvars(ty, rename)) for name, ty in field_binders]
    # Constructor indices from the constructor type's result.
    _, result_args = decompose_app(current_type)
    ctor_indices = [
        subst_fvars(arg, rename)
        for arg in result_args[num_params : num_params + num_indices]
    ]
    return pattern, field_binders, ctor_indices


def present_deps(
    local_context: Sequence[LocalDecl], dep_binders: Sequence[Binder]
) -> list[LocalDecl]:
    """Local context with reverted dependencies presented at the branch index."""
    dep_tys = dict(dep_binders)
    return [
        LocalDecl(decl.name, dep_tys[decl.name]) if decl.name in dep_tys else decl
        for decl in local_context
    ]


@dataclass
class _EqHyp:
    name: str
    index_ty: Expr
    lhs: Expr
    rhs: Expr
    proof: Expr
    level: UnivLevel
    injected: bool = False
    derived: bool = False

    def ty(self, manager: ProofManager) -> Expr:
        return app(
            const_(EQ_SPEC.name, env=manager.env(), univ_levels=[self.level]),
            self.index_ty,
            self.lhs,
            self.rhs,
        )


@dataclass
class CleanupResult:
    """Cleaned branch goal and the proof transform back to the minor body."""

    statement: Expr
    local_context: list[LocalDecl]
    # Transform a proof of the cleaned branch goal into a proof of the
    # branch minor premise body.  When the branch is impossible the
    # transform ignores its argument.
    wrap: Callable[[Expr], Expr]
    impossible: bool


def _eq_rec_app(
    manager: ProofManager,
    index_ty: Expr,
    base: Expr,
    motive: Expr,
    minor: Expr,
    target: Expr,
    proof: Expr,
    elim_level: UnivLevel,
    level: UnivLevel,
) -> Expr:
    env = manager.env()
    recs = env.get_recs(EQ_SPEC.name)
    if not recs:
        raise TacticError(f"Missing recursor for '{EQ_SPEC.name}'.")
    rec_decl, rec_levels = select_recursor(recs, elim_level, [level])
    rec_const = const_(rec_decl.name, env=env, univ_levels=rec_levels)
    return app(rec_const, index_ty, base, motive, minor, target, proof)


def _false_elim(
    manager: ProofManager,
    false_proof: Expr,
    target: Expr,
    elim_level: UnivLevel,
) -> Expr:
    env = manager.env()
    recs = env.get_recs(FALSE_SPEC.name)
    if not recs:
        raise TacticError(f"Missing recursor for '{FALSE_SPEC.name}'.")
    rec_decl, rec_levels = select_recursor(recs, elim_level, [])
    rec_const = const_(rec_decl.name, env=env, univ_levels=rec_levels)
    motive = lam([("_", const_(FALSE_SPEC.name, env=env))], target)
    return app(rec_const, motive, false_proof)


def _cases_on_app(
    manager: ProofManager,
    inductive_decl: InductiveDecl,
    head_levels: Sequence[UnivLevel],
    params: Sequence[Expr],
    motive: Expr,
    indices: Sequence[Expr],
    major: Expr,
    minors: Sequence[Expr],
    elim_level: UnivLevel,
) -> Expr | None:
    env = manager.env()
    if is_zero_level(elim_level) and inductive_decl.ind_cases_on_name is not None:
        name = inductive_decl.ind_cases_on_name
    else:
        name = inductive_decl.cases_on_name
    if name is None:
        return None
    decl = env.get(name)
    if decl is None or not hasattr(decl, "level_params"):
        return None
    if len(decl.level_params) == len(head_levels) + 1:
        levels = [*head_levels, elim_level]
    else:
        levels = list(head_levels)
    return app(
        const_(name, env=env, univ_levels=levels),
        *params,
        motive,
        *indices,
        major,
        *minors,
    )


def _ctor_fields(
    manager: ProofManager,
    ctor_name: str,
    head_levels: Sequence[UnivLevel],
    params: Sequence[Expr],
    num_params: int,
) -> list[Binder] | None:
    """Field binders of a constructor, parameters substituted."""
    ctor_decl = manager.env().get(ctor_name)
    if ctor_decl is None or not hasattr(ctor_decl, "ty"):
        return None
    ctor_ty = instantiate_univ_level(
        ctor_decl.ty, ctor_decl.level_params, list(head_levels)
    )
    binders: list[Binder] = []
    current = ctor_ty
    while isinstance(current, EPi):
        name = generate_unique_name("elim.field")
        binders.append((name, current.t))
        current = instantiate_bvar(current.body, var(name))
    rename = {
        binders[pos][0]: params[pos]
        for pos in range(min(num_params, len(params), len(binders)))
    }
    return [(name, subst_fvars(ty, rename)) for name, ty in binders[num_params:]]


def _index_inductive(
    manager: ProofManager, index_ty: Expr
) -> tuple[InductiveDecl, list[UnivLevel], list[Expr], list[Expr]] | None:
    head, args = decompose_app(whnf(index_ty, manager))
    if not isinstance(head, EConst):
        return None
    decl = manager.env().get(head.name)
    if not isinstance(decl, InductiveDecl):
        return None
    return decl, list(head.levels), args[: decl.num_params], args[decl.num_params :]


def _constant_motive(
    manager: ProofManager,
    decl: InductiveDecl,
    levels: Sequence[UnivLevel],
    params: Sequence[Expr],
    result_ty: Expr,
) -> Expr | None:
    """Motive over an inductive family returning a constant type."""
    recs = manager.env().get_recs(decl.name)
    if not recs:
        return None
    rec_decl = recs[0]
    rec_levels = list(levels)
    if len(rec_decl.level_params) == len(levels) + 1:
        rec_levels = [*levels, infer_sort_level(result_ty, manager)]
    index_binders = _index_binder_types(rec_decl, rec_levels, params)
    major_name = generate_unique_name("elim.x")
    major_ty = app(
        const_(decl.name, univ_levels=list(levels)),
        *params,
        *(var(name) for name, _ in index_binders),
    )
    return lam([*index_binders, (major_name, major_ty)], result_ty)


def _discriminate(
    manager: ProofManager, eq: _EqHyp, target: Expr, elim_level: UnivLevel
) -> Expr | None:
    """Proof of `target` from an equation between distinct constructors."""
    env = manager.env()
    if env.get(TRUE_SPEC.name) is None or env.get(FALSE_SPEC.name) is None:
        return None
    info = _index_inductive(manager, eq.index_ty)
    if info is None:
        return None
    decl, levels, params, indices = info
    lhs_head, _ = decompose_app(whnf(eq.lhs, manager))
    rhs_head, _ = decompose_app(whnf(eq.rhs, manager))
    if not isinstance(lhs_head, EConst) or not isinstance(rhs_head, EConst):
        return None
    ctor_names = [c.name for c in env.get_ctors(decl.name)]
    if lhs_head.name not in ctor_names or rhs_head.name not in ctor_names:
        return None
    if lhs_head.name == rhs_head.name:
        return None
    motive = _constant_motive(manager, decl, levels, params, SORT_PROP)
    if motive is None:
        return None
    minors: list[Expr] = []
    for ctor_name in ctor_names:
        fields = _ctor_fields(manager, ctor_name, levels, params, decl.num_params)
        if fields is None:
            return None
        result = const_(
            TRUE_SPEC.name if ctor_name == lhs_head.name else FALSE_SPEC.name,
            env=env,
        )
        minors.append(lam(fields, result) if fields else result)

    def predicate(value: Expr) -> Expr | None:
        return _cases_on_app(
            manager,
            decl,
            levels,
            params,
            motive,
            indices,
            value,
            minors,
            univ_level(1),
        )

    pred_lhs = predicate(eq.lhs)
    if pred_lhs is None:
        return None
    y_name = generate_unique_name("elim.y")
    h_name = generate_unique_name("elim.h")
    eq_motive = lam(
        [
            (y_name, eq.index_ty),
            (
                h_name,
                app(
                    const_(EQ_SPEC.name, env=env, univ_levels=[eq.level]),
                    eq.index_ty,
                    eq.lhs,
                    var(y_name),
                ),
            ),
        ],
        predicate(var(y_name)) or SORT_PROP,
    )
    true_intro = const_(TRUE_SPEC.constructors[0][0], env=env)
    false_proof = _eq_rec_app(
        manager,
        eq.index_ty,
        eq.lhs,
        eq_motive,
        true_intro,
        eq.rhs,
        eq.proof,
        univ_level(0),
        eq.level,
    )
    return _false_elim(manager, false_proof, target, elim_level)


def _inject(
    manager: ProofManager, eq: _EqHyp, used_names: set[str]
) -> list[_EqHyp] | None:
    """Field equations derived from an equation between same constructors.

    Only fields whose type mentions no constructor field are derived; their
    projection is defined by case analysis with the left field as the
    default value at other constructors.
    """
    env = manager.env()
    info = _index_inductive(manager, eq.index_ty)
    if info is None:
        return None
    decl, levels, params, indices = info
    lhs_head, lhs_args = decompose_app(whnf(eq.lhs, manager))
    rhs_head, rhs_args = decompose_app(whnf(eq.rhs, manager))
    if not isinstance(lhs_head, EConst) or not isinstance(rhs_head, EConst):
        return None
    ctor_names = [c.name for c in env.get_ctors(decl.name)]
    if lhs_head.name != rhs_head.name or lhs_head.name not in ctor_names:
        return None
    num_params = decl.num_params
    lhs_fields = lhs_args[num_params:]
    rhs_fields = rhs_args[num_params:]
    fields = _ctor_fields(manager, lhs_head.name, levels, params, num_params)
    if fields is None or len(fields) != len(lhs_fields):
        return None
    lhs_field_vars = {arg.name for arg in lhs_fields if isinstance(arg, EFVar)}
    derived: list[_EqHyp] = []
    for pos, ((_, field_ty), lhs_field, rhs_field) in enumerate(
        zip(fields, lhs_fields, rhs_fields, strict=True)
    ):
        # Field type with earlier left fields substituted.
        subst = {fields[p][0]: lhs_fields[p] for p in range(pos)}
        field_ty_at = subst_fvars(field_ty, subst)
        if collect_fvar_names(field_ty_at) & lhs_field_vars:
            continue
        if collect_fvar_names(field_ty_at) & {name for name, _ in fields}:
            continue
        motive = _constant_motive(manager, decl, levels, params, field_ty_at)
        if motive is None:
            continue
        minors: list[Expr] = []
        ok = True
        for ctor_name in ctor_names:
            ctor_fields = _ctor_fields(manager, ctor_name, levels, params, num_params)
            if ctor_fields is None:
                ok = False
                break
            result = (
                var(ctor_fields[pos][0])
                if ctor_name == lhs_head.name and pos < len(ctor_fields)
                else lhs_field
            )
            minors.append(lam(ctor_fields, result) if ctor_fields else result)
        if not ok:
            continue

        def projection(
            value: Expr,
            _motive: Expr = motive,
            _minors: tuple[Expr, ...] = tuple(minors),
            _field_ty: Expr = field_ty_at,
        ) -> Expr | None:
            return _cases_on_app(
                manager,
                decl,
                levels,
                params,
                _motive,
                indices,
                value,
                _minors,
                infer_sort_level(_field_ty, manager),
            )

        proj_lhs = projection(eq.lhs)
        if proj_lhs is None:
            continue
        y_name = generate_unique_name("elim.y")
        h_name = generate_unique_name("elim.h")
        eq_level = infer_sort_level(field_ty_at, manager)
        eq_const = const_(EQ_SPEC.name, env=env, univ_levels=[eq_level])
        eq_motive = lam(
            [
                (y_name, eq.index_ty),
                (
                    h_name,
                    app(
                        const_(EQ_SPEC.name, env=env, univ_levels=[eq.level]),
                        eq.index_ty,
                        eq.lhs,
                        var(y_name),
                    ),
                ),
            ],
            app(eq_const, field_ty_at, proj_lhs, projection(var(y_name)) or lhs_field),
        )
        refl = const_(EQ_SPEC.constructors[0][0], env=env, univ_levels=[eq_level])
        proof = _eq_rec_app(
            manager,
            eq.index_ty,
            eq.lhs,
            eq_motive,
            app(refl, field_ty_at, proj_lhs),
            eq.rhs,
            eq.proof,
            univ_level(0),
            eq.level,
        )
        name = generate_local_name("heq", None, used_names=used_names)
        used_names.add(name)
        derived.append(
            _EqHyp(
                name=name,
                index_ty=field_ty_at,
                lhs=lhs_field,
                rhs=rhs_field,
                proof=proof,
                level=eq_level,
                injected=True,
                derived=True,
            )
        )
    return derived or None


def cleanup_branch(
    manager: ProofManager,
    statement: Expr,
    local_context: Sequence[LocalDecl],
    binders: Sequence[Binder],
    eqs: Sequence[_EqHyp],
    hyp_name: str,
    elim_level: UnivLevel,
) -> CleanupResult:
    """Clean index equations in a branch goal.

    `binders` are the branch binders presented in the context (fields,
    induction hypotheses, reverted dependencies) in minor-premise order.
    Equations that determine a presented variable substitute it, equations
    between distinct constructors close the branch, and the rest remain as
    hypotheses appended to the context.
    """
    state_statement = statement
    state_context = list(local_context)
    state_binders: list[Binder] = list(binders)
    queue: list[_EqHyp] = list(eqs)
    kept: list[_EqHyp] = []
    transforms: list[Callable[[Expr], Expr]] = []
    impossible_body: Expr | None = None

    def presented_names() -> set[str]:
        return {name for name, _ in state_binders} | {
            decl.name for decl in state_context
        }

    def apply_subst(eq: _EqHyp, var_name: str, expr: Expr, proof: Expr) -> None:
        nonlocal state_statement, state_context, state_binders
        # Family: presented binders and remaining equations whose type
        # mentions the substituted variable.  Their cleaned types are what
        # the branch context shows; the transport motive rebinds them.
        # Binders occurring in the statement are also rebound so the
        # branch goal's free variables resolve to the cleaned binders.
        statement_vars = collect_fvar_names(state_statement)
        family: list[Binder] = [
            (name, ty)
            for name, ty in state_binders
            if name != var_name
            and (var_name in collect_fvar_names(ty) or name in statement_vars)
        ]
        presented = {name for name, _ in state_binders}
        family.extend(
            (decl.name, decl.ty)
            for decl in state_context
            if decl.name != var_name
            and decl.name not in presented
            and decl.name in statement_vars
        )
        family_eqs = [
            other
            for other in queue + kept
            if other is not eq
            and not other.derived
            and not other.injected
            and var_name in collect_fvar_names(other.ty(manager))
        ]
        family_all = family + [(other.name, other.ty(manager)) for other in family_eqs]
        y_name = generate_unique_name("elim.y")
        h_name = generate_unique_name("elim.h")
        # proof : Eq A var expr or Eq A expr var; transport from expr to var.
        if isinstance(eq.lhs, EFVar) and eq.lhs.name == var_name:
            # Eq A var expr; need Eq A expr var for the recursor major.
            symm = const_(
                "Eq.symm",
                env=manager.env(),
                univ_levels=[eq.level],
            )
            major = app(symm, eq.index_ty, var(var_name), expr, proof)
        else:
            major = proof
        # Family binders in the motive get fresh names so they do not
        # shadow the minor-premise binders of the same name during
        # elaboration; the minor lambda below keeps the branch names.
        fresh_names = {
            name: generate_unique_name("elim.family") for name, _ in family_all
        }
        motive_binders = [
            (
                fresh_names[name],
                subst_fvars(
                    subst_fvars(ty, {var_name: var(y_name)}),
                    {n: var(fresh_names[n]) for n, _ in family_all},
                ),
            )
            for name, ty in family_all
        ]
        motive_statement = subst_fvars(
            subst_fvars(state_statement, {var_name: var(y_name)}),
            {n: var(fresh_names[n]) for n, _ in family_all},
        )
        motive_body = (
            pi(motive_binders, motive_statement) if motive_binders else motive_statement
        )
        eq_motive = lam(
            [
                (y_name, eq.index_ty),
                (
                    h_name,
                    app(
                        const_(
                            EQ_SPEC.name,
                            env=manager.env(),
                            univ_levels=[eq.level],
                        ),
                        eq.index_ty,
                        expr,
                        var(y_name),
                    ),
                ),
            ],
            motive_body,
        )
        cleaned_family = [
            (name, subst_fvars(ty, {var_name: expr})) for name, ty in family_all
        ]
        family_names = [name for name, _ in family_all]

        def transform(body: Expr) -> Expr:
            minor = lam(cleaned_family, body) if cleaned_family else body
            transported = _eq_rec_app(
                manager,
                eq.index_ty,
                expr,
                eq_motive,
                minor,
                var(var_name),
                major,
                elim_level,
                eq.level,
            )
            if family_names:
                return app(transported, *(var(name) for name in family_names))
            return transported

        transforms.append(transform)
        subst = {var_name: expr}
        state_statement = subst_fvars(state_statement, subst)
        state_binders = [
            (name, subst_fvars(ty, subst))
            for name, ty in state_binders
            if name != var_name
        ]
        state_context = [
            LocalDecl(
                decl.name,
                subst_fvars(decl.ty, subst),
                subst_fvars(decl.value, subst) if decl.value is not None else None,
            )
            for decl in state_context
            if decl.name != var_name
        ]
        for other in queue + kept:
            if other is not eq:
                other.lhs = subst_fvars(other.lhs, subst)
                other.rhs = subst_fvars(other.rhs, subst)
                other.index_ty = subst_fvars(other.index_ty, subst)

    used_names = presented_names() | {eq.name for eq in queue}
    progress = True
    while queue and impossible_body is None and progress:
        progress = False
        eq = queue.pop(0)
        if is_def_eq(eq.lhs, eq.rhs, manager):
            progress = True
            continue
        discriminated = _discriminate(manager, eq, state_statement, elim_level)
        if discriminated is not None:
            impossible_body = discriminated
            break
        # Substitute a presented variable determined by the equation.
        substituted = False
        for side, other in ((eq.lhs, eq.rhs), (eq.rhs, eq.lhs)):
            if (
                isinstance(side, EFVar)
                and side.name != hyp_name
                and side.name in presented_names()
                and side.name not in collect_fvar_names(other)
            ):
                apply_subst(eq, side.name, other, eq.proof)
                substituted = True
                progress = True
                break
        if substituted:
            # Earlier kept equations may now be solvable.
            queue = kept + queue
            kept = []
            continue
        if not eq.injected:
            derived = _inject(manager, eq, used_names)
            if derived:
                queue = derived + [eq] + queue
                # Mark the original so it is not injected again; after the
                # derived substitutions it is dropped if it becomes
                # definitional, and kept otherwise.
                eq.injected = True
                progress = True
                continue
        if not eq.derived:
            kept.append(eq)
        else:
            # An unsolvable derived equation is dropped; the original
            # constructor equation remains in the queue and carries the
            # same information.
            progress = True

    if impossible_body is not None:
        body_override = impossible_body

        def wrap_impossible(body: Expr, _override: Expr = body_override) -> Expr:
            result = _override
            for transform in reversed(transforms):
                result = transform(result)
            return result

        return CleanupResult(
            statement=state_statement,
            local_context=state_context,
            wrap=wrap_impossible,
            impossible=True,
        )

    final_context = state_context + [LocalDecl(eq.name, eq.ty(manager)) for eq in kept]

    def wrap_normal(body: Expr) -> Expr:
        result = body
        for transform in reversed(transforms):
            result = transform(result)
        return result

    return CleanupResult(
        statement=state_statement,
        local_context=final_context,
        wrap=wrap_normal,
        impossible=False,
    )
