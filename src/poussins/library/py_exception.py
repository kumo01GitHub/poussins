"""Python exception declarations.

The specification is defined in Python. Constructors
name the exact exception class; inheritance is a separate definition
over the constructors, not part of the inductive.
"""

from __future__ import annotations

from ..core import (
    SORT_TYPE,
    InductiveSpec,
    const_,
    pi,
)

PY_EXCEPTION_SPEC = InductiveSpec(
    name="PyException",
    ty=SORT_TYPE,
    constructors=(
        (
            "PyException.zeroDivisionError",
            pi((("message", const_("String")),), const_("PyException")),
        ),
        (
            "PyException.valueError",
            pi((("message", const_("String")),), const_("PyException")),
        ),
        (
            "PyException.indexError",
            pi((("message", const_("String")),), const_("PyException")),
        ),
        (
            "PyException.overflowError",
            pi((("message", const_("String")),), const_("PyException")),
        ),
    ),
)


__all__ = [
    "PY_EXCEPTION_SPEC",
]
