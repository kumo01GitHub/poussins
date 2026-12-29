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
pub(crate) mod helper;
pub(crate) mod int;
pub(crate) mod list;
pub(crate) mod nat;
pub(crate) mod option;
pub(crate) mod prod;
pub(crate) mod py_exception;
pub(crate) mod py_float;
pub(crate) mod py_int;
pub(crate) mod py_string;
pub(crate) mod result;
pub(crate) mod string;
pub(crate) mod sum;

use pyo3::prelude::*;

/// Register every preset module's specifications with Python.
/// Each module registers its own specifications, so adding an
/// operation closes inside that module's file.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    bool_::register(m)?;
    eq::register(m)?;
    exists::register(m)?;
    list::register(m)?;
    nat::register(m)?;
    option::register(m)?;
    prod::register(m)?;
    string::register(m)?;
    result::register(m)?;
    py_exception::register(m)?;
    int::register(m)?;
    float::register(m)?;
    py_int::register(m)?;
    py_float::register(m)?;
    py_string::register(m)?;
    sum::register(m)?;
    Ok(())
}
