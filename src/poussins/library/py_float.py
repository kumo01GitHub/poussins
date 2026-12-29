"""Python-float wrapper declarations.

Software wraps the base specification: ``PyFloat`` is its own
inductive declaration, ``PyFloat.mk (value : Float)``, wrapping
the IEEE 754 binary64 ``Float``. The specifications are held in Rust
and re-exported here. A specification carries no primitive
information; the wrapper accompanies the Float bundle (part of
the standard environment) as ordinary, non-primitive
declarations, and acceleration fires underneath on the wrapped
``Float`` literals.

``PyFloat.div`` / ``PyFloat.floorDiv`` / ``PyFloat.mod``
return ``Result PyFloat PyException`` and ``PyFloat.divmod``
the pair ``Result (Prod PyFloat PyFloat) PyException``,
following Python: the
wrapper definitions check the denominator, since IEEE ``Float``
division is closed and floor division and modulo have no IEEE
counterpart. ``PyFloat.toFloat`` / ``PyFloat.ofFloat`` are the
bridges to and from the base side. ``PyFloat.ofInt`` is Python
``float(int)``, returning ``Result PyFloat PyException``: an
oversized magnitude is the ``overflowError`` result instead of
the signed infinity ``Float.ofInt`` returns. The framework wrapper is
``PyFloat`` in ``poussins.framework.inductive_types``.
"""

from .._core import (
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
)

__all__ = [
    "PY_FLOAT_SPEC",
    "PY_FLOAT_TO_FLOAT_SPEC",
    "PY_FLOAT_OF_FLOAT_SPEC",
    "PY_FLOAT_ADD_SPEC",
    "PY_FLOAT_SUB_SPEC",
    "PY_FLOAT_MUL_SPEC",
    "PY_FLOAT_DIV_SPEC",
    "PY_FLOAT_FLOOR_DIV_SPEC",
    "PY_FLOAT_MOD_SPEC",
    "PY_FLOAT_DIVMOD_SPEC",
    "PY_FLOAT_EQB_SPEC",
    "PY_FLOAT_LEB_SPEC",
    "PY_FLOAT_LTB_SPEC",
    "PY_FLOAT_GEB_SPEC",
    "PY_FLOAT_GTB_SPEC",
    "PY_FLOAT_NEQB_SPEC",
    "PY_FLOAT_NEG_SPEC",
    "PY_FLOAT_ABS_SPEC",
    "PY_FLOAT_OF_INT_SPEC",
]
