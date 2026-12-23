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
    NAT_LE_SPEC,
    NAT_MOD_SPEC,
    NAT_MUL_SPEC,
    NAT_SPEC,
    NAT_SUB_SPEC,
)

__all__ = [
    "NAT_SPEC",
    "NAT_ADD_SPEC",
    "NAT_SUB_SPEC",
    "NAT_MUL_SPEC",
    "NAT_MOD_SPEC",
    "NAT_DIV_SPEC",
    "NAT_LE_SPEC",
]
