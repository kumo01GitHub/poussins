"""Float declarations.

The specifications are held in Rust and re-exported here. A
specification carries no primitive information: registering one
through the ordinary declare path creates a non-primitive
declaration. Only naming the bundle separately,
``environment(primitives=[FLOAT_PRIMITIVE])``, marks ``Float`` and
its operations primitive. The bundle is part of the standard
environment; the framework wrappers are ``Float`` and
``PyFloat`` in ``poussins.framework.inductive_types``.

``Float`` follows Python ``float`` semantics: arithmetic rounds
to nearest even, and ``Float.div`` / ``Float.floorDiv`` /
``Float.mod`` (Python ``/`` / ``//`` / ``%``) return
``Result Float PyException`` because Python raises
``ZeroDivisionError`` for a zero denominator. Comparisons
(``Float.eqb`` / ``Float.leb`` / ``Float.ltb`` / ``Float.geb`` /
``Float.gtb`` / ``Float.neqb``) follow Python: every comparison
with a NaN operand is false except ``Float.neqb``, which is
true, and ``-0.0`` compares equal to ``0.0``.
"""

from .._core import (
    FLOAT_ABS_SPEC,
    FLOAT_ADD_SPEC,
    FLOAT_DIV_SPEC,
    FLOAT_EQB_SPEC,
    FLOAT_FLOOR_DIV_SPEC,
    FLOAT_GEB_SPEC,
    FLOAT_GTB_SPEC,
    FLOAT_LEB_SPEC,
    FLOAT_LTB_SPEC,
    FLOAT_MOD_SPEC,
    FLOAT_MUL_SPEC,
    FLOAT_NEG_SPEC,
    FLOAT_NEQB_SPEC,
    FLOAT_SPEC,
    FLOAT_SUB_SPEC,
)

__all__ = [
    "FLOAT_ABS_SPEC",
    "FLOAT_NEG_SPEC",
    "FLOAT_NEQB_SPEC",
    "FLOAT_GTB_SPEC",
    "FLOAT_GEB_SPEC",
    "FLOAT_SPEC",
    "FLOAT_ADD_SPEC",
    "FLOAT_SUB_SPEC",
    "FLOAT_MUL_SPEC",
    "FLOAT_DIV_SPEC",
    "FLOAT_FLOOR_DIV_SPEC",
    "FLOAT_MOD_SPEC",
    "FLOAT_EQB_SPEC",
    "FLOAT_LEB_SPEC",
    "FLOAT_LTB_SPEC",
]
