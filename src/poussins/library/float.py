"""Float declarations.

The specifications are held in Rust and re-exported here. A
specification carries no primitive information: registering one
through the ordinary declare path creates a non-primitive
declaration. Only naming the bundle separately,
``environment(primitives=[FLOAT_PRIMITIVE])``, marks ``Float`` and
its operations primitive. The bundle is part of the standard
environment; the framework wrappers are ``Float`` and
``PyFloat`` in ``poussins.framework.inductive_types``.

``Float`` is IEEE 754 binary64 pure: arithmetic rounds to
nearest even and every operation is closed, so ``Float.div``
by zero gives a signed infinity (NaN for ``0.0 / 0.0``).
``Float.floorDiv`` is the exact floor of the quotient,
``Float.mod`` the exact remainder with the sign of the
denominator, ``Float.rem`` the truncated remainder,
``Float.floor`` rounding toward negative infinity, and
``Float.reciprocalNat`` the exact reciprocal ``1 / n`` of a
``Nat`` rounded to binary64 (positive infinity at ``n = 0``).
The Python
readings live on ``PyFloat`` as ordinary definitions composing
these operations. Comparisons
(``Float.eqb`` / ``Float.leb`` / ``Float.ltb`` / ``Float.geb`` /
``Float.gtb`` / ``Float.neqb``) are the IEEE comparisons: every
comparison with a NaN operand is false except ``Float.neqb``,
which is true, and ``-0.0`` compares equal to ``0.0``.
"""

from .._core import (
    FLOAT_ABS_SPEC,
    FLOAT_ADD_SPEC,
    FLOAT_DIV_SPEC,
    FLOAT_EQB_SPEC,
    FLOAT_FLOOR_DIV_SPEC,
    FLOAT_FLOOR_SPEC,
    FLOAT_GEB_SPEC,
    FLOAT_GTB_SPEC,
    FLOAT_LEB_SPEC,
    FLOAT_LTB_SPEC,
    FLOAT_MOD_SPEC,
    FLOAT_MUL_SPEC,
    FLOAT_NEG_SPEC,
    FLOAT_NEQB_SPEC,
    FLOAT_RECIPROCAL_NAT_SPEC,
    FLOAT_REM_SPEC,
    FLOAT_SPEC,
    FLOAT_SUB_SPEC,
)

__all__ = [
    "FLOAT_ABS_SPEC",
    "FLOAT_NEG_SPEC",
    "FLOAT_NEQB_SPEC",
    "FLOAT_REM_SPEC",
    "FLOAT_GTB_SPEC",
    "FLOAT_GEB_SPEC",
    "FLOAT_SPEC",
    "FLOAT_ADD_SPEC",
    "FLOAT_SUB_SPEC",
    "FLOAT_MUL_SPEC",
    "FLOAT_DIV_SPEC",
    "FLOAT_EQB_SPEC",
    "FLOAT_FLOOR_DIV_SPEC",
    "FLOAT_FLOOR_SPEC",
    "FLOAT_LEB_SPEC",
    "FLOAT_LTB_SPEC",
    "FLOAT_MOD_SPEC",
    "FLOAT_RECIPROCAL_NAT_SPEC",
]
