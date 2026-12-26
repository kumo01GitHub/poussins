"""Standard declarations."""
from .bool import BOOL_SPEC
from .empty import EMPTY_SPEC
from .equality import EQ_SPEC, EQ_SYMM_SPEC, EQ_TRANS_SPEC
from .fin import FIN_SPEC
from .float import (
    FLOAT_ADD_SPEC,
    FLOAT_DIV_SPEC,
    FLOAT_EQB_SPEC,
    FLOAT_LEB_SPEC,
    FLOAT_LTB_SPEC,
    FLOAT_MUL_SPEC,
    FLOAT_SPEC,
    FLOAT_SUB_SPEC,
)
from .int import (
    INT_ADD_SPEC,
    INT_DIV_SPEC,
    INT_EQB_SPEC,
    INT_LAND_SPEC,
    INT_LEB_SPEC,
    INT_LOR_SPEC,
    INT_LTB_SPEC,
    INT_MOD_SPEC,
    INT_MUL_SPEC,
    INT_POW_SPEC,
    INT_PY_DIV_SPEC,
    INT_PY_MOD_SPEC,
    INT_PY_SHIFT_LEFT_SPEC,
    INT_PY_SHIFT_RIGHT_SPEC,
    INT_SHIFT_LEFT_SPEC,
    INT_SHIFT_RIGHT_SPEC,
    INT_SPEC,
    INT_SUB_SPEC,
    INT_XOR_SPEC,
)
from .list import LIST_SPEC
from .logic import (
    AND_SPEC,
    EXISTS_SPEC,
    FALSE_SPEC,
    NOT_SPEC,
    OR_SPEC,
    TRUE_SPEC,
)
from .nat import (
    NAT_ADD_SPEC,
    NAT_DIV_SPEC,
    NAT_EQB_SPEC,
    NAT_LAND_SPEC,
    NAT_LE_SPEC,
    NAT_LEB_SPEC,
    NAT_LOR_SPEC,
    NAT_LTB_SPEC,
    NAT_MOD_SPEC,
    NAT_MUL_SPEC,
    NAT_POW_SPEC,
    NAT_SHIFT_LEFT_SPEC,
    NAT_SHIFT_RIGHT_SPEC,
    NAT_SPEC,
    NAT_SUB_SPEC,
    NAT_XOR_SPEC,
)
from .option import OPTION_SPEC
from .prod import PROD_SPEC
from .py_exception import PY_EXCEPTION_SPEC
from .quot import (
    QUOT_LIFT_SPEC,
    QUOT_SOUND_SPEC,
    QUOT_SPEC,
)
from .result import RESULT_SPEC
from .sigma import SIGMA_SPEC
from .string import (
    STRING_APPEND_SPEC,
    STRING_LENGTH_SPEC,
    STRING_SPEC,
    UNICODE_CODE_POINT_SPEC,
)
from .sum import SUM_SPEC
from .unit import UNIT_SPEC
from .vector import VECTOR_SPEC

__all__ = [
    # Inductive declarations
    "EQ_SPEC",
    "EQ_SYMM_SPEC",
    "EQ_TRANS_SPEC",
    "TRUE_SPEC",
    "FALSE_SPEC",
    "AND_SPEC",
    "OR_SPEC",
    "NOT_SPEC",
    "EXISTS_SPEC",
    "EMPTY_SPEC",
    "UNIT_SPEC",
    "BOOL_SPEC",
    "NAT_SPEC",
    "NAT_ADD_SPEC",
    "NAT_SUB_SPEC",
    "NAT_MUL_SPEC",
    "NAT_DIV_SPEC",
    "NAT_LE_SPEC",
    "NAT_MOD_SPEC",
    "NAT_POW_SPEC",
    "NAT_EQB_SPEC",
    "NAT_LEB_SPEC",
    "NAT_LTB_SPEC",
    "NAT_LAND_SPEC",
    "NAT_LOR_SPEC",
    "NAT_XOR_SPEC",
    "NAT_SHIFT_LEFT_SPEC",
    "NAT_SHIFT_RIGHT_SPEC",
    "LIST_SPEC",
    "VECTOR_SPEC",
    "FIN_SPEC",
    "PROD_SPEC",
    "SIGMA_SPEC",
    "SUM_SPEC",
    "OPTION_SPEC",
    "UNICODE_CODE_POINT_SPEC",
    "STRING_SPEC",
    "STRING_APPEND_SPEC",
    "STRING_LENGTH_SPEC",
    "RESULT_SPEC",
    "PY_EXCEPTION_SPEC",
    "INT_SPEC",
    "INT_ADD_SPEC",
    "INT_SUB_SPEC",
    "INT_MUL_SPEC",
    "INT_MOD_SPEC",
    "INT_DIV_SPEC",
    "INT_PY_DIV_SPEC",
    "INT_PY_MOD_SPEC",
    "INT_POW_SPEC",
    "INT_EQB_SPEC",
    "INT_LEB_SPEC",
    "INT_LTB_SPEC",
    "INT_LAND_SPEC",
    "INT_LOR_SPEC",
    "INT_XOR_SPEC",
    "INT_SHIFT_LEFT_SPEC",
    "INT_SHIFT_RIGHT_SPEC",
    "INT_PY_SHIFT_LEFT_SPEC",
    "INT_PY_SHIFT_RIGHT_SPEC",
    "FLOAT_SPEC",
    "FLOAT_ADD_SPEC",
    "FLOAT_SUB_SPEC",
    "FLOAT_MUL_SPEC",
    "FLOAT_DIV_SPEC",
    "FLOAT_EQB_SPEC",
    "FLOAT_LEB_SPEC",
    "FLOAT_LTB_SPEC",
    # Quotient declarations
    "QUOT_SPEC",
    "QUOT_LIFT_SPEC",
    "QUOT_SOUND_SPEC",
]
