"""Integer declarations.

The specifications are held in Rust and re-exported here. A
specification carries no primitive information: registering one
through the ordinary declare path creates a non-primitive
declaration. Only naming the bundle separately,
``environment(primitives=[INT_PRIMITIVE])``, marks ``Int`` and its
operations primitive. The bundle is not part of the standard
environment.

``Int.div`` / ``Int.mod`` are the mathematical floor-division
operations (``Int.div a 0 = 0``, ``Int.mod a 0 = 0``);
``Int.pyDiv`` / ``Int.pyMod`` are the Python-semantics operations
returning ``Result Int PyException``.
"""

from .._core import (
    INT_ADD_SPEC,
    INT_DIV_SPEC,
    INT_MOD_SPEC,
    INT_MUL_SPEC,
    INT_PY_DIV_SPEC,
    INT_PY_MOD_SPEC,
    INT_SPEC,
    INT_SUB_SPEC,
)

__all__ = [
    "INT_SPEC",
    "INT_ADD_SPEC",
    "INT_SUB_SPEC",
    "INT_MUL_SPEC",
    "INT_MOD_SPEC",
    "INT_DIV_SPEC",
    "INT_PY_DIV_SPEC",
    "INT_PY_MOD_SPEC",
]
