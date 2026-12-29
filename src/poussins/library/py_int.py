"""Python-integer wrapper declarations.

Software wraps mathematics: ``PyInt`` is its own inductive
declaration, ``PyInt.mk (value : Int)``, wrapping the
mathematical ``Int``. The specifications are held in Rust and
re-exported here. A specification carries no primitive
information; the wrapper accompanies the Int bundle (part of
the standard environment) as ordinary, non-primitive
declarations, and acceleration fires underneath on the wrapped
``Int`` literals.

``PyInt.div`` / ``PyInt.mod`` / ``PyInt.divmod`` (the pair,
``Result (Prod PyInt PyInt) PyException``) / ``PyInt.shiftLeft`` /
``PyInt.shiftRight`` return ``Result PyInt PyException``,
following Python. ``PyInt.pow`` returns ``Result (Sum PyInt
PyFloat) PyException``: a non-negative exponent gives the exact
``PyInt`` power, a negative exponent the correctly rounded
``PyFloat`` reciprocal power, and a zero base at a negative
exponent the zero-division error. It needs ``Sum`` and the
``Float`` declarations, so it accompanies the Float bundle
rather than the Int bundle, where its dependencies are
complete. ``PyInt.toInt`` / ``PyInt.ofInt`` are the
bridges to and from the mathematical side. ``PyInt.ofFloat``
is Python ``int(float)``, returning ``Result PyInt
PyException``: truncation toward zero, with an infinity the
``overflowError`` result and a NaN the ``valueError`` result;
it accompanies the Float bundle. The framework
wrapper is ``PyInt`` in ``poussins.framework.inductive_types``.
"""

from .._core import (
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
)

__all__ = [
    "PY_INT_SPEC",
    "PY_INT_TO_INT_SPEC",
    "PY_INT_OF_INT_SPEC",
    "PY_INT_ADD_SPEC",
    "PY_INT_SUB_SPEC",
    "PY_INT_MUL_SPEC",
    "PY_INT_DIV_SPEC",
    "PY_INT_MOD_SPEC",
    "PY_INT_DIVMOD_SPEC",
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
    "PY_INT_OF_FLOAT_SPEC",
]
