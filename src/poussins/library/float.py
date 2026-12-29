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
``Float.remainder`` is the IEEE remainder, exact with the
quotient rounded to nearest even, and ``Float.floor``
rounds toward negative infinity. There is no canonical
floor division, modulo, or truncated remainder: those are
not IEEE operations. ``Float.ofInt`` converts an integer
to binary64, nearest even, with a signed infinity when the
magnitude is too large. ``Float.reciprocalNat`` is the exact
reciprocal ``1 / n`` of a ``Nat`` rounded to binary64
(positive infinity at ``n = 0``). The Python readings live on
``PyFloat`` as ordinary definitions composing these
operations. Comparisons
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
    FLOAT_FLOOR_SPEC,
    FLOAT_GEB_SPEC,
    FLOAT_GTB_SPEC,
    FLOAT_LEB_SPEC,
    FLOAT_LTB_SPEC,
    FLOAT_MUL_SPEC,
    FLOAT_NEG_SPEC,
    FLOAT_NEQB_SPEC,
    FLOAT_OF_INT_SPEC,
    FLOAT_RECIPROCAL_NAT_SPEC,
    FLOAT_REMAINDER_SPEC,
    FLOAT_SPEC,
    FLOAT_SUB_SPEC,
)

__all__ = [
    "FLOAT_ABS_SPEC",
    "FLOAT_NEG_SPEC",
    "FLOAT_NEQB_SPEC",
    "FLOAT_REMAINDER_SPEC",
    "FLOAT_GTB_SPEC",
    "FLOAT_GEB_SPEC",
    "FLOAT_SPEC",
    "FLOAT_ADD_SPEC",
    "FLOAT_SUB_SPEC",
    "FLOAT_MUL_SPEC",
    "FLOAT_DIV_SPEC",
    "FLOAT_EQB_SPEC",
    "FLOAT_FLOOR_SPEC",
    "FLOAT_LEB_SPEC",
    "FLOAT_LTB_SPEC",
    "FLOAT_OF_INT_SPEC",
    "FLOAT_RECIPROCAL_NAT_SPEC",
]
