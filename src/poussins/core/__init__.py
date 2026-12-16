"""Compatibility facade for the Rust-backed public core API."""
from .._core import (
    SORT_PROP,
    SORT_TYPE,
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
    UnivLevelIMax,
    UnivLevelMax,
    UnivLevelParam,
    UnivLevelSucc,
    UnivLevelZero,
    app,
    bind,
    collect_fvar_names,
    collect_mvar_ids,
    const_,
    declare_axiom,
    declare_definition,
    declare_inductive,
    declare_theorem,
    decompose_app,
    decompose_pi,
    environment,
    free_var,
    infer,
    instantiate_bvar,
    instantiate_mvars,
    instantiate_univ_level,
    is_def_eq,
    lam,
    let_,
    normalize,
    occurs_in_fvar,
    pi,
    rewrite_def_eq,
    shift,
    sort,
    subgoal,
    subst_expr,
    subst_fvars,
    univ_level,
    univ_level_imax,
    univ_level_max,
    univ_levels,
    var,
    whnf,
)

UnivLevel = (
    UnivLevelZero
    | UnivLevelSucc
    | UnivLevelParam
    | UnivLevelMax
    | UnivLevelIMax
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

__all__ = [
    # AST classes
    "Expr",
    "Literal",
    "UnivLevel",
    "UnivLevelZero",
    "UnivLevelSucc",
    "UnivLevelParam",
    "UnivLevelMax",
    "UnivLevelIMax",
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
    "univ_level_imax",
    "sort",
    "var",
    "free_var",
    "app",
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
    # Declaration Specs and Entry Points
    "AxiomSpec",
    "DefinitionSpec",
    "TheoremSpec",
    "InductiveSpec",
    "declare_axiom",
    "declare_definition",
    "declare_theorem",
    "declare_inductive",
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
