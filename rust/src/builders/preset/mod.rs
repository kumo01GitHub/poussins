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
pub(crate) mod result;
pub(crate) mod string;

use pyo3::prelude::*;

/// Bundle specifications are public and re-exported from the Python
/// library modules. A specification carries no primitive
/// information: registering one through the ordinary declare path
/// creates a non-primitive declaration.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("BOOL_SPEC", bool_::BOOL_SPEC.clone())?;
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
    m.add("FLOAT_SPEC", float::FLOAT_SPEC.clone())?;
    m.add("FLOAT_ADD_SPEC", float::FLOAT_ADD_SPEC.clone())?;
    m.add("FLOAT_SUB_SPEC", float::FLOAT_SUB_SPEC.clone())?;
    m.add("FLOAT_MUL_SPEC", float::FLOAT_MUL_SPEC.clone())?;
    m.add("FLOAT_DIV_SPEC", float::FLOAT_DIV_SPEC.clone())?;
    Ok(())
}
