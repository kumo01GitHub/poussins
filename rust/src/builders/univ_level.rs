/// Builder functions for constructing universe levels.
///
/// This module provides ergonomic universe-level constructors, matching the
/// Python-side builder style while keeping universe logic separate from
/// expression builders.
use std::sync::Arc;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::ast::univ_level::{UnivLevel, UnivLevelInput, try_build_univ_level};

/// Try to build a `max` universe level from one or more inputs.
pub fn try_build_univ_level_max(
    levels: impl IntoIterator<Item = UnivLevelInput>,
) -> PyResult<UnivLevel> {
    let mut iter = levels.into_iter();
    let first = iter
        .next()
        .ok_or_else(|| PyValueError::new_err("univ_level_max requires at least one level."))?;
    let mut result = try_build_univ_level(first)?;
    for level in iter {
        result = UnivLevel::max(Arc::new(result), Arc::new(try_build_univ_level(level)?));
    }
    Ok(result)
}

/// Build a universe level from Rust input (panics on negative integer).
pub fn build_univ_level(level: UnivLevelInput) -> UnivLevel {
    try_build_univ_level(level).unwrap_or_else(|e| panic!("{}", e))
}

/// Build multiple universe levels from Rust inputs.
pub fn build_univ_levels(levels: impl IntoIterator<Item = UnivLevelInput>) -> Vec<UnivLevel> {
    levels.into_iter().map(build_univ_level).collect()
}

/// Build a `max` universe level from Rust inputs.
pub fn build_univ_level_max(levels: impl IntoIterator<Item = UnivLevelInput>) -> UnivLevel {
    try_build_univ_level_max(levels).unwrap_or_else(|e| panic!("{}", e))
}

// -------------------------------------------------------------------------
// Python bindings
// -------------------------------------------------------------------------

/// Build a universe level from an integer, string, or existing `UnivLevel`.
#[pyfunction]
pub fn univ_level(level: UnivLevelInput) -> PyResult<UnivLevel> {
    try_build_univ_level(level)
}

/// Build multiple universe levels from a sequence of level inputs.
#[pyfunction]
pub fn univ_levels(py: Python<'_>, levels: Vec<UnivLevelInput>) -> PyResult<Py<PyTuple>> {
    let out = levels
        .into_iter()
        .map(try_build_univ_level)
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyTuple::new(py, out)?.unbind())
}

/// Build a `max` universe level from one or more inputs.
#[pyfunction]
#[pyo3(signature = (*levels))]
pub fn univ_level_max(levels: Vec<UnivLevelInput>) -> PyResult<UnivLevel> {
    try_build_univ_level_max(levels)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(univ_level, m)?)?;
    m.add_function(wrap_pyfunction!(univ_levels, m)?)?;
    m.add_function(wrap_pyfunction!(univ_level_max, m)?)?;
    Ok(())
}
