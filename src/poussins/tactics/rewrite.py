"""Rewrite tactic for equality substitution."""

from __future__ import annotations

from ..core import (
    EConst,
    Expr,
    LocalDecl,
    ProofManager,
    app,
    const_,
    decompose_app,
    infer,
    lam,
    rewrite_def_eq,
    subgoal,
    var,
    whnf,
)
from ..errors import TacticError
from ..library import EQ_SPEC, EQ_SYMM_SPEC
from .helpers import (
    catch_core_error,
    generate_unique_name,
    infer_sort_level,
    require_current_goal,
    requires_active_goal,
    select_recursor,
)

EQ_APP_ARG_COUNT = 3


def _apply_def_eq_rewrite(
    expr: Expr,
    from_expr: Expr,
    to_expr: Expr,
    subexpr: Expr | None,
    manager: ProofManager,
    goal,
) -> Expr:
    """Rewrite one expression modulo definitional equality.

    Optionally restrict rewriting to `subexpr`.
    """
    if subexpr is not None:
        new_sub, ok_sub = rewrite_def_eq(subexpr, from_expr, to_expr, manager, goal)
        if not ok_sub:
            raise TacticError(
                "Did not find occurrences of the target expression within 'subexpr'."
            )
        out, ok_outer = rewrite_def_eq(expr, subexpr, new_sub, manager, goal)
        if not ok_outer:
            raise TacticError(
                "Did not find occurrences of 'subexpr' within the target expression."
            )
        return out

    out, ok = rewrite_def_eq(expr, from_expr, to_expr, manager, goal)
    if not ok:
        raise TacticError("Did not find occurrences of the target expression.")
    return out


@catch_core_error
@requires_active_goal
def rewrite(
    manager: ProofManager,
    term: Expr,
    symm: bool = False,
    hyp_name: str | None = None,
    subexpr: Expr | None = None,
) -> None:
    """Rewrite using an equality proof term (hypothesis, theorem application, etc.)."""
    goal = require_current_goal(manager, tactic_name="rewrite")

    term_ty = whnf(infer(term, manager, goal), manager)
    head, args = decompose_app(term_ty)
    if (
        not isinstance(head, EConst)
        or head.name != EQ_SPEC.name
        or len(args) != EQ_APP_ARG_COUNT
    ):
        raise TacticError("The provided term is not an equality.")

    eq_levels, (eq_type, lhs, rhs) = list(head.levels), args
    recs = manager.env().get_recs(EQ_SPEC.name)
    if not recs:
        raise TacticError(f"Missing recursor declaration for '{EQ_SPEC.name}'.")

    if symm:
        from_expr, to_expr = rhs, lhs
        eq_from_to = app(
            const_(EQ_SYMM_SPEC.name, univ_levels=eq_levels),
            eq_type,
            lhs,
            rhs,
            term,
        )
    else:
        from_expr, to_expr = lhs, rhs
        eq_from_to = term

    y_name = generate_unique_name("rw.y")
    h_name = generate_unique_name("rw.h")

    if hyp_name is not None:
        hyp_idx = next(
            (
                i
                for i in range(len(goal.local_context) - 1, -1, -1)
                if goal.local_context[i].is_hypothesis()
                and goal.local_context[i].name == hyp_name
            ),
            None,
        )
        if hyp_idx is None:
            raise TacticError(
                f"Target hypothesis '{hyp_name}' for 'hyp_name' modifier not found."
            )

        old_ty = goal.local_context[hyp_idx].ty
        new_ty = _apply_def_eq_rewrite(
            old_ty, from_expr, to_expr, subexpr, manager, goal
        )

        eq_from_y = app(
            const_(EQ_SPEC.name, univ_levels=eq_levels),
            eq_type,
            from_expr,
            var(y_name),
        )
        motive_body = _apply_def_eq_rewrite(
            old_ty, from_expr, var(y_name), subexpr, manager, goal
        )
        motive = lam([(y_name, eq_type), (h_name, eq_from_y)], motive_body)

        minor_var = generate_unique_name("rw.hyp")
        minor_refl = lam([(minor_var, old_ty)], var(minor_var))
        rec_decl, rec_levels = select_recursor(
            recs, infer_sort_level(old_ty, manager), eq_levels
        )

        rewritten_hyp = app(
            const_(rec_decl.name, univ_levels=rec_levels),
            eq_type,
            from_expr,
            motive,
            minor_refl,
            to_expr,
            eq_from_to,
        )

        new_ctx = list(goal.local_context)
        new_ctx[hyp_idx] = LocalDecl(hyp_name, new_ty)
        next_goal, mvar = subgoal(goal.statement, local_context=new_ctx)
        manager.refine_goal(
            app(lam([(hyp_name, new_ty)], mvar), rewritten_hyp), [next_goal]
        )
        return

    new_stmt = _apply_def_eq_rewrite(
        goal.statement, from_expr, to_expr, subexpr, manager, goal
    )
    eq_to_from = app(
        const_(EQ_SYMM_SPEC.name, univ_levels=eq_levels),
        eq_type,
        from_expr,
        to_expr,
        eq_from_to,
    )
    eq_to_y = app(
        const_(EQ_SPEC.name, univ_levels=eq_levels),
        eq_type,
        to_expr,
        var(y_name),
    )
    motive_body = _apply_def_eq_rewrite(
        goal.statement,
        from_expr,
        var(y_name),
        subexpr,
        manager,
        goal,
    )
    motive = lam([(y_name, eq_type), (h_name, eq_to_y)], motive_body)

    rec_decl, rec_levels = select_recursor(
        recs, infer_sort_level(goal.statement, manager), eq_levels
    )
    next_goal, mvar = subgoal(new_stmt, local_context=goal.local_context)
    assignment = app(
        const_(rec_decl.name, univ_levels=rec_levels),
        eq_type,
        to_expr,
        motive,
        mvar,
        from_expr,
        eq_to_from,
    )
    manager.refine_goal(assignment, [next_goal])


# Alias
rw = rewrite
