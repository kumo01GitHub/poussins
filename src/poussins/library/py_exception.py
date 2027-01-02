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
from ._spec_helpers import (
    _string_ty,
)

PY_EXCEPTION_SPEC = InductiveSpec(
    name="PyException",
    ty=SORT_TYPE,
    constructors=(
        (
            "PyException.zeroDivisionError",
            pi((("message", _string_ty()),), const_("PyException")),
        ),
        (
            "PyException.valueError",
            pi((("message", _string_ty()),), const_("PyException")),
        ),
        (
            "PyException.indexError",
            pi((("message", _string_ty()),), const_("PyException")),
        ),
        (
            "PyException.overflowError",
            pi((("message", _string_ty()),), const_("PyException")),
        ),
    ),
)


__all__ = [
    "PY_EXCEPTION_SPEC",
]
