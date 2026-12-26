"""Environment factories."""
from ..core import (
    FLOAT_PRIMITIVE,
    INT_PRIMITIVE,
    NAT_PRIMITIVE,
    STRING_PRIMITIVE,
    Environment,
    environment,
)
from ..library import (
    AND_SPEC,
    EMPTY_SPEC,
    EQ_SYMM_SPEC,
    EQ_TRANS_SPEC,
    FALSE_SPEC,
    FIN_SPEC,
    NOT_SPEC,
    OPTION_SPEC,
    OR_SPEC,
    PROD_SPEC,
    QUOT_LIFT_SPEC,
    QUOT_SOUND_SPEC,
    QUOT_SPEC,
    SIGMA_SPEC,
    SUM_SPEC,
    TRUE_SPEC,
    UNIT_SPEC,
    VECTOR_SPEC,
)


def create_environment() -> Environment:
    """Create an empty environment."""
    return environment()


def create_standard_environment() -> Environment:
    """Create a standard environment with common declarations.

    ``Nat``, ``String``, ``Int``, and ``Float`` enter as primitive
    bundles, named separately from the ordinary specifications.
    The bundles also provide ``Eq``, ``Exists``, ``Bool``,
    ``List``, ``Result``, and ``PyException``.
    """
    return environment(
        primitives=[
            NAT_PRIMITIVE,
            STRING_PRIMITIVE,
            INT_PRIMITIVE,
            FLOAT_PRIMITIVE,
        ],
        specs=[
            # Equality (Eq itself comes from the primitive bundles)
            EQ_SYMM_SPEC,
            EQ_TRANS_SPEC,
            # Logic
            TRUE_SPEC,
            FALSE_SPEC,
            AND_SPEC,
            OR_SPEC,
            NOT_SPEC,
            # Empty
            EMPTY_SPEC,
            # Unit
            UNIT_SPEC,
            # Vector
            VECTOR_SPEC,
            # Finite
            FIN_SPEC,
            # Product
            PROD_SPEC,
            # Sigma
            SIGMA_SPEC,
            # Sum
            SUM_SPEC,
            # Option
            OPTION_SPEC,
            # Quotient
            QUOT_SPEC,
            QUOT_LIFT_SPEC,
            QUOT_SOUND_SPEC,
        ],
    )


STANDARD_ENV = create_standard_environment()
