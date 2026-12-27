//! Bundle specifications held in Rust.
//!
//! This module holds the `Spec` definitions (`LazyLock` statics) and
//! registers them with Python. Bundle assembly and registration live
//! in `builders::primitive`;
//! the expression-construction helpers used inside the specifications
//! live in `builders::expr::spec_expr`. A specification carries no
//! primitive information: which entries are primitive is decided by
//! the bundle definition, and Python only chooses whether to enable
//! a bundle when building an environment.

#[path = "bool.rs"]
pub(crate) mod bool_;
pub(crate) mod eq;
pub(crate) mod exists;
pub(crate) mod float;
pub(crate) mod int;
pub(crate) mod list;
pub(crate) mod nat;
pub(crate) mod py_exception;
pub(crate) mod py_float;
pub(crate) mod py_int;
pub(crate) mod result;
pub(crate) mod string;

use pyo3::prelude::*;

/// Bundle specifications are public and re-exported from the Python
/// library modules. A specification carries no primitive
/// information: registering one through the ordinary declare path
/// creates a non-primitive declaration.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("BOOL_SPEC", bool_::BOOL_SPEC.clone())?;
    m.add("BOOL_AND_SPEC", bool_::BOOL_AND_SPEC.clone())?;
    m.add("BOOL_OR_SPEC", bool_::BOOL_OR_SPEC.clone())?;
    m.add("BOOL_NOT_SPEC", bool_::BOOL_NOT_SPEC.clone())?;
    m.add("BOOL_XOR_SPEC", bool_::BOOL_XOR_SPEC.clone())?;
    m.add("EQ_SPEC", eq::EQ_SPEC.clone())?;
    m.add("EXISTS_SPEC", exists::EXISTS_SPEC.clone())?;
    m.add("LIST_SPEC", list::LIST_SPEC.clone())?;
    m.add("NAT_SPEC", nat::NAT_SPEC.clone())?;
    m.add("NAT_ADD_SPEC", nat::NAT_ADD_SPEC.clone())?;
    m.add("NAT_SUB_SPEC", nat::NAT_SUB_SPEC.clone())?;
    m.add("NAT_MUL_SPEC", nat::NAT_MUL_SPEC.clone())?;
    m.add("NAT_MOD_SPEC", nat::NAT_MOD_SPEC.clone())?;
    m.add("NAT_DIV_SPEC", nat::NAT_DIV_SPEC.clone())?;
    m.add("NAT_LE_SPEC", nat::NAT_LE_SPEC.clone())?;
    m.add("NAT_POW_SPEC", nat::NAT_POW_SPEC.clone())?;
    m.add("NAT_EQB_SPEC", nat::NAT_EQB_SPEC.clone())?;
    m.add("NAT_LEB_SPEC", nat::NAT_LEB_SPEC.clone())?;
    m.add("NAT_LTB_SPEC", nat::NAT_LTB_SPEC.clone())?;
    m.add("NAT_GEB_SPEC", nat::NAT_GEB_SPEC.clone())?;
    m.add("NAT_GTB_SPEC", nat::NAT_GTB_SPEC.clone())?;
    m.add("NAT_NEQB_SPEC", nat::NAT_NEQB_SPEC.clone())?;
    m.add("NAT_PRED_SPEC", nat::NAT_PRED_SPEC.clone())?;
    m.add("NAT_GCD_SPEC", nat::NAT_GCD_SPEC.clone())?;
    m.add("NAT_LAND_SPEC", nat::NAT_LAND_SPEC.clone())?;
    m.add("NAT_LOR_SPEC", nat::NAT_LOR_SPEC.clone())?;
    m.add("NAT_XOR_SPEC", nat::NAT_XOR_SPEC.clone())?;
    m.add("NAT_SHIFT_LEFT_SPEC", nat::NAT_SHIFT_LEFT_SPEC.clone())?;
    m.add("NAT_SHIFT_RIGHT_SPEC", nat::NAT_SHIFT_RIGHT_SPEC.clone())?;
    m.add(
        "UNICODE_CODE_POINT_SPEC",
        string::UNICODE_CODE_POINT_SPEC.clone(),
    )?;
    m.add("STRING_SPEC", string::STRING_SPEC.clone())?;
    m.add("STRING_APPEND_SPEC", string::STRING_APPEND_SPEC.clone())?;
    m.add("STRING_LENGTH_SPEC", string::STRING_LENGTH_SPEC.clone())?;
    m.add("RESULT_SPEC", result::RESULT_SPEC.clone())?;
    m.add("PY_EXCEPTION_SPEC", py_exception::PY_EXCEPTION_SPEC.clone())?;
    m.add("INT_SPEC", int::INT_SPEC.clone())?;
    m.add("INT_ADD_SPEC", int::INT_ADD_SPEC.clone())?;
    m.add("INT_SUB_SPEC", int::INT_SUB_SPEC.clone())?;
    m.add("INT_MUL_SPEC", int::INT_MUL_SPEC.clone())?;
    m.add("INT_MOD_SPEC", int::INT_MOD_SPEC.clone())?;
    m.add("INT_DIV_SPEC", int::INT_DIV_SPEC.clone())?;
    m.add("INT_PY_DIV_SPEC", int::INT_PY_DIV_SPEC.clone())?;
    m.add("INT_PY_MOD_SPEC", int::INT_PY_MOD_SPEC.clone())?;
    m.add("INT_POW_SPEC", int::INT_POW_SPEC.clone())?;
    m.add("INT_EQB_SPEC", int::INT_EQB_SPEC.clone())?;
    m.add("INT_LEB_SPEC", int::INT_LEB_SPEC.clone())?;
    m.add("INT_LTB_SPEC", int::INT_LTB_SPEC.clone())?;
    m.add("INT_GEB_SPEC", int::INT_GEB_SPEC.clone())?;
    m.add("INT_GTB_SPEC", int::INT_GTB_SPEC.clone())?;
    m.add("INT_NEQB_SPEC", int::INT_NEQB_SPEC.clone())?;
    m.add("INT_NEG_SPEC", int::INT_NEG_SPEC.clone())?;
    m.add("INT_ABS_SPEC", int::INT_ABS_SPEC.clone())?;
    m.add("INT_GCD_SPEC", int::INT_GCD_SPEC.clone())?;
    m.add("INT_LAND_SPEC", int::INT_LAND_SPEC.clone())?;
    m.add("INT_LOR_SPEC", int::INT_LOR_SPEC.clone())?;
    m.add("INT_XOR_SPEC", int::INT_XOR_SPEC.clone())?;
    m.add("INT_SHIFT_LEFT_SPEC", int::INT_SHIFT_LEFT_SPEC.clone())?;
    m.add("INT_SHIFT_RIGHT_SPEC", int::INT_SHIFT_RIGHT_SPEC.clone())?;
    m.add(
        "INT_PY_SHIFT_LEFT_SPEC",
        int::INT_PY_SHIFT_LEFT_SPEC.clone(),
    )?;
    m.add(
        "INT_PY_SHIFT_RIGHT_SPEC",
        int::INT_PY_SHIFT_RIGHT_SPEC.clone(),
    )?;
    m.add("FLOAT_SPEC", float::FLOAT_SPEC.clone())?;
    m.add("FLOAT_ADD_SPEC", float::FLOAT_ADD_SPEC.clone())?;
    m.add("FLOAT_SUB_SPEC", float::FLOAT_SUB_SPEC.clone())?;
    m.add("FLOAT_MUL_SPEC", float::FLOAT_MUL_SPEC.clone())?;
    m.add("FLOAT_DIV_SPEC", float::FLOAT_DIV_SPEC.clone())?;
    m.add("FLOAT_FLOOR_DIV_SPEC", float::FLOAT_FLOOR_DIV_SPEC.clone())?;
    m.add("FLOAT_MOD_SPEC", float::FLOAT_MOD_SPEC.clone())?;
    m.add("FLOAT_EQB_SPEC", float::FLOAT_EQB_SPEC.clone())?;
    m.add("FLOAT_LEB_SPEC", float::FLOAT_LEB_SPEC.clone())?;
    m.add("FLOAT_LTB_SPEC", float::FLOAT_LTB_SPEC.clone())?;
    m.add("FLOAT_GEB_SPEC", float::FLOAT_GEB_SPEC.clone())?;
    m.add("FLOAT_GTB_SPEC", float::FLOAT_GTB_SPEC.clone())?;
    m.add("FLOAT_NEQB_SPEC", float::FLOAT_NEQB_SPEC.clone())?;
    m.add("FLOAT_NEG_SPEC", float::FLOAT_NEG_SPEC.clone())?;
    m.add("FLOAT_ABS_SPEC", float::FLOAT_ABS_SPEC.clone())?;
    m.add("PY_INT_SPEC", py_int::PY_INT_SPEC.clone())?;
    m.add("PY_INT_TO_INT_SPEC", py_int::PY_INT_TO_INT_SPEC.clone())?;
    m.add("PY_INT_OF_INT_SPEC", py_int::PY_INT_OF_INT_SPEC.clone())?;
    m.add("PY_INT_ADD_SPEC", py_int::PY_INT_ADD_SPEC.clone())?;
    m.add("PY_INT_SUB_SPEC", py_int::PY_INT_SUB_SPEC.clone())?;
    m.add("PY_INT_MUL_SPEC", py_int::PY_INT_MUL_SPEC.clone())?;
    m.add("PY_INT_EQB_SPEC", py_int::PY_INT_EQB_SPEC.clone())?;
    m.add("PY_INT_LEB_SPEC", py_int::PY_INT_LEB_SPEC.clone())?;
    m.add("PY_INT_LTB_SPEC", py_int::PY_INT_LTB_SPEC.clone())?;
    m.add("PY_INT_GEB_SPEC", py_int::PY_INT_GEB_SPEC.clone())?;
    m.add("PY_INT_GTB_SPEC", py_int::PY_INT_GTB_SPEC.clone())?;
    m.add("PY_INT_NEQB_SPEC", py_int::PY_INT_NEQB_SPEC.clone())?;
    m.add("PY_INT_GCD_SPEC", py_int::PY_INT_GCD_SPEC.clone())?;
    m.add("PY_INT_LAND_SPEC", py_int::PY_INT_LAND_SPEC.clone())?;
    m.add("PY_INT_LOR_SPEC", py_int::PY_INT_LOR_SPEC.clone())?;
    m.add("PY_INT_XOR_SPEC", py_int::PY_INT_XOR_SPEC.clone())?;
    m.add("PY_INT_POW_SPEC", py_int::PY_INT_POW_SPEC.clone())?;
    m.add("PY_INT_NEG_SPEC", py_int::PY_INT_NEG_SPEC.clone())?;
    m.add("PY_INT_ABS_SPEC", py_int::PY_INT_ABS_SPEC.clone())?;
    m.add("PY_INT_DIV_SPEC", py_int::PY_INT_DIV_SPEC.clone())?;
    m.add("PY_INT_MOD_SPEC", py_int::PY_INT_MOD_SPEC.clone())?;
    m.add(
        "PY_INT_SHIFT_LEFT_SPEC",
        py_int::PY_INT_SHIFT_LEFT_SPEC.clone(),
    )?;
    m.add(
        "PY_INT_SHIFT_RIGHT_SPEC",
        py_int::PY_INT_SHIFT_RIGHT_SPEC.clone(),
    )?;
    m.add("PY_FLOAT_SPEC", py_float::PY_FLOAT_SPEC.clone())?;
    m.add(
        "PY_FLOAT_TO_FLOAT_SPEC",
        py_float::PY_FLOAT_TO_FLOAT_SPEC.clone(),
    )?;
    m.add(
        "PY_FLOAT_OF_FLOAT_SPEC",
        py_float::PY_FLOAT_OF_FLOAT_SPEC.clone(),
    )?;
    m.add("PY_FLOAT_ADD_SPEC", py_float::PY_FLOAT_ADD_SPEC.clone())?;
    m.add("PY_FLOAT_SUB_SPEC", py_float::PY_FLOAT_SUB_SPEC.clone())?;
    m.add("PY_FLOAT_MUL_SPEC", py_float::PY_FLOAT_MUL_SPEC.clone())?;
    m.add("PY_FLOAT_EQB_SPEC", py_float::PY_FLOAT_EQB_SPEC.clone())?;
    m.add("PY_FLOAT_LEB_SPEC", py_float::PY_FLOAT_LEB_SPEC.clone())?;
    m.add("PY_FLOAT_LTB_SPEC", py_float::PY_FLOAT_LTB_SPEC.clone())?;
    m.add("PY_FLOAT_GEB_SPEC", py_float::PY_FLOAT_GEB_SPEC.clone())?;
    m.add("PY_FLOAT_GTB_SPEC", py_float::PY_FLOAT_GTB_SPEC.clone())?;
    m.add("PY_FLOAT_NEQB_SPEC", py_float::PY_FLOAT_NEQB_SPEC.clone())?;
    m.add("PY_FLOAT_NEG_SPEC", py_float::PY_FLOAT_NEG_SPEC.clone())?;
    m.add("PY_FLOAT_ABS_SPEC", py_float::PY_FLOAT_ABS_SPEC.clone())?;
    m.add("PY_FLOAT_DIV_SPEC", py_float::PY_FLOAT_DIV_SPEC.clone())?;
    m.add(
        "PY_FLOAT_FLOOR_DIV_SPEC",
        py_float::PY_FLOAT_FLOOR_DIV_SPEC.clone(),
    )?;
    m.add("PY_FLOAT_MOD_SPEC", py_float::PY_FLOAT_MOD_SPEC.clone())?;
    Ok(())
}
