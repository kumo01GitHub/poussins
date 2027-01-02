"""Public DSL layer: Prop, Axiom, Theorem, Example, and aliases."""
from .axiom import Axiom
from .definition import Definition
from .environment import (
    create_environment,
    create_software_environment,
    create_standard_environment,
)
from .inductive import Inductive, inductive_type
from .prop import Prop
from .standard.quot import Quot
from .theorem import (
    Corollary,
    Example,
    Fact,
    Lemma,
    Property,
    Proposition,
    Remark,
    Theorem,
)
from .type import Type

__all__ = [
    # Environment
    "create_environment",
    "create_standard_environment",
    "create_software_environment",
    # Axiom
    "Axiom",
    # Definition
    "Definition",
    # Theorem
    "Theorem",
    "Lemma",
    "Proposition",
    "Corollary",
    "Fact",
    "Remark",
    "Property",
    "Example",
    # Inductive
    "Inductive",
    "inductive_type",
    # Quotient
    "Quot",
    # Expression Wrappers
    "Prop",
    "Type",
]
