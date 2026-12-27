"""Python-string wrapper declarations.

``String`` is the base type, a coded character sequence
(``List UnicodeCodePoint``, surrogates included), which is also
the value domain of Python ``str``. Software wraps that base:
``PyString`` is its own inductive declaration,
``PyString.mk (value : String)``, and the Python-specific
operations are defined on it. The specifications are held in
Rust and re-exported here. A specification carries no primitive
information; the wrapper accompanies the String bundle (part of
the standard environment) as ordinary, non-primitive
declarations, and acceleration fires underneath on the wrapped
``String`` literals.

``PyString.getItem`` (Python indexing) and ``PyString.slice``
return ``Result PyString PyException``, following Python: an
out-of-range index is an ``indexError`` result and a zero slice
step is a ``valueError`` result. ``PyString.toString`` /
``PyString.ofString`` are the bridges to and from the base
side. The framework wrapper is ``PyString`` in
``poussins.framework.inductive_types``.
"""

from .._core import (
    PY_STRING_APPEND_SPEC,
    PY_STRING_GET_ITEM_SPEC,
    PY_STRING_LENGTH_SPEC,
    PY_STRING_OF_STRING_SPEC,
    PY_STRING_REPEAT_SPEC,
    PY_STRING_SLICE_SPEC,
    PY_STRING_SPEC,
    PY_STRING_TO_STRING_SPEC,
)

__all__ = [
    "PY_STRING_SPEC",
    "PY_STRING_TO_STRING_SPEC",
    "PY_STRING_OF_STRING_SPEC",
    "PY_STRING_APPEND_SPEC",
    "PY_STRING_LENGTH_SPEC",
    "PY_STRING_GET_ITEM_SPEC",
    "PY_STRING_SLICE_SPEC",
    "PY_STRING_REPEAT_SPEC",
]
