"""String declarations.

``String`` is a list of Unicode code points, matching the values of
Python ``str``: lone surrogates are ordinary code points, and
encodability (e.g. to UTF-8) is a predicate on strings rather than a
separate type. ``Bytes`` is a different type, connected by
encode/decode.

The specifications are held in Rust and re-exported here. A
specification carries no primitive information. Only naming the
bundle separately, ``environment(primitives=[STRING_PRIMITIVE])``,
marks ``String`` and its operations primitive;
``UnicodeCodePoint`` stays an ordinary inductive declaration.
"""

from .._core import (
    STRING_APPEND_SPEC,
    STRING_LENGTH_SPEC,
    STRING_SPEC,
    UNICODE_CODE_POINT_SPEC,
)

# 0x10FFFF = 1114111 in decimal, which is how the bound appears in
# tactic contexts (``le_max : Nat.le value Nat(1114111)``).
UNICODE_CODE_POINT_MAX = 0x10FFFF

__all__ = [
    "UNICODE_CODE_POINT_MAX",
    "UNICODE_CODE_POINT_SPEC",
    "STRING_SPEC",
    "STRING_APPEND_SPEC",
    "STRING_LENGTH_SPEC",
]
