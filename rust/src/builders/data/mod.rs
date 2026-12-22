//! Bidirectional conversion between Rust objects and their tuple data forms.
//!
//! The tuple-record format is owned here, split by target: `expr`,
//! `univ_level`, and `environment`. Python only connects these conversions
//! to pickle; it does not interpret the records.

pub mod environment;
pub mod expr;
pub mod univ_level;

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    expr::register(m)?;
    univ_level::register(m)?;
    environment::register(m)?;
    Ok(())
}
