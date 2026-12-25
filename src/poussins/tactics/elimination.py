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

This module holds the tactic-level decisions (which hypotheses revert,
which equations are taken, how cleanup proceeds).  The generic term
construction behind it -- motive index binders, discrimination, injection,
and transport along an equation -- lives in the Rust elaborator
calculation layer, generic over the families involved; the equality and
true/false families are named here, by the caller.
"""

from __future__ import annotations

from collections.abc import Callable, Sequence
from dataclasses import dataclass

from ..core import (
    ConstructorDecl,
    EFVar,
    EPi,
    Expr,
    Goal,
    LocalDecl,
    ProofManager,
    UnivLevel,
    app,
    collect_fvar_names,
    const_,
    decompose_app,
    discriminate_equality,
    inject_equality,
    instantiate_bvar,
    instantiate_univ_level,
    is_def_eq,
    lam,
    motive_index_binders,
    pi,
    subst_expr,
    subst_fvars,
    transport_equality,
    var,
)
from ..errors import TacticError
from ..library import EQ_SPEC, FALSE_SPEC, TRUE_SPEC
from .helpers import generate_local_name, generate_unique_name, infer_sort_level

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
    opened = motive_index_binders(
        manager, head_name, elim_level, list(head_levels), list(params)
    )
    if opened is None:
        raise TacticError(f"Missing recursor declaration for '{head_name}'.")
    index_binders, major_ty = opened
    major_name = generate_unique_name("elim.x")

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
        var_name = generate_local_name(
            current_type.var, goal, used_names=local_used
        )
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
    field_binders = [
        (name, subst_fvars(ty, rename)) for name, ty in field_binders
    ]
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


def _discriminate(
    manager: ProofManager, eq: _EqHyp, target: Expr, elim_level: UnivLevel
) -> Expr | None:
    """Proof of `target` from an equation between distinct constructors."""
    return discriminate_equality(
        manager,
        EQ_SPEC.name,
        eq.level,
        eq.index_ty,
        eq.lhs,
        eq.rhs,
        eq.proof,
        target,
        elim_level,
        TRUE_SPEC.name,
        TRUE_SPEC.constructors[0][0],
        FALSE_SPEC.name,
    )


def _inject(
    manager: ProofManager, eq: _EqHyp, used_names: set[str]
) -> list[_EqHyp] | None:
    """Field equations derived from an equation between same constructors."""
    derived = inject_equality(
        manager,
        EQ_SPEC.name,
        eq.level,
        eq.index_ty,
        eq.lhs,
        eq.rhs,
        eq.proof,
        EQ_SPEC.constructors[0][0],
    )
    if not derived:
        return None
    eqs: list[_EqHyp] = []
    for field_ty, lhs_field, rhs_field, proof, level in derived:
        name = generate_local_name("heq", None, used_names=used_names)
        used_names.add(name)
        eqs.append(
            _EqHyp(
                name=name,
                index_ty=field_ty,
                lhs=lhs_field,
                rhs=rhs_field,
                proof=proof,
                level=level,
                injected=True,
                derived=True,
            )
        )
    return eqs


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
        # proof : Eq A var expr or Eq A expr var; transport from expr to var.
        if isinstance(eq.lhs, EFVar) and eq.lhs.name == var_name:
            symm = const_("Eq.symm", env=manager.env(), univ_levels=[eq.level])
            major = app(symm, eq.index_ty, var(var_name), expr, proof)
        else:
            major = proof
        statement_at = state_statement

        def transform(body: Expr) -> Expr:
            transported = transport_equality(
                manager,
                EQ_SPEC.name,
                eq.level,
                eq.index_ty,
                expr,
                var_name,
                major,
                family_all,
                statement_at,
                body,
                elim_level,
            )
            if transported is None:
                raise TacticError(f"Missing recursor for '{EQ_SPEC.name}'.")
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

    def wrap(body: Expr) -> Expr:
        result = impossible_body if impossible_body is not None else body
        for transform in reversed(transforms):
            result = transform(result)
        return result

    if impossible_body is not None:
        return CleanupResult(
            statement=state_statement,
            local_context=state_context,
            wrap=wrap,
            impossible=True,
        )
    return CleanupResult(
        statement=state_statement,
        local_context=state_context
        + [LocalDecl(eq.name, eq.ty(manager)) for eq in kept],
        wrap=wrap,
        impossible=False,
    )
