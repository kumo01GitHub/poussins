"""Error classes for Poussins."""

from .core_error import CoreError, KernelError, KernelTypeError, KernelStateError, KernelValueError, BuilderError
from .framework_error import FrameworkError
from .integration_error import IntegrationError, SparkIntegrationError
from .proof_error import ProofError
from .tactic_error import TacticError

__all__ = [
    "CoreError",
    "KernelError",
    "KernelTypeError",
    "KernelStateError",
    "KernelValueError",
    "BuilderError",
    "ProofError",
    "TacticError",
    "FrameworkError",
    "IntegrationError",
    "SparkIntegrationError",
]
