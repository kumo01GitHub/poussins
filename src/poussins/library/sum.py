"""Sum-type declarations.

The specification is held in Rust and re-exported here. A
specification carries no primitive information; ``Sum``
accompanies the Float bundle as an ordinary declaration,
where ``PyInt.pow`` needs it for its
``Result (Sum PyInt PyFloat) PyException`` result, and a
custom environment can also register ``SUM_SPEC`` directly
as an ordinary specification.
"""

from .._core import SUM_SPEC

__all__ = [
    "SUM_SPEC",
]
