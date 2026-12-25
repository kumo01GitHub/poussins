"""Python exception declarations.

The specification is held in Rust and re-exported here. Constructors
name the exact exception class; inheritance is a separate definition
over the constructors, not part of the inductive.
"""

from .._core import PY_EXCEPTION_SPEC

__all__ = ["PY_EXCEPTION_SPEC"]
