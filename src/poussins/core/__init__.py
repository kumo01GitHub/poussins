"""Compatibility facade for the Rust-backed public core API."""

import copyreg

from .._core import (
    FLOAT_PRIMITIVE,
    INT_PRIMITIVE,
    NAT_PRIMITIVE,
    SORT_PROP,
    SORT_TYPE,
    STRING_PRIMITIVE,
    AdmittedSpec,
    AxiomDecl,
    AxiomSpec,
    BuilderError,
    ConstructorDecl,
    CoreError,
    DefinitionDecl,
    DefinitionSpec,
    EApp,
    EBVar,
    EConst,
    EFVar,
    ELam,
    ELet,
    ELit,
    EMVar,
    Environment,
    EPi,
    ESort,
    Goal,
    InductiveDecl,
    InductiveSpec,
    KernelError,
    KernelStateError,
    KernelTypeError,
    KernelValueError,
    LocalDecl,
    ProofManager,
    RecursorDecl,
    RecursorRule,
    TheoremSpec,
    UnivLevelMax,
    UnivLevelParam,
    UnivLevelSucc,
    UnivLevelZero,
    _environment_from_data,
    _environment_to_data,
    _expr_from_data,
    _expr_to_data,
    _univ_level_from_data,
    _univ_level_to_data,
    app,
    bind,
    cases_on_name,
    collect_fvar_names,
    collect_mvar_ids,
    const_,
    declare_admitted,
    declare_axiom,
    declare_definition,
    declare_inductive,
    declare_theorem,
    decompose_app,
    decompose_pi,
    environment,
    free_var,
    ind_cases_on_name,
    ind_rec_name,
    ind_rec_on_name,
    infer,
    instantiate_bvar,
    instantiate_mvars,
    instantiate_univ_level,
    is_def_eq,
    lam,
    let_,
    lit,
    normalize,
    occurs_in_fvar,
    pi,
    rec_name,
    rec_on_name,
    rewrite_def_eq,
    shift,
    sort,
    subgoal,
    subst_expr,
    subst_fvars,
    univ_level,
    univ_level_max,
    univ_levels,
    var,
    whnf,
)
from ..utils.logging import setup_core_logger

UnivLevel = (
    UnivLevelZero
    | UnivLevelSucc
    | UnivLevelParam
    | UnivLevelMax
)
Literal = int | str
Expr = (
    ESort
    | EFVar
    | EBVar
    | EConst
    | EApp
    | ELam
    | EPi
    | ELet
    | ELit
    | EMVar
)
Declaration = (
    DefinitionDecl
    | AxiomDecl
    | InductiveDecl
    | ConstructorDecl
    | RecursorDecl
)


def _reduce_expr(value: Expr):
    return _expr_from_data, (_expr_to_data(value),)


def _reduce_univ_level(value: UnivLevel):
    return _univ_level_from_data, (_univ_level_to_data(value),)


def _reduce_environment(env: Environment):
    return _environment_from_data, (_environment_to_data(env),)


for _expr_type in (ESort, EFVar, EBVar, EConst, EApp, ELam, EPi, ELet, ELit, EMVar):
    copyreg.pickle(_expr_type, _reduce_expr)
for _level_type in (
    UnivLevelZero,
    UnivLevelSucc,
    UnivLevelParam,
    UnivLevelMax,
):
    copyreg.pickle(_level_type, _reduce_univ_level)
copyreg.pickle(Environment, _reduce_environment)

__all__ = [
    # AST classes
    "Expr",
    "Literal",
    "UnivLevel",
    "UnivLevelZero",
    "UnivLevelSucc",
    "UnivLevelParam",
    "UnivLevelMax",
    "ESort",
    "EFVar",
    "EBVar",
    "EConst",
    "EApp",
    "ELam",
    "EPi",
    "ELet",
    "ELit",
    "EMVar",
    # Sort constants
    "SORT_PROP",
    "SORT_TYPE",
    # Goal class
    "LocalDecl",
    "Goal",
    # Builder functions
    "univ_level",
    "univ_levels",
    "univ_level_max",
    "sort",
    "var",
    "free_var",
    "app",
    "lit",
    "lam",
    "let_",
    "pi",
    "const_",
    "subgoal",
    # Operations
    "decompose_app",
    "decompose_pi",
    "instantiate_bvar",
    "bind",
    "shift",
    "subst_expr",
    "subst_fvars",
    "instantiate_univ_level",
    "collect_fvar_names",
    "collect_mvar_ids",
    "occurs_in_fvar",
    "instantiate_mvars",
    "whnf",
    "normalize",
    "is_def_eq",
    "infer",
    "rewrite_def_eq",
    # Environment and Declaration classes
    "DefinitionDecl",
    "AxiomDecl",
    "InductiveDecl",
    "ConstructorDecl",
    "RecursorRule",
    "RecursorDecl",
    "Declaration",
    "Environment",
    "environment",
    # Primitive bundle names, passed separately from specs as
    # environment(primitives=[NAT_PRIMITIVE, STRING_PRIMITIVE,
    # INT_PRIMITIVE, FLOAT_PRIMITIVE]). All four bundles are part
    # of the standard environment.
    "NAT_PRIMITIVE",
    "STRING_PRIMITIVE",
    "INT_PRIMITIVE",
    "FLOAT_PRIMITIVE",
    # Declaration Specs and Entry Points
    "AxiomSpec",
    "AdmittedSpec",
    "DefinitionSpec",
    "TheoremSpec",
    "InductiveSpec",
    "declare_axiom",
    "declare_admitted",
    "declare_definition",
    "declare_theorem",
    "declare_inductive",
    # Generated declaration names
    "rec_name",
    "ind_rec_name",
    "cases_on_name",
    "rec_on_name",
    "ind_cases_on_name",
    "ind_rec_on_name",
    # ProofManager class
    "ProofManager",
    # Error classes
    "CoreError",
    "KernelError",
    "KernelTypeError",
    "KernelStateError",
    "KernelValueError",
    "BuilderError",
]

setup_core_logger()
