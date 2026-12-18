"""Error classes for Poussins."""
from .framework_error import FrameworkError
from .integration_error import IntegrationError, SparkIntegrationError
from .proof_error import ProofError
from .tactic_error import TacticError

__all__ = [
    "ProofError",
    "TacticError",
    "FrameworkError",
    "IntegrationError",
    "SparkIntegrationError",
]
