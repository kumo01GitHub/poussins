"""Compatibility facade for the Rust-backed public core API."""

import copyreg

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
    _expr_from_data,
    _expr_to_data,
    _univ_level_from_data,
    _univ_level_to_data,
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
    lit,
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
from ..utils.logging import setup_core_logger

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


def _reduce_expr(value: Expr):
    return _expr_from_data, (_expr_to_data(value),)


def _reduce_univ_level(value: UnivLevel):
    return _univ_level_from_data, (_univ_level_to_data(value),)


def _environment_snapshot(env: Environment) -> tuple[tuple, ...]:
    declarations = dict(env.items())
    inductives = [
        declaration
        for declaration in declarations.values()
        if isinstance(declaration, InductiveDecl)
    ]
    generated_names = set()
    records = []
    for declaration in inductives:
        constructors = []
        for constructor_name in declaration.constructor_names:
            constructor = declarations[constructor_name]
            if not isinstance(constructor, ConstructorDecl):
                raise TypeError(
                    f"'{constructor_name}' is not an inductive constructor"
                )
            constructors.append(
                (constructor.name, _expr_to_data(constructor.ty))
            )
        records.append(
            (
                "inductive",
                declaration.name,
                _expr_to_data(declaration.ty),
                tuple(constructors),
            )
        )
        generated_names.update(declaration.constructor_names)
        generated_names.update(declaration.recursor_names)
        generated_names.add(f"{declaration.name}.casesOn")
        generated_names.add(f"{declaration.name}.recOn")

    for name, declaration in declarations.items():
        if name in generated_names:
            continue
        if isinstance(declaration, AxiomDecl):
            records.append(("axiom", name, _expr_to_data(declaration.ty)))
        elif isinstance(declaration, DefinitionDecl):
            records.append(
                (
                    "theorem" if declaration.is_opaque else "definition",
                    name,
                    _expr_to_data(declaration.ty),
                    _expr_to_data(declaration.value),
                )
            )
    return tuple(records)


def _rebuild_environment(snapshot: tuple[tuple, ...]) -> Environment:
    env = environment()
    pending = list(snapshot)
    while pending:
        deferred = []
        first_error = None
        for record in pending:
            kind = record[0]
            try:
                if kind == "inductive":
                    _, name, ty, constructors = record
                    declare_inductive(
                        env,
                        InductiveSpec(
                            name,
                            _expr_from_data(ty),
                            [
                                (ctor_name, _expr_from_data(ctor_ty))
                                for ctor_name, ctor_ty in constructors
                            ],
                        ),
                    )
                elif kind == "axiom":
                    _, name, ty = record
                    declare_axiom(env, AxiomSpec(name, _expr_from_data(ty)))
                elif kind in {"definition", "theorem"}:
                    _, name, ty, value = record
                    spec = (
                        TheoremSpec
                        if kind == "theorem"
                        else DefinitionSpec
                    )
                    declaration = spec(
                        name,
                        _expr_from_data(ty),
                        _expr_from_data(value),
                    )
                    if kind == "theorem":
                        declare_theorem(env, declaration)
                    else:
                        declare_definition(env, declaration)
                else:
                    raise TypeError(f"Unknown environment snapshot record '{kind}'")
            except (CoreError, ValueError) as error:
                if first_error is None:
                    first_error = error
                deferred.append(record)
        if len(deferred) == len(pending):
            if first_error is not None:
                raise first_error
            raise ValueError("Environment reconstruction made no progress")
        pending = deferred
    return env


def _reduce_environment(env: Environment):
    return _rebuild_environment, (_environment_snapshot(env),)


for _expr_type in (ESort, EFVar, EBVar, EConst, EApp, ELam, EPi, ELet, ELit, EMVar):
    copyreg.pickle(_expr_type, _reduce_expr)
for _level_type in (
    UnivLevelZero,
    UnivLevelSucc,
    UnivLevelParam,
    UnivLevelMax,
    UnivLevelIMax,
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
    "lit",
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

setup_core_logger()
