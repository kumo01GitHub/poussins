"""Integer declarations.

The specifications are held in Rust and re-exported here. A
specification carries no primitive information: registering one
through the ordinary declare path creates a non-primitive
declaration. Only naming the bundle separately,
``environment(primitives=[INT_PRIMITIVE])``, marks ``Int`` and its
operations primitive. The bundle is part of the standard
environment; the framework wrappers are ``Int`` and ``PyInt``
in ``poussins.framework.standard`` and
``poussins.framework.software`` respectively.

``Int.div`` / ``Int.mod`` are the mathematical floor-division
operations (``Int.div a 0 = 0``, ``Int.mod a 0 = 0``). There are
no Python-semantics operations on ``Int``; the Python readings
are ordinary definitions on ``PyInt`` composing these
operations. ``Int.ofFloat`` truncates a ``Float`` toward zero
as an ``Option Int``, with ``Option.none`` for an infinity or
a NaN; it accompanies the Float bundle, which brings this
bundle in.
"""

from .._core import (
    INT_ABS_SPEC,
    INT_ADD_SPEC,
    INT_DIV_SPEC,
    INT_EQB_SPEC,
    INT_GCD_SPEC,
    INT_GEB_SPEC,
    INT_GTB_SPEC,
    INT_LAND_SPEC,
    INT_LEB_SPEC,
    INT_LOR_SPEC,
    INT_LTB_SPEC,
    INT_MOD_SPEC,
    INT_MUL_SPEC,
    INT_NEG_SPEC,
    INT_NEQB_SPEC,
    INT_OF_FLOAT_SPEC,
    INT_POW_SPEC,
    INT_SHIFT_LEFT_SPEC,
    INT_SHIFT_RIGHT_SPEC,
    INT_SPEC,
    INT_SUB_SPEC,
    INT_XOR_SPEC,
)

__all__ = [
    "INT_GCD_SPEC",
    "INT_ABS_SPEC",
    "INT_NEG_SPEC",
    "INT_NEQB_SPEC",
    "INT_GTB_SPEC",
    "INT_GEB_SPEC",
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
    "INT_OF_FLOAT_SPEC",
]
