"""Environment factories."""
from contextvars import ContextVar

from ..core import (
    FLOAT_PRIMITIVE,
    INT_PRIMITIVE,
    NAT_PRIMITIVE,
    STRING_PRIMITIVE,
    Environment,
    environment,
)
from ..library import (
    AND_SPEC,
    EMPTY_SPEC,
    FALSE_SPEC,
    FIN_SPEC,
    NOT_SPEC,
    OR_SPEC,
    PROD_SPEC,
    PY_BOOL_AND_SPEC,
    PY_BOOL_EQB_PY_INT_SPEC,
    PY_BOOL_NOT_SPEC,
    PY_BOOL_OF_BOOL_SPEC,
    PY_BOOL_OF_PY_INT_SPEC,
    PY_BOOL_OR_SPEC,
    PY_BOOL_SPEC,
    PY_BOOL_TO_BOOL_SPEC,
    PY_BOOL_TO_PY_INT_SPEC,
    PY_BOOL_XOR_SPEC,
    PY_EXCEPTION_SPEC,
    PY_FLOAT_ABS_SPEC,
    PY_FLOAT_ADD_SPEC,
    PY_FLOAT_DIV_SPEC,
    PY_FLOAT_DIVMOD_SPEC,
    PY_FLOAT_EQB_SPEC,
    PY_FLOAT_FLOOR_DIV_SPEC,
    PY_FLOAT_GEB_SPEC,
    PY_FLOAT_GTB_SPEC,
    PY_FLOAT_LEB_SPEC,
    PY_FLOAT_LTB_SPEC,
    PY_FLOAT_MOD_SPEC,
    PY_FLOAT_MUL_SPEC,
    PY_FLOAT_NEG_SPEC,
    PY_FLOAT_NEQB_SPEC,
    PY_FLOAT_OF_FLOAT_SPEC,
    PY_FLOAT_OF_INT_SPEC,
    PY_FLOAT_SPEC,
    PY_FLOAT_SUB_SPEC,
    PY_FLOAT_TO_FLOAT_SPEC,
    PY_INT_ABS_SPEC,
    PY_INT_ADD_SPEC,
    PY_INT_DIV_SPEC,
    PY_INT_DIVMOD_SPEC,
    PY_INT_EQB_SPEC,
    PY_INT_GCD_SPEC,
    PY_INT_GEB_SPEC,
    PY_INT_GTB_SPEC,
    PY_INT_LAND_SPEC,
    PY_INT_LEB_SPEC,
    PY_INT_LOR_SPEC,
    PY_INT_LTB_SPEC,
    PY_INT_MOD_SPEC,
    PY_INT_MUL_SPEC,
    PY_INT_NEG_SPEC,
    PY_INT_NEQB_SPEC,
    PY_INT_OF_FLOAT_SPEC,
    PY_INT_OF_INT_SPEC,
    PY_INT_POW_SPEC,
    PY_INT_SHIFT_LEFT_SPEC,
    PY_INT_SHIFT_RIGHT_SPEC,
    PY_INT_SPEC,
    PY_INT_SUB_SPEC,
    PY_INT_TO_INT_SPEC,
    PY_INT_XOR_SPEC,
    PY_STRING_APPEND_SPEC,
    PY_STRING_GET_ITEM_SPEC,
    PY_STRING_LENGTH_SPEC,
    PY_STRING_OF_STRING_SPEC,
    PY_STRING_REPEAT_SPEC,
    PY_STRING_SLICE_SPEC,
    PY_STRING_SPEC,
    PY_STRING_TO_STRING_SPEC,
    QUOT_LIFT_SPEC,
    QUOT_SOUND_SPEC,
    QUOT_SPEC,
    RESULT_SPEC,
    SIGMA_SPEC,
    SUM_SPEC,
    TRUE_SPEC,
    UNIT_SPEC,
    VECTOR_SPEC,
)
from ..library.py_string import (
    PY_STRING_CLAMP_INT_AUX_SPEC,
    PY_STRING_DROP_AUX_SPEC,
    PY_STRING_NAT_OF_INT_AUX_SPEC,
    PY_STRING_NTH_AUX_SPEC,
    PY_STRING_REPEAT_AUX_SPEC,
    PY_STRING_REVERSE_AUX_SPEC,
    PY_STRING_STRIDED_AUX_SPEC,
)

# The current environment, held implicitly for framework wrappers.
# Set when an environment is created (``create_environment`` /
# ``create_standard_environment`` / ``create_software_environment``),
# and on a Spark worker when the broadcast environment is received
# and the worker environment is created from it. ``None`` until an
# environment is created. Internal: users do not touch this
# directly; framework wrappers read it when no ``env`` is passed.
_current_env: ContextVar[Environment | None] = ContextVar(
    "_current_env", default=None
)

_PRIMITIVES = [
    NAT_PRIMITIVE,
    STRING_PRIMITIVE,
    INT_PRIMITIVE,
    FLOAT_PRIMITIVE,
]

# Ordinary specifications of the standard environment, in
# dependency order. ``Prod``, ``Sum``, and ``Result`` are
# general types, defined in the Python library, and stay in
# the standard environment.
_STANDARD_SPECS = [
    # Logic
    TRUE_SPEC,
    FALSE_SPEC,
    AND_SPEC,
    OR_SPEC,
    NOT_SPEC,
    # Empty
    EMPTY_SPEC,
    # Unit
    UNIT_SPEC,
    # Vector
    VECTOR_SPEC,
    # Finite
    FIN_SPEC,
    # Sigma
    SIGMA_SPEC,
    # Prod / Sum / Result
    PROD_SPEC,
    SUM_SPEC,
    RESULT_SPEC,
    # Quotient
    QUOT_SPEC,
    QUOT_LIFT_SPEC,
    QUOT_SOUND_SPEC,
]

# Standard-side specifications the software declarations depend
# on, beyond what the primitive bundles bring. The software
# declarations reference ``Bool``, ``Nat``, ``Int``, ``Float``,
# ``String`` (with ``UnicodeCodePoint``), ``List``, and
# ``Option`` with their operations, which enter as sets
# through the primitive bundles, and ``Prod``, ``Sum``, and
# ``Result``, which enter as ordinary specifications. The
# logic connectives (``True``, ``False``, ``And``, ``Or``,
# ``Not``) also enter as ordinary specifications: no software
# declaration references them, but stating a property as a
# compound proposition needs them. Standard declarations
# nothing on the software side references and properties do
# not need -- ``Empty``, ``Unit``, ``Vector``, ``Fin``,
# ``Sigma``, and ``Quot`` -- do not enter the software
# environment: it is not an extension of the standard
# environment.
_SOFTWARE_DEPENDENCY_SPECS = [
    # Logic
    TRUE_SPEC,
    FALSE_SPEC,
    AND_SPEC,
    OR_SPEC,
    NOT_SPEC,
    # Prod / Sum / Result
    PROD_SPEC,
    SUM_SPEC,
    RESULT_SPEC,
]

# Software (Python-semantics) specifications, in dependency
# order. They are defined in the Python library and enter only
# the software environment, not the standard environment.
# ``PyInt.pow`` and the Int/Float Python readings come last:
# they need both the ``PyInt`` and ``PyFloat`` declarations.
_SOFTWARE_SPECS = [
    PY_EXCEPTION_SPEC,
    # PyInt
    PY_INT_SPEC,
    PY_INT_TO_INT_SPEC,
    PY_INT_OF_INT_SPEC,
    PY_INT_ADD_SPEC,
    PY_INT_SUB_SPEC,
    PY_INT_MUL_SPEC,
    PY_INT_DIV_SPEC,
    PY_INT_MOD_SPEC,
    PY_INT_DIVMOD_SPEC,
    PY_INT_EQB_SPEC,
    PY_INT_LEB_SPEC,
    PY_INT_LTB_SPEC,
    PY_INT_GEB_SPEC,
    PY_INT_GTB_SPEC,
    PY_INT_NEQB_SPEC,
    PY_INT_NEG_SPEC,
    PY_INT_ABS_SPEC,
    PY_INT_GCD_SPEC,
    PY_INT_LAND_SPEC,
    PY_INT_LOR_SPEC,
    PY_INT_XOR_SPEC,
    PY_INT_SHIFT_LEFT_SPEC,
    PY_INT_SHIFT_RIGHT_SPEC,
    # PyBool (needs PyInt for the int bridges)
    PY_BOOL_SPEC,
    PY_BOOL_TO_BOOL_SPEC,
    PY_BOOL_OF_BOOL_SPEC,
    PY_BOOL_TO_PY_INT_SPEC,
    PY_BOOL_OF_PY_INT_SPEC,
    PY_BOOL_AND_SPEC,
    PY_BOOL_OR_SPEC,
    PY_BOOL_XOR_SPEC,
    PY_BOOL_NOT_SPEC,
    PY_BOOL_EQB_PY_INT_SPEC,
    # PyString (auxiliary definitions first)
    PY_STRING_SPEC,
    PY_STRING_NTH_AUX_SPEC,
    PY_STRING_DROP_AUX_SPEC,
    PY_STRING_REVERSE_AUX_SPEC,
    PY_STRING_STRIDED_AUX_SPEC,
    PY_STRING_REPEAT_AUX_SPEC,
    PY_STRING_NAT_OF_INT_AUX_SPEC,
    PY_STRING_CLAMP_INT_AUX_SPEC,
    PY_STRING_TO_STRING_SPEC,
    PY_STRING_OF_STRING_SPEC,
    PY_STRING_APPEND_SPEC,
    PY_STRING_LENGTH_SPEC,
    PY_STRING_GET_ITEM_SPEC,
    PY_STRING_SLICE_SPEC,
    PY_STRING_REPEAT_SPEC,
    # PyFloat
    PY_FLOAT_SPEC,
    PY_FLOAT_TO_FLOAT_SPEC,
    PY_FLOAT_OF_FLOAT_SPEC,
    PY_FLOAT_ADD_SPEC,
    PY_FLOAT_SUB_SPEC,
    PY_FLOAT_MUL_SPEC,
    PY_FLOAT_DIV_SPEC,
    PY_FLOAT_FLOOR_DIV_SPEC,
    PY_FLOAT_MOD_SPEC,
    PY_FLOAT_DIVMOD_SPEC,
    PY_FLOAT_EQB_SPEC,
    PY_FLOAT_LEB_SPEC,
    PY_FLOAT_LTB_SPEC,
    PY_FLOAT_GEB_SPEC,
    PY_FLOAT_GTB_SPEC,
    PY_FLOAT_NEQB_SPEC,
    PY_FLOAT_NEG_SPEC,
    PY_FLOAT_ABS_SPEC,
    # Crossings between PyInt and PyFloat
    PY_INT_POW_SPEC,
    PY_FLOAT_OF_INT_SPEC,
    PY_INT_OF_FLOAT_SPEC,
]


def create_environment() -> Environment:
    """Create an empty environment and make it the current one."""
    env = environment()
    _current_env.set(env)
    return env


def create_standard_environment() -> Environment:
    """Create a standard environment with common declarations.

    ``Nat``, ``String``, ``Int``, and ``Float`` enter as primitive
    bundles, named separately from the ordinary specifications.
    The bundles also provide ``Eq``, ``Exists``, ``Bool``,
    ``List``, and ``Option``; ``Prod``, ``Sum``, and ``Result``
    enter as ordinary specifications from the Python library. The
    software wrappers ``PyBool``, ``PyInt``, ``PyFloat``, and ``PyString``
    are not included: use ``create_software_environment`` for
    Python-semantics declarations.
    """
    env = environment(primitives=_PRIMITIVES, specs=_STANDARD_SPECS)
    _current_env.set(env)
    return env


def create_software_environment() -> Environment:
    """Create a software environment and make it the current one.

    The Python-semantics declarations -- ``PyException`` and the
    software wrappers ``PyBool``, ``PyInt``, ``PyFloat``, and
    ``PyString`` with their operations, defined in the Python
    library as ordinary, non-primitive declarations wrapping the
    canonical types -- plus the standard-side declarations they
    depend on. It is not an extension of the standard
    environment: standard declarations nothing on the software
    side references (the logic connectives, ``Empty``, ``Unit``,
    ``Vector``, ``Fin``, ``Sigma``, ``Quot``) are not included.
    All four primitive bundles are needed, since the wrappers
    wrap ``Bool``/``Nat``/``Int``/``Float``/``String`` values and
    compose their operations.
    """
    env = environment(
        primitives=_PRIMITIVES,
        specs=[*_SOFTWARE_DEPENDENCY_SPECS, *_SOFTWARE_SPECS],
    )
    _current_env.set(env)
    return env
