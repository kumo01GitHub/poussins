from __future__ import annotations

from collections.abc import Callable, Iterable, Mapping, Sequence
from typing import Final
from typing import Literal as LiteralType

class UnivLevelZero:
    pass

class UnivLevelSucc:
    @property
    def pred(self) -> UnivLevel: ...

class UnivLevelParam:
    @property
    def name(self) -> str: ...

class UnivLevelMax:
    @property
    def left(self) -> UnivLevel: ...
    @property
    def right(self) -> UnivLevel: ...

UnivLevel = (
    UnivLevelZero
    | UnivLevelSucc
    | UnivLevelParam
    | UnivLevelMax
)

class ESort:
    @property
    def level(self) -> UnivLevel: ...

class EFVar:
    @property
    def name(self) -> str: ...

class EBVar:
    @property
    def idx(self) -> int: ...

class EConst:
    @property
    def name(self) -> str: ...
    @property
    def levels(self) -> list[UnivLevel]: ...

class EApp:
    @property
    def f(self) -> Expr: ...
    @property
    def arg(self) -> Expr: ...

class ELam:
    @property
    def var(self) -> str: ...
    @property
    def t(self) -> Expr: ...
    @property
    def body(self) -> Expr: ...

class EPi:
    @property
    def var(self) -> str: ...
    @property
    def t(self) -> Expr: ...
    @property
    def body(self) -> Expr: ...

class ELet:
    @property
    def var(self) -> str: ...
    @property
    def t(self) -> Expr: ...
    @property
    def value(self) -> Expr: ...
    @property
    def body(self) -> Expr: ...

class ELit:
    @property
    def lit(self) -> Literal: ...

class EMVar:
    @property
    def id(self) -> str: ...

Literal = int | float | str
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

SORT_PROP: Final[ESort]
SORT_TYPE: Final[ESort]

def univ_level(level: int | str | UnivLevel) -> UnivLevel: ...
def univ_levels(levels: Sequence[int | str | UnivLevel]) -> tuple[UnivLevel, ...]: ...
def univ_level_max(*levels: int | str | UnivLevel) -> UnivLevel: ...
def sort(level: int | str | UnivLevel) -> ESort: ...
def var(name: str) -> EFVar: ...
def free_var(name: str) -> EFVar: ...
def app(fn: Expr | str, *args: Expr | str) -> Expr: ...
def lit(
    value: Literal, *, as_: LiteralType["Nat", "Int", "Float", "String"]
) -> ELit: ...
def lam(binders: Sequence[tuple[str, Expr | str]], body: Expr | str) -> ELam: ...
def let_(
    var_name: str, var_type: Expr | str, value: Expr | str, body: Expr | str
) -> ELet: ...
def pi(binders: Sequence[tuple[str, Expr | str]], body: Expr | str) -> EPi: ...
def const_(
    name: str,
    *,
    env: Environment | None = None,
    univ_levels: Sequence[int | str | UnivLevel] | None = None,
) -> EConst: ...

def decompose_app(expr: Expr) -> tuple[Expr, list[Expr]]: ...
def decompose_pi(
    expr: Expr, max_binders: int | None = None
) -> tuple[list[tuple[str, Expr]], Expr]: ...
def instantiate_bvar(expr: Expr, replacement: Expr | str) -> Expr: ...
def bind(expr: Expr, name: str) -> Expr: ...
def shift(expr: Expr, delta: int, cutoff: int = 0) -> Expr: ...
def subst_expr(expr: Expr, old: Expr | str, new: Expr | str) -> Expr: ...
def subst_fvars(
    expr: Expr,
    subst: Mapping[str, Expr | str] | Sequence[tuple[str, Expr | str]],
) -> Expr: ...
def instantiate_univ_level(
    expr: Expr,
    params: Sequence[str],
    args: Sequence[int | str | UnivLevel],
) -> Expr: ...
def collect_fvar_names(expr: Expr) -> set[str]: ...
def collect_mvar_ids(expr: Expr) -> list[str]: ...
def occurs_in_fvar(name: str, expr: Expr) -> bool: ...
def rec_name(inductive_name: str) -> str: ...
def ind_rec_name(inductive_name: str) -> str: ...
def cases_on_name(inductive_name: str) -> str: ...
def rec_on_name(inductive_name: str) -> str: ...
def ind_cases_on_name(inductive_name: str) -> str: ...
def ind_rec_on_name(inductive_name: str) -> str: ...
def _environment_to_data(env: Environment) -> tuple: ...
def _environment_from_data(data: tuple) -> Environment: ...
def _expr_to_data(expr: Expr) -> tuple: ...
def _expr_from_data(data: tuple) -> Expr: ...
def _univ_level_to_data(level: UnivLevel) -> tuple: ...
def _univ_level_from_data(data: tuple) -> UnivLevel: ...
def _set_log_emitter(
    emitter: Callable[[str, Mapping[str, object]], object] | None = None,
) -> None: ...

# Primitive bundle names. These are plain string constants passed
# separately from specifications: environment(primitives=[NAT_PRIMITIVE]).
# A specification carries no primitive information.
NAT_PRIMITIVE: Final[str]
STRING_PRIMITIVE: Final[str]
INT_PRIMITIVE: Final[str]
FLOAT_PRIMITIVE: Final[str]

def environment(
    specs: Iterable[
        AxiomSpec | AdmittedSpec | DefinitionSpec | TheoremSpec | InductiveSpec
    ]
    | None = None,
    primitives: Iterable[str] | None = None,
    *,
    base: Environment | None = None,
) -> Environment: ...

class DefinitionDecl:
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...
    @property
    def value(self) -> Expr: ...
    @property
    def level_params(self) -> list[str]: ...
    @property
    def mutual_decls(self) -> list[str]: ...
    @property
    def is_opaque(self) -> bool: ...
    @property
    def is_prim(self) -> bool: ...

class AxiomDecl:
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...
    @property
    def level_params(self) -> list[str]: ...
    @property
    def admitted(self) -> bool: ...

class InductiveDecl:
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...
    @property
    def level_params(self) -> list[str]: ...
    @property
    def num_params(self) -> int: ...
    @property
    def mutual_decls(self) -> list[str]: ...
    @property
    def constructor_names(self) -> list[str]: ...
    @property
    def recursor_names(self) -> list[str]: ...
    @property
    def cases_on_name(self) -> str | None: ...
    @property
    def rec_on_name(self) -> str | None: ...
    @property
    def ind_cases_on_name(self) -> str | None: ...
    @property
    def ind_rec_on_name(self) -> str | None: ...
    @property
    def is_prim(self) -> bool: ...

class ConstructorDecl:
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...
    @property
    def level_params(self) -> list[str]: ...
    @property
    def inductive_name(self) -> str: ...

class RecursorRule:
    @property
    def constructor_name(self) -> str: ...
    @property
    def num_fields(self) -> int: ...
    @property
    def rhs(self) -> Expr: ...

class RecursorDecl:
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...
    @property
    def level_params(self) -> list[str]: ...
    @property
    def mutual_decls(self) -> list[str]: ...
    @property
    def num_params(self) -> int: ...
    @property
    def num_indices(self) -> int: ...
    @property
    def num_motives(self) -> int: ...
    @property
    def num_minors(self) -> int: ...
    @property
    def rules(self) -> list[RecursorRule]: ...

Declaration = (
    DefinitionDecl
    | AxiomDecl
    | InductiveDecl
    | ConstructorDecl
    | RecursorDecl
)

class AxiomSpec:
    def __init__(
        self,
        name: str,
        ty: Expr | str,
    ) -> None: ...
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...

class AdmittedSpec:
    def __init__(
        self,
        name: str,
        ty: Expr | str,
    ) -> None: ...
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...

class DefinitionSpec:
    def __init__(
        self,
        name: str,
        ty: Expr | str,
        value: Expr | str,
        is_opaque: bool = False,
    ) -> None: ...
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...
    @property
    def value(self) -> Expr: ...
    @property
    def is_opaque(self) -> bool: ...

class TheoremSpec:
    def __init__(
        self,
        name: str,
        ty: Expr | str,
        value: Expr | str,
    ) -> None: ...
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...
    @property
    def value(self) -> Expr: ...

class InductiveSpec:
    def __init__(
        self,
        name: str,
        ty: Expr | str,
        constructors: Sequence[tuple[str, Expr | str]],
    ) -> None: ...
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...
    @property
    def constructors(self) -> list[tuple[str, Expr]]: ...

def declare_axiom(env: Environment, spec: AxiomSpec) -> None: ...
def declare_admitted(env: Environment, spec: AdmittedSpec) -> None: ...
def declare_definition(env: Environment, spec: DefinitionSpec) -> None: ...
def declare_theorem(env: Environment, spec: TheoremSpec) -> None: ...
def declare_inductive(env: Environment, spec: InductiveSpec) -> None: ...

EQ_SPEC: Final[InductiveSpec]
EXISTS_SPEC: Final[InductiveSpec]
LIST_SPEC: Final[InductiveSpec]
NAT_SPEC: Final[InductiveSpec]
NAT_ADD_SPEC: Final[DefinitionSpec]
NAT_SUB_SPEC: Final[DefinitionSpec]
NAT_MUL_SPEC: Final[DefinitionSpec]
NAT_MOD_SPEC: Final[DefinitionSpec]
NAT_DIV_SPEC: Final[DefinitionSpec]
NAT_LE_SPEC: Final[DefinitionSpec]
NAT_POW_SPEC: Final[DefinitionSpec]
NAT_EQB_SPEC: Final[DefinitionSpec]
NAT_LEB_SPEC: Final[DefinitionSpec]
NAT_LTB_SPEC: Final[DefinitionSpec]
NAT_LAND_SPEC: Final[DefinitionSpec]
NAT_LOR_SPEC: Final[DefinitionSpec]
NAT_XOR_SPEC: Final[DefinitionSpec]
NAT_SHIFT_LEFT_SPEC: Final[DefinitionSpec]
NAT_SHIFT_RIGHT_SPEC: Final[DefinitionSpec]
UNICODE_CODE_POINT_SPEC: Final[InductiveSpec]
STRING_SPEC: Final[DefinitionSpec]
STRING_APPEND_SPEC: Final[DefinitionSpec]
STRING_LENGTH_SPEC: Final[DefinitionSpec]
RESULT_SPEC: Final[InductiveSpec]
SUM_SPEC: Final[InductiveSpec]
PY_EXCEPTION_SPEC: Final[InductiveSpec]
INT_SPEC: Final[InductiveSpec]
INT_ADD_SPEC: Final[DefinitionSpec]
INT_SUB_SPEC: Final[DefinitionSpec]
INT_MUL_SPEC: Final[DefinitionSpec]
INT_MOD_SPEC: Final[DefinitionSpec]
INT_DIV_SPEC: Final[DefinitionSpec]
INT_POW_SPEC: Final[DefinitionSpec]
INT_EQB_SPEC: Final[DefinitionSpec]
INT_LEB_SPEC: Final[DefinitionSpec]
INT_LTB_SPEC: Final[DefinitionSpec]
INT_LAND_SPEC: Final[DefinitionSpec]
INT_LOR_SPEC: Final[DefinitionSpec]
INT_XOR_SPEC: Final[DefinitionSpec]
INT_SHIFT_LEFT_SPEC: Final[DefinitionSpec]
INT_SHIFT_RIGHT_SPEC: Final[DefinitionSpec]
BOOL_SPEC: Final[InductiveSpec]
FLOAT_SPEC: Final[InductiveSpec]
FLOAT_ADD_SPEC: Final[DefinitionSpec]
FLOAT_SUB_SPEC: Final[DefinitionSpec]
FLOAT_MUL_SPEC: Final[DefinitionSpec]
FLOAT_DIV_SPEC: Final[DefinitionSpec]
FLOAT_EQB_SPEC: Final[DefinitionSpec]
FLOAT_LEB_SPEC: Final[DefinitionSpec]
FLOAT_LTB_SPEC: Final[DefinitionSpec]
FLOAT_REMAINDER_SPEC: Final[DefinitionSpec]
FLOAT_FLOOR_SPEC: Final[DefinitionSpec]
FLOAT_OF_INT_SPEC: Final[DefinitionSpec]
FLOAT_RECIPROCAL_NAT_SPEC: Final[DefinitionSpec]
INT_OF_FLOAT_SPEC: Final[DefinitionSpec]
PY_INT_SPEC: Final[InductiveSpec]
PY_INT_TO_INT_SPEC: Final[DefinitionSpec]
PY_INT_OF_INT_SPEC: Final[DefinitionSpec]
PY_INT_ADD_SPEC: Final[DefinitionSpec]
PY_INT_SUB_SPEC: Final[DefinitionSpec]
PY_INT_MUL_SPEC: Final[DefinitionSpec]
PY_INT_DIVMOD_SPEC: Final[DefinitionSpec]
PY_INT_DIV_SPEC: Final[DefinitionSpec]
PY_INT_MOD_SPEC: Final[DefinitionSpec]
PY_INT_POW_SPEC: Final[DefinitionSpec]
PY_INT_EQB_SPEC: Final[DefinitionSpec]
PY_INT_LEB_SPEC: Final[DefinitionSpec]
PY_INT_LTB_SPEC: Final[DefinitionSpec]
PY_INT_GEB_SPEC: Final[DefinitionSpec]
PY_INT_GTB_SPEC: Final[DefinitionSpec]
PY_INT_NEQB_SPEC: Final[DefinitionSpec]
PY_INT_NEG_SPEC: Final[DefinitionSpec]
PY_INT_ABS_SPEC: Final[DefinitionSpec]
PY_INT_GCD_SPEC: Final[DefinitionSpec]
PY_INT_LAND_SPEC: Final[DefinitionSpec]
PY_INT_LOR_SPEC: Final[DefinitionSpec]
PY_INT_XOR_SPEC: Final[DefinitionSpec]
PY_INT_SHIFT_LEFT_SPEC: Final[DefinitionSpec]
PY_INT_SHIFT_RIGHT_SPEC: Final[DefinitionSpec]
PY_FLOAT_SPEC: Final[InductiveSpec]
PY_FLOAT_TO_FLOAT_SPEC: Final[DefinitionSpec]
PY_FLOAT_OF_FLOAT_SPEC: Final[DefinitionSpec]
PY_FLOAT_ADD_SPEC: Final[DefinitionSpec]
PY_FLOAT_SUB_SPEC: Final[DefinitionSpec]
PY_FLOAT_MUL_SPEC: Final[DefinitionSpec]
PY_FLOAT_DIVMOD_SPEC: Final[DefinitionSpec]
PY_FLOAT_DIV_SPEC: Final[DefinitionSpec]
PY_FLOAT_FLOOR_DIV_SPEC: Final[DefinitionSpec]
PY_FLOAT_MOD_SPEC: Final[DefinitionSpec]
PY_FLOAT_EQB_SPEC: Final[DefinitionSpec]
PY_FLOAT_LEB_SPEC: Final[DefinitionSpec]
PY_FLOAT_LTB_SPEC: Final[DefinitionSpec]
PY_FLOAT_GEB_SPEC: Final[DefinitionSpec]
PY_FLOAT_GTB_SPEC: Final[DefinitionSpec]
PY_FLOAT_NEQB_SPEC: Final[DefinitionSpec]
PY_FLOAT_NEG_SPEC: Final[DefinitionSpec]
PY_FLOAT_ABS_SPEC: Final[DefinitionSpec]
PY_FLOAT_OF_INT_SPEC: Final[DefinitionSpec]
PY_INT_OF_FLOAT_SPEC: Final[DefinitionSpec]
OPTION_SPEC: Final[InductiveSpec]
PY_STRING_SPEC: Final[InductiveSpec]
PY_STRING_TO_STRING_SPEC: Final[DefinitionSpec]
PY_STRING_OF_STRING_SPEC: Final[DefinitionSpec]
PY_STRING_APPEND_SPEC: Final[DefinitionSpec]
PY_STRING_LENGTH_SPEC: Final[DefinitionSpec]
PY_STRING_GET_ITEM_SPEC: Final[DefinitionSpec]
PY_STRING_SLICE_SPEC: Final[DefinitionSpec]
PY_STRING_REPEAT_SPEC: Final[DefinitionSpec]

class Environment:
    def has(self, name: str) -> bool: ...
    def get(self, name: str) -> Declaration | None: ...
    def get_ctors(self, inductive_name: str) -> list[ConstructorDecl]: ...
    def get_recs(self, inductive_name: str) -> list[RecursorDecl]: ...
    def names(self) -> list[str]: ...
    def admitted_names(self) -> list[str]: ...
    def assumptions(self, name: str) -> dict[str, list[str]]: ...
    def items(self) -> list[tuple[str, Declaration]]: ...
    def __contains__(self, name: str) -> bool: ...
    def __len__(self) -> int: ...

class LocalDecl:
    def __init__(
        self,
        name: str,
        ty: Expr,
        value: Expr | None = None,
    ) -> None: ...
    @property
    def name(self) -> str: ...
    @property
    def ty(self) -> Expr: ...
    @property
    def value(self) -> Expr | None: ...
    def is_let(self) -> bool: ...
    def is_hypothesis(self) -> bool: ...

class Goal:
    @property
    def id(self) -> str: ...
    @property
    def statement(self) -> Expr: ...
    @property
    def local_context(self) -> list[LocalDecl]: ...
    @property
    def assignment(self) -> Expr | None: ...
    def is_closed(self) -> bool: ...
    def has_local_hypothesis(self, name: str) -> bool: ...
    def get_local_hypothesis(self, name: str) -> Expr | None: ...
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

def subgoal(
    statement: Expr | str,
    local_context: Sequence[
        LocalDecl
        | tuple[str, Expr | str]
        | tuple[str, Expr | str, Expr | str]
    ] | None = None,
    id: str | None = None,
) -> tuple[Goal, EMVar]: ...

class ProofManager:
    def __init__(self, statement: Expr, env: Environment) -> None: ...
    def env(self) -> Environment: ...
    def current_goal(self) -> Goal | None: ...
    def is_closed(self) -> bool: ...
    def history_len(self) -> int: ...
    def close_goal(self, assignment: Expr) -> None: ...
    def refine_goal(self, assignment: Expr, subgoals: Sequence[Goal]) -> None: ...
    def change_goal(self, new_statement: Expr) -> None: ...
    def change_hypothesis(self, hyp_name: str, new_ty: Expr) -> None: ...
    @property
    def current_transaction_id(self) -> int | None: ...
    def clone(self) -> ProofManager: ...
    def begin(self, parent_transaction_id: int | None = None) -> int: ...
    def commit(self, transaction_id: int) -> None: ...
    def rollback(self, transaction_id: int) -> None: ...
    def undo(self) -> None: ...
    def current_term(self) -> Expr: ...

def instantiate_mvars(expr: Expr, manager: ProofManager) -> Expr: ...
def whnf(expr: Expr, manager: ProofManager) -> Expr: ...
def normalize(
    expr: Expr,
    manager: ProofManager,
    unfolding: Sequence[str] | None = None,
) -> Expr: ...
def is_def_eq(t: Expr, s: Expr, manager: ProofManager) -> bool: ...
def infer(expr: Expr, manager: ProofManager, goal: Goal | None = None) -> Expr: ...
def rewrite_def_eq(
    expr: Expr,
    old: Expr | str,
    new: Expr | str,
    manager: ProofManager,
    goal: Goal | None = None,
) -> tuple[Expr, bool]: ...

class CoreError(Exception):
    code: str

class KernelError(CoreError): ...

class KernelTypeError(KernelError):
    expected: Expr
    actual: Expr
    lhs: Expr | UnivLevel
    rhs: Expr | UnivLevel
    expr: Expr | None
    inferred_type: Expr
    mvar_id: str

class KernelStateError(KernelError):
    goal_id: str | None
    mvar_id: str
    name: str

class KernelValueError(KernelError):
    idx: int
    context_len: int
    name: str
    expected: int
    actual: int
    expr: Expr | None

class ElaborationError(CoreError): ...

class ElaborationStateError(ElaborationError):
    transaction_id: int | None
    reason: str
    goal_id: str | None

class ElaborationValueError(ElaborationError):
    expr: Expr | None
    expected: Expr
    actual: Expr
    name: str
    inferred_type: Expr

class BuilderError(CoreError):
    name: str | None


__all__ = [
    # AST classes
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
    "Environment",
    "environment",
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
    # Primitive bundle names and specifications
    "NAT_PRIMITIVE",
    "STRING_PRIMITIVE",
    "INT_PRIMITIVE",
    "FLOAT_PRIMITIVE",
    "EQ_SPEC",
    "EXISTS_SPEC",
    "LIST_SPEC",
    "NAT_SPEC",
    "NAT_ADD_SPEC",
    "NAT_SUB_SPEC",
    "NAT_MUL_SPEC",
    "NAT_MOD_SPEC",
    "NAT_DIV_SPEC",
    "NAT_LE_SPEC",
    "NAT_POW_SPEC",
    "NAT_EQB_SPEC",
    "NAT_LEB_SPEC",
    "NAT_LTB_SPEC",
    "NAT_LAND_SPEC",
    "NAT_LOR_SPEC",
    "NAT_XOR_SPEC",
    "NAT_SHIFT_LEFT_SPEC",
    "NAT_SHIFT_RIGHT_SPEC",
    "UNICODE_CODE_POINT_SPEC",
    "STRING_SPEC",
    "STRING_APPEND_SPEC",
    "STRING_LENGTH_SPEC",
    "RESULT_SPEC",
    "SUM_SPEC",
    "PY_EXCEPTION_SPEC",
    "INT_SPEC",
    "INT_ADD_SPEC",
    "INT_SUB_SPEC",
    "INT_MUL_SPEC",
    "INT_MOD_SPEC",
    "INT_DIV_SPEC",
    "INT_POW_SPEC",
    "INT_EQB_SPEC",
    "INT_LEB_SPEC",
    "INT_LTB_SPEC",
    "INT_LAND_SPEC",
    "INT_LOR_SPEC",
    "INT_XOR_SPEC",
    "INT_SHIFT_LEFT_SPEC",
    "INT_SHIFT_RIGHT_SPEC",
    "BOOL_SPEC",
    "FLOAT_SPEC",
    "FLOAT_ADD_SPEC",
    "FLOAT_SUB_SPEC",
    "FLOAT_MUL_SPEC",
    "FLOAT_DIV_SPEC",
    "FLOAT_EQB_SPEC",
    "FLOAT_LEB_SPEC",
    "FLOAT_LTB_SPEC",
    "FLOAT_REMAINDER_SPEC",
    "FLOAT_FLOOR_SPEC",
    "FLOAT_OF_INT_SPEC",
    "FLOAT_RECIPROCAL_NAT_SPEC",
    "INT_OF_FLOAT_SPEC",
    "PY_INT_SPEC",
    "PY_INT_TO_INT_SPEC",
    "PY_INT_OF_INT_SPEC",
    "PY_INT_ADD_SPEC",
    "PY_INT_SUB_SPEC",
    "PY_INT_MUL_SPEC",
    "PY_INT_DIVMOD_SPEC",
    "PY_INT_DIV_SPEC",
    "PY_INT_MOD_SPEC",
    "PY_INT_POW_SPEC",
    "PY_INT_EQB_SPEC",
    "PY_INT_LEB_SPEC",
    "PY_INT_LTB_SPEC",
    "PY_INT_GEB_SPEC",
    "PY_INT_GTB_SPEC",
    "PY_INT_NEQB_SPEC",
    "PY_INT_NEG_SPEC",
    "PY_INT_ABS_SPEC",
    "PY_INT_GCD_SPEC",
    "PY_INT_LAND_SPEC",
    "PY_INT_LOR_SPEC",
    "PY_INT_XOR_SPEC",
    "PY_INT_SHIFT_LEFT_SPEC",
    "PY_INT_SHIFT_RIGHT_SPEC",
    "PY_FLOAT_SPEC",
    "PY_FLOAT_TO_FLOAT_SPEC",
    "PY_FLOAT_OF_FLOAT_SPEC",
    "PY_FLOAT_ADD_SPEC",
    "PY_FLOAT_SUB_SPEC",
    "PY_FLOAT_MUL_SPEC",
    "PY_FLOAT_DIVMOD_SPEC",
    "PY_FLOAT_DIV_SPEC",
    "PY_FLOAT_FLOOR_DIV_SPEC",
    "PY_FLOAT_MOD_SPEC",
    "PY_FLOAT_EQB_SPEC",
    "PY_FLOAT_LEB_SPEC",
    "PY_FLOAT_LTB_SPEC",
    "PY_FLOAT_GEB_SPEC",
    "PY_FLOAT_GTB_SPEC",
    "PY_FLOAT_NEQB_SPEC",
    "PY_FLOAT_NEG_SPEC",
    "PY_FLOAT_ABS_SPEC",
    "PY_FLOAT_OF_INT_SPEC",
    "PY_INT_OF_FLOAT_SPEC",
    "OPTION_SPEC",
    "PY_STRING_SPEC",
    "PY_STRING_TO_STRING_SPEC",
    "PY_STRING_OF_STRING_SPEC",
    "PY_STRING_APPEND_SPEC",
    "PY_STRING_LENGTH_SPEC",
    "PY_STRING_GET_ITEM_SPEC",
    "PY_STRING_SLICE_SPEC",
    "PY_STRING_REPEAT_SPEC",
    # ProofManager class
    "ProofManager",
    # Error classes
    "CoreError",
    "KernelError",
    "KernelTypeError",
    "KernelStateError",
    "KernelValueError",
    "ElaborationError",
    "ElaborationStateError",
    "ElaborationValueError",
    "BuilderError",
]
