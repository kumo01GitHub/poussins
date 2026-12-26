"""Float declarations.

The specifications are held in Rust and re-exported here. A
specification carries no primitive information: registering one
through the ordinary declare path creates a non-primitive
declaration. Only naming the bundle separately,
``environment(primitives=[FLOAT_PRIMITIVE])``, marks ``Float`` and
its operations primitive. The bundle is not part of the standard
environment.

``Float`` follows Python ``float`` semantics: arithmetic rounds
to nearest even, and ``Float.div`` returns
``Result Float PyException`` because Python raises
``ZeroDivisionError`` for a zero denominator. There are no public
comparison operations yet.
"""

from .._core import (
    FLOAT_ADD_SPEC,
    FLOAT_DIV_SPEC,
    FLOAT_MUL_SPEC,
    FLOAT_SPEC,
    FLOAT_SUB_SPEC,
)

__all__ = [
    "FLOAT_SPEC",
    "FLOAT_ADD_SPEC",
    "FLOAT_SUB_SPEC",
    "FLOAT_MUL_SPEC",
    "FLOAT_DIV_SPEC",
]
