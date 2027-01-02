"""Declaration specification construction helpers for the library.

The helpers here are used only inside the library modules that
define specifications in Python, so they live in this module
rather than in a wider module: adding a declaration does not
require copying the same construction boilerplate into each
library file.
"""

from __future__ import annotations

from ..core import (
    DefinitionSpec,
    Expr,
    app,
    cases_on_name,
    const_,
    lam,
    rec_name,
)


def _def_spec(name: str, ty: Expr, value: Expr) -> DefinitionSpec:
    """Build a non-opaque definition specification."""
    return DefinitionSpec(name=name, ty=ty, value=value)


def _bool_const(value: bool) -> Expr:
    """Build a ``Bool`` constructor value."""
    return const_("Bool.true" if value else "Bool.false")


def _nat_op(name: str, a: Expr | str, b: Expr | str) -> Expr:
    """Apply a binary ``Nat`` operation constant."""
    return app(const_(name), a, b)


def _result_ok(ty: Expr, value: Expr) -> Expr:
    """``Result.ok`` at ``Result ty PyException``."""
    return app(
        const_("Result.ok", univ_levels=(1, 1)),
        ty,
        const_("PyException"),
        value,
    )


def _nat_ty() -> Expr:
    return const_("Nat")


def _int_ty() -> Expr:
    return const_("Int")


def _bool_ty() -> Expr:
    return const_("Bool")


def _float_ty() -> Expr:
    return const_("Float")


def _string_ty() -> Expr:
    return const_("String")


def _code_point_ty() -> Expr:
    return const_("UnicodeCodePoint")


def _list_code_point_ty() -> Expr:
    return app(const_("List", univ_levels=(1,)), _code_point_ty())


def _nat_succ(expr: Expr | str) -> Expr:
    return app(const_("Nat.succ"), expr)


def _nat_cases_on_to(
    result: Expr, major: Expr | str, zero_case: Expr, succ_case: Expr
) -> Expr:
    return app(
        const_(cases_on_name("Nat"), univ_levels=(1,)),
        lam((("_", _nat_ty()),), result),
        major,
        zero_case,
        succ_case,
    )


def _int_cases_on_to(
    result: Expr, major: Expr | str, of_nat_case: Expr, neg_succ_case: Expr
) -> Expr:
    return app(
        const_(cases_on_name("Int"), univ_levels=(1,)),
        lam((("_", _int_ty()),), result),
        major,
        of_nat_case,
        neg_succ_case,
    )


def _bool_cases_on_to(
    result: Expr, major: Expr | str, true_case: Expr, false_case: Expr
) -> Expr:
    return app(
        const_(cases_on_name("Bool"), univ_levels=(1,)),
        lam((("_", _bool_ty()),), result),
        major,
        true_case,
        false_case,
    )


def _list_rec(
    motive_result: Expr, nil_case: Expr, cons_case: Expr, major: Expr | str
) -> Expr:
    return app(
        const_(rec_name("List"), univ_levels=(1, 1)),
        _code_point_ty(),
        lam((("_", _list_code_point_ty()),), motive_result),
        nil_case,
        cons_case,
        major,
    )


def _nat_rec_to(
    motive: Expr, zero_case: Expr, succ_case: Expr, major: Expr | str
) -> Expr:
    return app(
        const_(rec_name("Nat"), univ_levels=(1,)),
        motive,
        zero_case,
        succ_case,
        major,
    )
