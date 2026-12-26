"""Natural number declarations.

The specifications are held in Rust and re-exported here. A
specification carries no primitive information: registering one
through the ordinary declare path creates a non-primitive
declaration. Only naming the bundle separately,
``environment(primitives=[NAT_PRIMITIVE])``, marks ``Nat`` and its
operations primitive.
"""

from .._core import (
    NAT_ADD_SPEC,
    NAT_DIV_SPEC,
    NAT_EQB_SPEC,
    NAT_GCD_SPEC,
    NAT_GEB_SPEC,
    NAT_GTB_SPEC,
    NAT_LAND_SPEC,
    NAT_LE_SPEC,
    NAT_LEB_SPEC,
    NAT_LOR_SPEC,
    NAT_LTB_SPEC,
    NAT_MOD_SPEC,
    NAT_MUL_SPEC,
    NAT_NEQB_SPEC,
    NAT_POW_SPEC,
    NAT_PRED_SPEC,
    NAT_SHIFT_LEFT_SPEC,
    NAT_SHIFT_RIGHT_SPEC,
    NAT_SPEC,
    NAT_SUB_SPEC,
    NAT_XOR_SPEC,
)

__all__ = [
    "NAT_GCD_SPEC",
    "NAT_PRED_SPEC",
    "NAT_NEQB_SPEC",
    "NAT_GTB_SPEC",
    "NAT_GEB_SPEC",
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
]
