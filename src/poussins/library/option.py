"""Optional-value declarations.

The specification is held in Rust and re-exported here. It
accompanies the String bundle (the slice bounds of
``PyString.slice`` are ``Option PyInt``), so it is part of the
standard environment as an ordinary declaration.
"""

from .._core import OPTION_SPEC

__all__ = ["OPTION_SPEC"]
