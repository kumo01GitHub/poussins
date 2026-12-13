"""Error classes for Poussins."""
from .._core import (
    BuilderError,
    CoreError,
    KernelError,
    KernelStateError,
    KernelTypeError,
    KernelValueError,
)
from .framework_error import FrameworkError
from .integration_error import IntegrationError, SparkIntegrationError
from .proof_error import ProofError
from .tactic_error import TacticError

__all__ = [
    "BuilderError",
    "CoreError",
    "FrameworkError",
    "IntegrationError",
    "KernelError",
    "KernelStateError",
    "KernelTypeError",
    "KernelValueError",
    "ProofError",
    "SparkIntegrationError",
    "TacticError",
]
