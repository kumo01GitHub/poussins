"""Boolean declarations.

The specification is held in Rust and re-exported here. A
specification carries no primitive information: registering it
through the ordinary declare path creates a non-primitive
declaration.
"""

from .._core import BOOL_SPEC

__all__ = ["BOOL_SPEC"]
