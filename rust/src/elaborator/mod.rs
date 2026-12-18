pub mod calc;
pub mod declaration;
pub mod engine;
pub mod manager;
pub mod spec;
pub mod unification;

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    calc::register(m)?;
    manager::register(m)?;
    spec::register(m)?;
    declaration::register(m)?;

    Ok(())
}
