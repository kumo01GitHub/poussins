"""Environment factories."""
from ..core import Environment, environment
from ..library import (
    AND_SPEC,
    BOOL_SPEC,
    EMPTY_SPEC,
    EQ_SPEC,
    EQ_SYMM_SPEC,
    EQ_TRANS_SPEC,
    EXISTS_SPEC,
    FALSE_SPEC,
    FIN_SPEC,
    LIST_SPEC,
    NAT_ADD_SPEC,
    NAT_DIV_SPEC,
    NAT_LE_SPEC,
    NAT_MOD_SPEC,
    NAT_MUL_SPEC,
    NAT_SPEC,
    NAT_SUB_SPEC,
    NOT_SPEC,
    OPTION_SPEC,
    OR_SPEC,
    PROD_SPEC,
    QUOT_LIFT_SPEC,
    QUOT_SOUND_SPEC,
    QUOT_SPEC,
    SIGMA_SPEC,
    STRING_SPEC,
    SUM_SPEC,
    TRUE_SPEC,
    UNICODE_CODE_POINT_MAX_SPEC,
    UNICODE_CODE_POINT_SPEC,
    UNIT_SPEC,
    VECTOR_SPEC,
)


def create_environment() -> Environment:
    """Create an empty environment."""
    return environment()


def create_standard_environment() -> Environment:
    """Create a standard environment with common declarations."""
    return environment(
        [
            # Equality
            EQ_SPEC,
            EQ_SYMM_SPEC,
            EQ_TRANS_SPEC,
            # Logic
            TRUE_SPEC,
            FALSE_SPEC,
            AND_SPEC,
            OR_SPEC,
            NOT_SPEC,
            EXISTS_SPEC,
            # Empty
            EMPTY_SPEC,
            # Unit
            UNIT_SPEC,
            # Boolean
            BOOL_SPEC,
            # Natural numbers
            NAT_SPEC,
            NAT_ADD_SPEC,
            NAT_SUB_SPEC,
            NAT_MUL_SPEC,
            NAT_MOD_SPEC,
            NAT_DIV_SPEC,
            NAT_LE_SPEC,
            # List
            LIST_SPEC,
            # Vector
            VECTOR_SPEC,
            # Finite
            FIN_SPEC,
            # String
            UNICODE_CODE_POINT_MAX_SPEC,
    UNICODE_CODE_POINT_SPEC,
            STRING_SPEC,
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
        ]
    )


STANDARD_ENV = create_standard_environment()
