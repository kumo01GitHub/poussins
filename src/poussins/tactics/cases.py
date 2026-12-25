"""Tactic for case-splitting on an inductive hypothesis."""

from __future__ import annotations

from collections.abc import Callable, Sequence
from dataclasses import dataclass

from ..core import (
    ConstructorDecl,
    DefinitionDecl,
    EConst,
    Expr,
    Goal,
    InductiveDecl,
    LocalDecl,
    ProofManager,
    RecursorDecl,
    UnivLevel,
    app,
    const_,
    decompose_app,
    lam,
    subgoal,
    var,
    whnf,
)
from ..errors import TacticError
from .elimination import build_motive, cleanup_branch, constructor_branch, present_deps
from .helpers import (
    catch_core_error,
    generate_unique_name,
    infer_sort_level,
    is_zero_level,
    require_current_goal,
    requires_active_goal,
    select_recursor,
)

type CasesPatterns = tuple[tuple[str, ...], ...] | None
type RCasesPattern = str | tuple[str | RCasesPattern, ...]


@dataclass(frozen=True)
class _BranchSpec:
    """Data produced for a single constructor branch during a case split."""

    constructor_name: str
    statement: Expr
    local_context: list[LocalDecl]
    binders: list[tuple[str, Expr]]
    wrap: Callable[[Expr], Expr]
    impossible: bool


@dataclass(frozen=True)
class _CaseSplitPlan:
    """Intermediate plan for a single case-split step."""

    branches: list[_BranchSpec]
    motive: Expr
    head_name: str
    params: list[Expr]
    indices: list[Expr]
    hyp_name: str
    recursor_decl: RecursorDecl
    cases_on_decl: DefinitionDecl | None
    elim_levels: list[UnivLevel]
    final_args: list[Expr]


def _normalize_patterns(
    patterns: CasesPatterns,
    constructor_names: Sequence[str],
) -> tuple[tuple[str, tuple[str, ...]], ...]:
    """Normalize user-provided patterns into `(constructor, binder_names)` pairs."""
    if patterns is None:
        return tuple((name, ()) for name in constructor_names)

    # Two forms: explicit, where each pattern starts with a constructor
    # name, and positional, where patterns are binder names matched to
    # constructors by position (an empty tuple names no binders). Mixing
    # the forms is rejected: a binder name equal to a constructor name
    # would otherwise be ambiguous.
    explicit = [
        bool(pattern) and pattern[0] in constructor_names for pattern in patterns
    ]
    if all(explicit):
        by_constructor: dict[str, tuple[str, ...]] = {}
        for pattern in patterns:
            constructor_name = pattern[0]
            if constructor_name in by_constructor:
                raise TacticError(
                    f"Duplicate constructor pattern '{constructor_name}'."
                )
            by_constructor[constructor_name] = tuple(pattern[1:])
        return tuple((name, by_constructor.get(name, ())) for name in constructor_names)
    if any(explicit):
        raise TacticError(
            "Do not mix constructor-named and positional patterns in cases; "
            "either name every constructor or give binder names for every "
            "branch in constructor order."
        )
    if len(patterns) != len(constructor_names):
        raise TacticError(
            f"Positional cases patterns need one branch per constructor "
            f"({len(constructor_names)} expected, got {len(patterns)}); "
            "name constructors explicitly to specify only some branches."
        )
    return tuple(zip(constructor_names, patterns, strict=True))


def _branch_context(
    local_context: Sequence[LocalDecl],
    hyp_name: str,
    specialized_binders: Sequence[tuple[str, Expr]],
    dep_binders: Sequence[tuple[str, Expr]],
) -> list[LocalDecl]:
    """Branch context: fields at the hypothesis, deps at the branch index."""
    updated: list[LocalDecl] = []
    for decl in present_deps(local_context, dep_binders):
        if decl.name == hyp_name:
            updated.extend(
                LocalDecl(b_name, b_type) for b_name, b_type in specialized_binders
            )
            updated.append(LocalDecl(hyp_name, decl.ty))
        else:
            updated.append(decl)
    return updated


def _split_step(
    manager: ProofManager,
    statement: Expr,
    local_context: Sequence[LocalDecl],
    hyp_name: str,
    patterns: CasesPatterns,
    elim_level: UnivLevel | None = None,
) -> _CaseSplitPlan:
    """Resolve metadata, constructor branches, motive, and eliminator levels."""
    hyp_ty = next(
        (
            decl.ty
            for decl in reversed(local_context)
            if decl.value is None and decl.name == hyp_name
        ),
        None,
    )
    if hyp_ty is None:
        raise TacticError(f"Unknown hypothesis '{hyp_name}'.")

    env = manager.env()
    hypothesis_type = whnf(hyp_ty, manager)
    head, hypothesis_args = decompose_app(hypothesis_type)
    if not isinstance(head, EConst):
        raise TacticError(
            "Hypothesis type must be an inductive type, "
            f"but found non-constant head: {hypothesis_type}"
        )

    head_name = head.name
    inductive_decl = env.get(head_name)
    if not isinstance(inductive_decl, InductiveDecl):
        raise TacticError(f"'{head_name}' is not an inductive type.")

    head_levels = list(head.levels)
    ctors: list[ConstructorDecl] = env.get_ctors(head_name)
    recs = env.get_recs(head_name)
    if not recs:
        raise TacticError(f"Missing recursor declaration for '{head_name}'.")
    if elim_level is None:
        elim_level = infer_sort_level(statement, manager)
    recursor_decl, elim_levels = select_recursor(recs, elim_level, head_levels)

    inductive_param_count = recursor_decl.num_params
    inductive_index_count = recursor_decl.num_indices
    params = hypothesis_args[:inductive_param_count]
    indices = hypothesis_args[
        inductive_param_count : inductive_param_count + inductive_index_count
    ]

    ctor_map = {c.name: c for c in ctors}
    normalized_patterns = _normalize_patterns(patterns, [c.name for c in ctors])
    context_names = {decl.name for decl in local_context}

    motive_plan = build_motive(
        manager=manager,
        statement=statement,
        local_context=local_context,
        hyp_name=hyp_name,
        head_name=head_name,
        head_levels=head_levels,
        params=params,
        indices=indices,
        elim_level=elim_level,
    )

    branches: list[_BranchSpec] = []
    for constructor_name, names_for_branch in normalized_patterns:
        constructor_pattern, specialized_binders, ctor_indices = constructor_branch(
            ctor_map[constructor_name],
            head_levels,
            params,
            inductive_param_count,
            inductive_index_count,
            context_names,
            names=names_for_branch,
        )
        dep_binders = motive_plan.dep_branch_binders(ctor_indices, constructor_pattern)
        used_names = context_names | {name for name, _ in specialized_binders}
        eqs = motive_plan.branch_eqs(ctor_indices, used_names)
        eq_binders = [(eq.name, eq.ty(manager)) for eq in eqs]
        branch_statement = motive_plan.branch_statement(
            ctor_indices, constructor_pattern
        )
        branch_context = _branch_context(
            local_context, hyp_name, specialized_binders, dep_binders
        )
        cleanup = cleanup_branch(
            manager=manager,
            statement=branch_statement,
            local_context=branch_context,
            binders=[*specialized_binders, *dep_binders],
            eqs=eqs,
            hyp_name=hyp_name,
            elim_level=elim_level,
        )
        branches.append(
            _BranchSpec(
                constructor_name=constructor_name,
                statement=cleanup.statement,
                local_context=cleanup.local_context,
                binders=[*specialized_binders, *dep_binders, *eq_binders],
                wrap=cleanup.wrap,
                impossible=cleanup.impossible,
            )
        )

    motive = motive_plan.motive

    # Case analysis goes through the `casesOn` auxiliary derived from the
    # recursor for the goal's sort: `.indCasesOn` for a `Prop` goal when
    # large elimination applies, otherwise `.casesOn` (which is itself the
    # `Prop` auxiliary for inductives whose `.rec` eliminates into `Prop`).
    # Constructor-less inductives have no `casesOn`; the recursor is used
    # directly with no branches.
    if is_zero_level(elim_level) and inductive_decl.ind_cases_on_name is not None:
        cases_on_name = inductive_decl.ind_cases_on_name
    else:
        cases_on_name = inductive_decl.cases_on_name
    cases_on_decl = None if cases_on_name is None else env.get(cases_on_name)
    cases_on = cases_on_decl if isinstance(cases_on_decl, DefinitionDecl) else None

    return _CaseSplitPlan(
        branches=branches,
        motive=motive,
        head_name=head_name,
        params=params,
        indices=indices,
        hyp_name=hyp_name,
        recursor_decl=recursor_decl,
        cases_on_decl=cases_on,
        elim_levels=elim_levels,
        final_args=motive_plan.final_args(manager, indices),
    )


def _compose_eliminator_app(plan: _CaseSplitPlan, branch_terms: Sequence[Expr]) -> Expr:
    """Build the `casesOn` or recursor application from minor branch expressions."""
    if plan.cases_on_decl is not None:
        elim_app = app(
            const_(plan.cases_on_decl.name, univ_levels=plan.elim_levels),
            *plan.params,
            plan.motive,
            *plan.indices,
            var(plan.hyp_name),
            *branch_terms,
        )
    else:
        # Recursor argument order: params, motive, minor premises, indices, major.
        elim_app = app(
            const_(plan.recursor_decl.name, univ_levels=plan.elim_levels),
            *plan.params,
            plan.motive,
            *branch_terms,
            *plan.indices,
            var(plan.hyp_name),
        )
    if plan.final_args:
        return app(elim_app, *plan.final_args)
    return elim_app


def _build_flat_tree(
    manager: ProofManager,
    statement: Expr,
    local_context: Sequence[LocalDecl],
    hyp_name: str,
    patterns: CasesPatterns,
) -> tuple[Expr, list[Goal]]:
    """Build a single-step proof term and subgoals for `cases`."""
    plan = _split_step(manager, statement, local_context, hyp_name, patterns)
    subgoals: list[Goal] = []
    branch_terms: list[Expr] = []

    for branch in plan.branches:
        if branch.impossible:
            branch_terms.append(lam(branch.binders, branch.wrap(var(plan.hyp_name))))
            continue
        branch_goal, mvar = subgoal(
            branch.statement, local_context=branch.local_context
        )
        subgoals.append(branch_goal)
        branch_terms.append(lam(branch.binders, branch.wrap(mvar)))

    return _compose_eliminator_app(plan, branch_terms), subgoals


def _parse_rcases_branches(
    pattern: RCasesPattern,
    constructor_names: Sequence[str],
) -> tuple[tuple[tuple[str, ...], ...], dict[str, list[tuple[str, RCasesPattern]]]]:
    """Parse rcases patterns into flat cases and nested constructor specs."""
    if isinstance(pattern, str):
        return ((pattern,),), {}
    if not pattern:
        # Destructure without naming any fields.
        return tuple((name,) for name in constructor_names), {}

    is_multi_branch = all(
        isinstance(item, tuple)
        and bool(item)
        and isinstance(item[0], str)
        and item[0] in constructor_names
        for item in pattern
    )
    branches: Sequence[tuple[str | RCasesPattern, ...]] = (
        pattern if is_multi_branch else (pattern,)  # type: ignore[arg-type]
    )

    flat_patterns: list[tuple[str, ...]] = []
    nested_by_ctor: dict[str, list[tuple[str, RCasesPattern]]] = {}

    for branch in branches:
        first = branch[0]
        if isinstance(first, str) and first in constructor_names:
            ctor_name = first
            raw_binders = branch[1:]
        else:
            if len(constructor_names) != 1:
                raise TacticError(
                    "Constructor name required in rcases pattern for "
                    "a multi-constructor type "
                    f"(expected one of {list(constructor_names)})."
                )
            ctor_name = constructor_names[0]
            raw_binders = branch

        bound_names: list[str] = []
        nested_specs: list[tuple[str, RCasesPattern]] = []
        for sub in raw_binders:
            if isinstance(sub, str):
                bound_names.append(sub)
            else:
                sub_target_name = generate_unique_name("rcases.sub")
                bound_names.append(sub_target_name)
                nested_specs.append((sub_target_name, sub))

        flat_patterns.append((ctor_name, *bound_names))
        nested_by_ctor[ctor_name] = nested_specs

    return tuple(flat_patterns), nested_by_ctor


def _build_rcases_tree(
    manager: ProofManager,
    statement: Expr,
    local_context: Sequence[LocalDecl],
    hyp_name: str,
    pattern: RCasesPattern,
    elim_level: UnivLevel | None = None,
) -> tuple[Expr, list[Goal]]:
    """Recursively assemble a single proof expression and leaf subgoals for `rcases`."""
    if isinstance(pattern, str):
        leaf_goal, mvar = subgoal(statement, local_context=list(local_context))
        return mvar, [leaf_goal]

    hyp_ty = next(
        (
            decl.ty
            for decl in reversed(local_context)
            if decl.value is None and decl.name == hyp_name
        ),
        None,
    )
    if hyp_ty is None:
        raise TacticError(f"Unknown hypothesis '{hyp_name}'.")

    env = manager.env()
    head, _ = decompose_app(whnf(hyp_ty, manager))
    if not isinstance(head, EConst) or not isinstance(
        env.get(head.name), InductiveDecl
    ):
        raise TacticError(f"Hypothesis '{hyp_name}' does not have an inductive type.")

    ctor_names = [c.name for c in env.get_ctors(head.name)]
    flat_patterns, nested_by_ctor = _parse_rcases_branches(pattern, ctor_names)
    if elim_level is None:
        elim_level = infer_sort_level(statement, manager)
    plan = _split_step(
        manager, statement, local_context, hyp_name, flat_patterns, elim_level
    )

    all_leaf_subgoals: list[Goal] = []
    branch_terms: list[Expr] = []

    for branch in plan.branches:
        nested_specs = nested_by_ctor.get(branch.constructor_name, [])
        if branch.impossible:
            branch_terms.append(lam(branch.binders, branch.wrap(var(plan.hyp_name))))
        elif not nested_specs:
            leaf_goal, mvar = subgoal(
                branch.statement, local_context=branch.local_context
            )
            all_leaf_subgoals.append(leaf_goal)
            branch_terms.append(lam(branch.binders, branch.wrap(mvar)))
        else:
            work_stmt = branch.statement
            work_ctx = branch.local_context
            inner_expr: Expr | None = None
            for sub_hyp_name, sub_pattern in nested_specs:
                sub_term, sub_leaves = _build_rcases_tree(
                    manager=manager,
                    statement=work_stmt,
                    local_context=work_ctx,
                    hyp_name=sub_hyp_name,
                    pattern=sub_pattern,
                    elim_level=elim_level,
                )
                all_leaf_subgoals.extend(sub_leaves)
                inner_expr = sub_term
            if inner_expr is None:
                raise TacticError(
                    f"Could not build a proof term for constructor "
                    f"'{branch.constructor_name}'."
                )
            branch_terms.append(lam(branch.binders, branch.wrap(inner_expr)))

    return _compose_eliminator_app(plan, branch_terms), all_leaf_subgoals


@catch_core_error
@requires_active_goal
def cases(
    manager: ProofManager,
    hyp_name: str,
    patterns: CasesPatterns = None,
) -> None:
    """Case-split on an inductive hypothesis."""
    current_goal = require_current_goal(manager, tactic_name="cases")
    assignment, subgoals = _build_flat_tree(
        manager=manager,
        statement=current_goal.statement,
        local_context=current_goal.local_context,
        hyp_name=hyp_name,
        patterns=patterns,
    )
    manager.refine_goal(assignment, subgoals)


@catch_core_error
@requires_active_goal
def rcases(
    manager: ProofManager,
    hyp_name: str,
    pattern: RCasesPattern,
) -> None:
    """Destruct a hypothesis recursively using a nested pattern structure."""
    current_goal = require_current_goal(manager, tactic_name="rcases")
    assignment, subgoals = _build_rcases_tree(
        manager=manager,
        statement=current_goal.statement,
        local_context=current_goal.local_context,
        hyp_name=hyp_name,
        pattern=pattern,
    )
    manager.refine_goal(assignment, subgoals)
