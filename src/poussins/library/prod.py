"""Direct-product declarations.

The specification is held in Rust and re-exported here. It
accompanies the Int bundle (``PyInt.divmod`` returns a
``Prod PyInt PyInt``; the Float bundle builds on it through
the String and Int bundles), so it is part of the standard
environment as an ordinary declaration.
"""

from .._core import PROD_SPEC

__all__ = ["PROD_SPEC"]
