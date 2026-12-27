"""Boolean declarations.

The specifications are held in Rust and re-exported here. A
specification carries no primitive information: registering one
through the ordinary declare path creates a non-primitive
declaration. ``Bool.and`` / ``Bool.or`` / ``Bool.not`` /
``Bool.xor`` are the mathematical boolean operations on the two
constructors, ordinary definitions accompanying the ``Nat``
bundle (so they are in the standard environment); ``Bool`` is
not primitive. They are not the Python reading of ``and`` /
``or`` / ``not``, which short-circuits and returns an operand.
"""

from .._core import (
    BOOL_AND_SPEC,
    BOOL_NOT_SPEC,
    BOOL_OR_SPEC,
    BOOL_SPEC,
    BOOL_XOR_SPEC,
)

__all__ = [
    "BOOL_SPEC",
    "BOOL_AND_SPEC",
    "BOOL_OR_SPEC",
    "BOOL_NOT_SPEC",
    "BOOL_XOR_SPEC",
]
